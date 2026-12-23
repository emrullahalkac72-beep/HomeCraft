//! Yapay zekâ bağlantısı. Sağlayıcıya kullanıcının isteği ve plan özeti gönderilir; yanıttaki
//! yapılandırılmış öneri `PlanInput`'a veya düzenleme işlemlerine çevrilir. Geometriyi her
//! zaman uygulama üretir.

use crate::constraints::analyze_floors;
use crate::ops::{self, Op};
use crate::planner::{block_letter, Apartment, PlanInput, PlanMode, MAX_APARTMENTS, MAX_BLOCKS};
use crate::project::{floor_name, Project, MAX_FLOORS};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Provider {
    #[default]
    Claude,
    Gemini,
    OpenAi,
    Ollama,
}

impl Provider {
    pub const ALL: [Provider; 4] = [Provider::Claude, Provider::Gemini, Provider::OpenAi, Provider::Ollama];
    pub fn label(self) -> &'static str {
        match self {
            Provider::Claude => "Claude (Anthropic)",
            Provider::Gemini => "Gemini (Google)",
            Provider::OpenAi => "OpenAI uyumlu",
            Provider::Ollama => "Ollama (bu bilgisayarda)",
        }
    }
    pub fn needs_key(self) -> bool {
        self != Provider::Ollama
    }
    pub fn help(self) -> &'static str {
        match self {
            Provider::Claude => "Anahtar: console.anthropic.com. Kullanım ücretlidir.",
            Provider::Gemini => "Anahtar: aistudio.google.com. Ücretsiz kullanım kotası vardır (koşulları Google belirler).",
            Provider::OpenAi => "OpenAI veya aynı arayüzü sunan bir hizmet. Model adını kendiniz yazın.",
            Provider::Ollama => "ollama.com adresinden kurun, bir model indirin ve adını yazın. Anahtar gerekmez, veri bilgisayarınızda kalır.",
        }
    }
    fn defaults(self) -> Connection {
        let (model, url) = match self {
            Provider::Claude => ("claude-sonnet-5-5", "https://api.anthropic.com/v1"),
            Provider::Gemini => ("gemini-3.8-flash", "https://generativelanguage.googleapis.com/v1beta/openai"),
            Provider::OpenAi => ("", "https://api.openai.com/v1"),
            Provider::Ollama => ("", "http://localhost:11434/v1"),
        };
        Connection { model: model.into(), url: url.into(), key: String::new() }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Connection {
    pub model: String,
    pub url: String,
    pub key: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AiSettings {
    pub provider: Provider,
    /// `Provider::ALL` sırasıyla her sağlayıcının ayarı.
    pub connections: Vec<Connection>,
    pub remember_key: bool,
}

impl Default for AiSettings {
    fn default() -> Self {
        Self { provider: Provider::Claude, connections: Provider::ALL.iter().map(|p| p.defaults()).collect(), remember_key: true }
    }
}

impl AiSettings {
    fn index(&self) -> usize {
        Provider::ALL.iter().position(|p| *p == self.provider).unwrap_or(0)
    }
    pub fn connection(&self) -> &Connection {
        &self.connections[self.index()]
    }
    pub fn connection_mut(&mut self) -> &mut Connection {
        let i = self.index();
        &mut self.connections[i]
    }
    /// İstek göndermek için eksik olan bilgi.
    pub fn missing(&self) -> Option<&'static str> {
        let c = self.connection();
        if self.provider.needs_key() && c.key.trim().is_empty() {
            Some("Önce bağlantı ayarlarından API anahtarını girin.")
        } else if c.model.trim().is_empty() {
            Some("Önce bağlantı ayarlarından model adını yazın.")
        } else if !safe_url(c.url.trim()) {
            Some("Sunucu adresi https:// ile başlamalıdır (yalnız bu bilgisayar için http://localhost).")
        } else {
            None
        }
    }
    pub fn load(path: &Path) -> Self {
        let mut s: Self = std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let defaults = Self::default().connections;
        if s.connections.len() < defaults.len() {
            s.connections.extend_from_slice(&defaults[s.connections.len()..]);
        }
        s
    }
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let mut s = self.clone();
        if !s.remember_key {
            s.connections.iter_mut().for_each(|c| c.key.clear());
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        std::fs::write(path, serde_json::to_string_pretty(&s).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
    }
}

/// Anahtar yalnız şifreli bağlantıyla veya bu bilgisayardaki sunucuya gönderilir.
fn safe_url(url: &str) -> bool {
    url.starts_with("https://")
        || ["http://localhost", "http://127.0.0.1"]
            .iter()
            .any(|p| url.strip_prefix(p).is_some_and(|rest| rest.is_empty() || rest.starts_with([':', '/'])))
}

/// (kullanıcı mı, metin)
pub type Turn = (bool, String);

const SYSTEM: &str = r#"Sen "HomeCraft" uygulamasının mimari tasarım asistanısın. Türkçe yanıt ver.
Koordinat veya çizim üretmezsin; uygulama planı kendisi çizer. Yanıtın yalnızca şu biçimde tek bir JSON nesnesi olsun:
{"mesaj": "açıklama", "plan": null, "islemler": []}

1) MEVCUT PLANI DEĞİŞTİRME: "islemler" kullan. Oda adlarını aşağıdaki dökümdeki gibi aynen yaz. Kullanılabilecek işlemler:
 {"op":"oda_boyutlandir","oda":"Salon","miktar_m":1.0,"yon":"sag"}  (miktar_m: duvarın kayacağı mesafe, eksi ise küçültür; yon: sag|sol|ust|alt, emin değilsen yazma)
 {"op":"oda_adi","oda":"..","yeni_ad":".."}
 {"op":"oda_islevi","oda":"..","islev":"Salon|Mutfak|Yatak odası|Çocuk odası|Çalışma odası|Banyo|WC|Koridor|Antre|.."}
 {"op":"pencere_ekle","oda":"..","yon":"ust","genislik_m":1.4}   {"op":"pencere_sil","oda":"..","yon":"ust"}
 {"op":"kapi_ekle","oda":"..","komsu":".."}   {"op":"kapi_sil","oda":"..","komsu":".."}   (komsu yoksa dış kapı)
 {"op":"oda_birlestir","oda":"..","komsu":".."}
 {"op":"oda_bol","oda":"..","eksen":"dusey"|"yatay","oran":0.5,"yeni_ad":"..","islev":".."}
 {"op":"mobilya_yerlestir","oda":".."}
İşlemler sırayla uygulanır ve kullanıcı onaylamadan çalışmaz. Dökümde "üst" y'nin küçüldüğü yöndür.

2) PLAN DENETİMİ ("planı denetle" veya görüş istenirse): dökümdeki ölçüleri, komşulukları, kapı ve pencereleri incele.
"mesaj" içinde en önemliden başlayarak en fazla 8 kısa madde yaz (oda adı, sorun, öneri). Yukarıdaki işlemlerle
çözülebilenleri "islemler" listesine de koy. Dökümde olmayan bir şeyi (güneş yönü, arsa, taşıyıcı sistem) varsayma.

3) SIFIRDAN PLAN ÜRETME veya ihtiyaç programını değiştirme: "plan" kullan (bilmediğin alanı yazma):
{"tur": "mustakil" | "apartman",
 "uygula": "tum_bina" | "aktif_kat",
 "kat_sayisi": sayı,
 "daireler": [{"alan": m2, "yatak_odasi": n, "banyo": n, "wc": n, "acik_mutfak": bool, "balkon": bool, "balkon_sayisi": 1-4}],
 "bloklar": [{"kat_sayisi": n, "daireler": [..]}],
 "ev": {"toplam_alan": m2, "yatak_odasi": n, "banyo": n, "wc": n, "acik_mutfak": bool, "calisma_odasi": bool,
        "camasir": bool, "depo": bool, "balkon": bool, "balkon_sayisi": 1-4, "teras": bool, "garaj": bool, "genis_salon": bool}}
Birden çok blok (site) istenirse "bloklar" kullan: her blok için kat sayısı ve bir kattaki daireler; en fazla 8 blok.
Tek apartmanda "bloklar" yazma. Çok bloklu planda oda adları "A · D1 · Salon" biçimindedir.
"daireler" yalnız apartmanda ve BİR KATTAKİ daireleri tek tek listeler (en fazla 8). Daire alanı 40-250 m2, yatak odası 1-5.
Apartmanda kat_sayisi en fazla 15, müstakil evde en fazla 3; müstakil evde toplam alan 30-400 m2.
"aktif_kat" yalnız kullanıcı tek bir katı tasarlamak istediğinde kullanılır; o zaman toplam_alan o katın alanıdır.
"plan" ile "islemler"i aynı yanıtta kullanma.

Soru soruluyorsa "mesaj" içinde yanıtla. Mevzuat ve taşıyıcı sistem konularında uzman onayı gerektiğini belirt."#;

/// "Planı denetle" düğmesinin gönderdiği istek.
pub const REVIEW_REQUEST: &str = "Planı denetle: etkin kattaki sorunları ve iyileştirmeleri yaz, uygulanabilir olanları işlem olarak öner.";

/// Modele gönderilen proje özeti.
pub fn context(project: &Project, active: usize) -> String {
    let mut out = format!(
        "Mevcut proje: {} kat, etkin kat: {}. Tür: {}.",
        project.floors.len(),
        floor_name(active),
        if project.input.mode == PlanMode::Block { "apartman" } else { "müstakil ev" }
    );
    if let Some(f) = project.floors.get(active) {
        let rooms = ops::describe_floor(f);
        if !rooms.is_empty() {
            out.push_str(&format!("\nEtkin kattaki mekânlar:\n{rooms}"));
        }
        let issues: Vec<String> = analyze_floors(std::slice::from_ref(f)).into_iter().take(15).map(|i| i.message).collect();
        if !issues.is_empty() {
            out.push_str(&format!("Uygulamanın kural denetimi bulguları: {}", issues.join(" | ")));
        }
    }
    out
}

/// Gönderilecek istek: (adres, başlıklar, gövde).
pub fn build_request(settings: &AiSettings, context: &str, history: &[Turn]) -> (String, Vec<(&'static str, String)>, Value) {
    let c = settings.connection();
    let base = if crate::i18n::is_en() {
        SYSTEM.replacen("Türkçe yanıt ver.", "Respond in English: write the \"mesaj\" text in English, but keep the JSON keys, operation names and room names exactly as listed.", 1)
    } else {
        SYSTEM.to_string()
    };
    let system = format!("{base}\n\n{context}");
    let turns = history.iter().map(|(user, text)| json!({ "role": if *user { "user" } else { "assistant" }, "content": text }));
    let base = c.url.trim().trim_end_matches('/');
    let key = c.key.trim();
    if settings.provider == Provider::Claude {
        let body = json!({ "model": c.model.trim(), "max_tokens": 8000, "system": system, "messages": turns.collect::<Vec<_>>() });
        let headers = vec![("x-api-key", key.to_string()), ("anthropic-version", "2023-06-01".to_string())];
        (format!("{base}/messages"), headers, body)
    } else {
        let mut messages = vec![json!({ "role": "system", "content": system })];
        messages.extend(turns);
        let headers = if key.is_empty() { Vec::new() } else { vec![("authorization", format!("Bearer {key}"))] };
        (format!("{base}/chat/completions"), headers, json!({ "model": c.model.trim(), "messages": messages }))
    }
}

fn extract_text(provider: Provider, v: &Value) -> Option<String> {
    let text = if provider == Provider::Claude {
        v.get("content")?.as_array()?.iter().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).collect::<String>()
    } else {
        v.get("choices")?.get(0)?["message"]["content"].as_str()?.to_string()
    };
    (!text.trim().is_empty()).then_some(text)
}

/// İsteği gönderir ve yanıt metnini döndürür (engelleyicidir; arka planda çağrılır).
#[cfg(target_arch = "wasm32")]
pub fn send(_settings: &AiSettings, _context: &str, _history: &[Turn]) -> Result<String, String> {
    Err("Yapay zekâ bağlantısı web sürümünde kullanılamaz; masaüstü sürümünü kullanın.".into())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn send(settings: &AiSettings, context: &str, history: &[Turn]) -> Result<String, String> {
    use ureq::tls::{RootCerts, TlsConfig};
    let (url, headers, body) = build_request(settings, context, history);
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(180)))
        .http_status_as_error(false)
        .tls_config(TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build())
        .build()
        .into();
    let mut request = agent.post(&url).header("content-type", "application/json");
    for (name, value) in &headers {
        request = request.header(*name, value);
    }
    let mut response = request.send(body.to_string()).map_err(|e| {
        if settings.provider == Provider::Ollama {
            format!("Ollama'ya ulaşılamadı. Ollama'nın çalıştığından emin olun. ({e})")
        } else {
            format!("Sunucuya ulaşılamadı. İnternet bağlantısını ve adresi denetleyin. ({e})")
        }
    })?;
    let status = response.status().as_u16();
    let text = response.body_mut().read_to_string().map_err(|e| format!("Yanıt okunamadı: {e}"))?;
    let value: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if !(200..300).contains(&status) {
        let detail = value["error"]["message"]
            .as_str()
            .or_else(|| value[0]["error"]["message"].as_str())
            .unwrap_or(&text)
            .chars()
            .take(300)
            .collect::<String>();
        let reason = match status {
            401 | 403 => "API anahtarı kabul edilmedi",
            404 => "Model veya adres bulunamadı",
            429 => "Kullanım sınırına ulaşıldı",
            500..=599 => "Sağlayıcıda geçici bir sorun var",
            _ => "İstek reddedildi",
        };
        return Err(format!("{reason} (HTTP {status}): {detail}"));
    }
    extract_text(settings.provider, &value).ok_or_else(|| "Sağlayıcıdan beklenen biçimde yanıt gelmedi.".into())
}

#[derive(Debug, Clone)]
pub struct Reply {
    pub message: String,
    /// Öneri varsa mevcut girdilerin güncellenmiş hali.
    pub input: Option<PlanInput>,
    /// Mevcut çizim üzerinde istenen değişiklikler.
    pub ops: Vec<Op>,
}

/// Model yanıtını çözümler; sayılar geçerli aralıklara çekilir.
pub fn parse_reply(text: &str, current: &PlanInput) -> Reply {
    let json = text
        .match_indices('{')
        .find_map(|(i, _)| serde_json::Deserializer::from_str(&text[i..]).into_iter::<Value>().next()?.ok().filter(|v| ["mesaj", "plan", "islemler"].iter().any(|k| v.get(k).is_some())));
    let Some(json) = json else {
        return Reply { message: text.trim().to_string(), input: None, ops: Vec::new() };
    };
    let mut message = json["mesaj"].as_str().unwrap_or("Öneri hazır.").to_string();
    let (ops, bad) = ops::parse_ops(&json["islemler"]);
    if !bad.is_empty() {
        message.push_str(&format!("\n({} öneri uygulamanın desteklemediği türde olduğu için atlandı.)", bad.len()));
    }
    let plan = &json["plan"];
    if !plan.is_object() || !ops.is_empty() {
        return Reply { message, input: None, ops };
    }
    let int = |v: &Value, min: u32, max: u32| v.as_f64().map(|x| (x.round().max(0.0) as u32).clamp(min, max));
    let mut input = current.clone();
    match plan["tur"].as_str() {
        Some("apartman") => input.mode = PlanMode::Block,
        Some("mustakil") => input.mode = PlanMode::House,
        _ => {}
    }
    input.only_active_floor = plan["uygula"].as_str() == Some("aktif_kat");
    if let Some(n) = int(&plan["kat_sayisi"], 1, MAX_FLOORS as u32) {
        input.block_floors = n;
        input.floors = n.min(3);
    }
    let apartments = |v: &Value| -> Option<Vec<Apartment>> {
        let list = v.as_array().filter(|l| !l.is_empty())?;
        Some(
            list.iter()
                .take(MAX_APARTMENTS)
                .map(|d| {
                    let base = Apartment::default();
                    Apartment {
                        area: d["alan"].as_f64().unwrap_or(base.area).clamp(40.0, 250.0),
                        bedrooms: int(&d["yatak_odasi"], 1, 5).unwrap_or(base.bedrooms),
                        bathrooms: int(&d["banyo"], 1, 3).unwrap_or(base.bathrooms),
                        wcs: int(&d["wc"], 0, 2).unwrap_or(base.wcs),
                        open_kitchen: d["acik_mutfak"].as_bool().unwrap_or(base.open_kitchen),
                        balcony: d["balkon"].as_bool().unwrap_or(base.balcony),
                        balcony_count: int(&d["balkon_sayisi"], 1, 4).unwrap_or(base.balcony_count),
                    }
                })
                .collect(),
        )
    };
    if let Some(list) = apartments(&plan["daireler"]) {
        input.apartments = list;
        input.extra_blocks.clear();
    }
    if let Some(blocks) = plan["bloklar"].as_array().filter(|l| !l.is_empty()) {
        input.mode = PlanMode::Block;
        input.set_block_count(blocks.len());
        for (i, block) in blocks.iter().take(MAX_BLOCKS).enumerate() {
            let height = int(&block["kat_sayisi"], 1, MAX_FLOORS as u32);
            let (flats, floors) = input.block_mut(i);
            if let Some(list) = apartments(&block["daireler"]) {
                *flats = list;
            }
            if let Some(n) = height {
                *floors = n;
            }
        }
    }
    let house = &plan["ev"];
    if let Some(a) = house["toplam_alan"].as_f64() {
        input.total_area = a.clamp(30.0, 400.0);
    }
    if let Some(n) = int(&house["yatak_odasi"], 1, 8) {
        input.bedrooms = n;
    }
    if let Some(n) = int(&house["banyo"], 0, 4) {
        input.bathrooms = n;
    }
    if let Some(n) = int(&house["wc"], 0, 3) {
        input.wcs = n;
    }
    if let Some(n) = int(&house["balkon_sayisi"], 1, 4) {
        input.balcony_count = n;
    }
    for (key, field) in [
        ("acik_mutfak", &mut input.open_kitchen),
        ("calisma_odasi", &mut input.study),
        ("camasir", &mut input.laundry),
        ("depo", &mut input.storage),
        ("balkon", &mut input.balcony),
        ("teras", &mut input.terrace),
        ("garaj", &mut input.garage),
        ("genis_salon", &mut input.large_living),
    ] {
        if let Some(b) = house[key].as_bool() {
            *field = b;
        }
    }
    Reply { message, input: Some(input), ops }
}

/// Öneriyi kullanıcıya gösterilecek biçimde özetler.
pub fn summary(input: &PlanInput) -> String {
    let scope = if input.only_active_floor { "yalnız etkin kat" } else { "tüm bina" };
    match input.mode {
        PlanMode::Block => {
            let blocks = input.all_blocks();
            let many = blocks.len() > 1;
            let mut s = if many { format!("{} bloklu site · {scope}", blocks.len()) } else { format!("Apartman · {scope}") };
            for (b, block) in blocks.iter().enumerate() {
                if many {
                    s.push_str(&format!("\n{} blok", block_letter(b as u32 + 1)));
                }
                if !input.only_active_floor {
                    s.push_str(&format!(" · {} kat", block.floors));
                }
                for (i, a) in block.apartments.iter().enumerate() {
                    s.push_str(&format!("\nDaire {}: {}, {:.0} m², {} banyo{}", i + 1, a.kind(), a.area, a.bathrooms, if a.balcony { ", balkonlu" } else { "" }));
                }
            }
            s
        }
        PlanMode::House => format!(
            "Müstakil ev · {scope} · {:.0} m² · {} kat · {} yatak odası · {} banyo · {} WC",
            input.total_area,
            if input.only_active_floor { 1 } else { input.floors },
            input.bedrooms,
            input.bathrooms,
            input.wcs
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// Tek isteklik yerel sunucu; gelen isteği döndürür.
    fn serve(status: &'static str, body: String) -> (String, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}/v1", listener.local_addr().unwrap().port());
        let handle = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut data = Vec::new();
            let mut buf = [0u8; 4096];
            loop {
                let n = s.read(&mut buf).unwrap();
                data.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&data);
                if let Some(head) = text.find("\r\n\r\n") {
                    let len = text[..head].lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").and_then(|v| v.trim().parse::<usize>().ok())).unwrap_or(0);
                    if data.len() >= head + 4 + len {
                        break;
                    }
                }
                if n == 0 {
                    break;
                }
            }
            write!(s, "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).unwrap();
            String::from_utf8_lossy(&data).into_owned()
        });
        (url, handle)
    }

    fn settings(provider: Provider, url: &str) -> AiSettings {
        let mut s = AiSettings { provider, ..Default::default() };
        *s.connection_mut() = Connection { model: "deneme".into(), url: url.into(), key: "gizli".into() };
        s
    }

    #[test]
    fn claude_ve_openai_bicimleriyle_gidis_donus() {
        for (provider, body, path, auth) in [
            (Provider::Claude, json!({"content": [{"type": "thinking", "thinking": "x"}, {"type": "text", "text": "tamam"}]}), "/v1/messages", "x-api-key: gizli"),
            (Provider::Gemini, json!({"choices": [{"message": {"content": "tamam"}}]}), "/v1/chat/completions", "authorization: bearer gizli"),
        ] {
            let (url, server) = serve("200 OK", body.to_string());
            let answer = send(&settings(provider, &url), "özet", &[(true, "merhaba".into())]).unwrap();
            assert_eq!(answer, "tamam");
            let request = server.join().unwrap();
            assert!(request.starts_with(&format!("POST {path} ")), "{request}");
            assert!(request.to_lowercase().contains(auth), "{request}");
            assert!(request.contains("merhaba") && request.contains("\"model\":\"deneme\""));
        }
    }

    #[test]
    fn hata_yaniti_anlasilir() {
        let (url, server) = serve("401 Unauthorized", json!({"error": {"message": "invalid x-api-key"}}).to_string());
        let e = send(&settings(Provider::Claude, &url), "", &[(true, "a".into())]).unwrap_err();
        assert!(e.contains("anahtarı") && e.contains("invalid x-api-key"), "{e}");
        server.join().unwrap();
    }

    #[test]
    fn yanittaki_plan_cozulur_ve_sinirlanir() {
        let text = "İşte öneri:\n```json\n{\"mesaj\": \"Hazır\", \"plan\": {\"tur\": \"apartman\", \"kat_sayisi\": 40, \"daireler\": [{\"alan\": 900, \"yatak_odasi\": 3}, {\"alan\": 85}]}}\n```";
        let r = parse_reply(text, &PlanInput::default());
        assert_eq!(r.message, "Hazır");
        let i = r.input.unwrap();
        assert_eq!((i.mode, i.block_floors, i.apartments.len()), (PlanMode::Block, 15, 2));
        assert_eq!((i.apartments[0].area, i.apartments[0].bedrooms), (250.0, 3));
        let r = parse_reply("Sadece düz metin", &PlanInput::default());
        assert!(r.input.is_none() && r.message == "Sadece düz metin");
    }

    #[test]
    fn yanittaki_bloklar_cozulur() {
        let text = r#"{"mesaj": "Hazır", "plan": {"tur": "apartman", "bloklar": [{"kat_sayisi": 5, "daireler": [{"alan": 100}, {"alan": 120}]}, {"kat_sayisi": 3, "daireler": [{"alan": 90}]}]}}"#;
        let i = parse_reply(text, &PlanInput::default()).input.unwrap();
        assert_eq!(i.block_count(), 2);
        assert_eq!((i.block_floors, i.apartments.len()), (5, 2));
        assert_eq!((i.extra_blocks[0].floors, i.extra_blocks[0].apartments.len()), (3, 1));
        assert!(summary(&i).contains("B blok · 3 kat"), "{}", summary(&i));
    }

    #[test]
    fn yanittaki_islemler_cozulur() {
        let text = r#"{"mesaj": "Büyütüyorum", "plan": null, "islemler": [{"op": "oda_boyutlandir", "oda": "Salon", "miktar_m": 1}, {"op": "sil_hepsi"}]}"#;
        let r = parse_reply(text, &PlanInput::default());
        assert_eq!(r.ops.len(), 1);
        assert!(r.input.is_none() && r.message.contains("atlandı"), "{}", r.message);
    }

    #[test]
    fn anahtar_istenmezse_dosyaya_yazilmaz_ve_eksikler_bildirilir() {
        let path = std::env::temp_dir().join(format!("ev_yz_{}.json", std::process::id()));
        let mut s = AiSettings::default();
        assert!(s.missing().is_some());
        s.connection_mut().key = "cok-gizli".into();
        assert!(s.missing().is_none());
        s.remember_key = false;
        s.save(&path).unwrap();
        assert!(!std::fs::read_to_string(&path).unwrap().contains("cok-gizli"));
        s.connection_mut().url = "http://localhost.ornek.com/v1".into();
        assert!(s.missing().is_some());
        s.connection_mut().url = "http://ornek.com".into();
        assert!(s.missing().is_some(), "şifresiz uzak adres reddedilmeli");
        let _ = std::fs::remove_file(path);
    }
}
