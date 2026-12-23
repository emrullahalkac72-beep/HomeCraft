//! Kural tabanlı Türkçe tasarım asistanı: doğal dil → yapılandırılmış plan girdileri,
//! plan düzenleme komutları ve iyileştirme önerileri. İnternet veya yapay zekâ
//! servisi kullanmaz; tanımadığı ifadeleri açıkça bildirir.

use crate::constraints::{analyze, Severity};
use crate::planner::{Apartment, Compass, PlanInput, PlanMode, Side, MAX_APARTMENTS, MAX_BLOCKS};
use crate::project::{Project, RoomKind, MAX_FLOORS};

#[derive(Debug, Clone)]
pub struct Parsed {
    pub input: PlanInput,
    /// Anlaşılan maddeler.
    pub understood: Vec<String>,
    /// Anlaşılamayan cümlecikler.
    pub unknown: Vec<String>,
    /// Planı aynala isteği.
    pub mirror: bool,
    /// Yeni plan mı, mevcut plana değişiklik mi?
    pub is_edit: bool,
}

/// Türkçe'ye uygun küçük harf.
pub fn lower_tr(s: &str) -> String {
    s.chars()
        .flat_map(|c| match c {
            'I' => vec!['ı'],
            'İ' => vec!['i'],
            _ => c.to_lowercase().collect(),
        })
        .collect()
}

fn number(word: &str) -> Option<f64> {
    let w = word.trim_matches(|c: char| !c.is_alphanumeric());
    if let Ok(v) = w.replace(',', ".").parse::<f64>() {
        return Some(v);
    }
    Some(match w {
        "bir" | "tek" => 1.0,
        "iki" => 2.0,
        "üç" => 3.0,
        "dört" => 4.0,
        "beş" => 5.0,
        "altı" => 6.0,
        "yedi" => 7.0,
        "sekiz" => 8.0,
        _ => return None,
    })
}

/// `key` ile başlayan kelimenin hemen öncesindeki sayı ("3 yatak odası", "iki banyo").
fn count_before(words: &[&str], key: &str) -> Option<f64> {
    let i = words.iter().position(|w| w.starts_with(key))?;
    let mut j = i;
    while j > 0 && i - j < 3 {
        j -= 1;
        if let Some(n) = number(words[j]) {
            return Some(n);
        }
        if !["adet", "tane", "ayrı", "ek", "yeni", "daha"].contains(&words[j]) {
            break;
        }
    }
    None
}

fn has(words: &[&str], keys: &[&str]) -> bool {
    words.iter().any(|w| keys.iter().any(|k| w.starts_with(k)))
}

fn negated(words: &[&str]) -> bool {
    words.iter().any(|w| {
        ["olmasın", "istemiyorum", "istemem", "yok", "olmadan", "gerekmiyor", "iptal", "kalksın"].contains(w)
            || w.starts_with("kaldır")
            || w.starts_with("çıkar")
            || *w == "sil"
    })
}

fn room_word(words: &[&str]) -> Option<RoomKind> {
    for (keys, kind) in [
        (["salon", "oturma"].as_slice(), RoomKind::Living),
        (&["mutfa", "mutfağ"], RoomKind::Kitchen),
        (&["yatak"], RoomKind::Bedroom),
        (&["banyo"], RoomKind::Bathroom),
        (&["çalışma"], RoomKind::Study),
        (&["koridor"], RoomKind::Corridor),
    ] {
        if has(words, keys) {
            return Some(kind);
        }
    }
    None
}

fn default_area(kind: RoomKind, input: &PlanInput) -> f64 {
    let share = match kind {
        RoomKind::Living => 0.24,
        RoomKind::Kitchen => 0.10,
        RoomKind::Bedroom | RoomKind::MasterBedroom => 0.11,
        RoomKind::Bathroom => 0.045,
        _ => 0.07,
    };
    input.total_area / input.floors.max(1) as f64 * share
}

fn split_clauses(text: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let chars: Vec<char> = text.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        let decimal = (c == '.' || c == ',') && i > 0 && chars[i - 1].is_ascii_digit() && chars.get(i + 1).is_some_and(|n| n.is_ascii_digit());
        if !decimal && matches!(c, ',' | '.' | ';' | '\n' | '!') {
            out.push(String::new());
        } else if let Some(s) = out.last_mut() {
            s.push(c);
        }
    }
    out.into_iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

/// "Her katta 4 daire, 5 katlı apartman, 2+1" gibi apartman isteklerini işler.
fn parse_block(text: &str, words: &[&str], p: &mut Parsed) {
    let blocks = count_before(words, "blok");
    if !(has(words, &["apartman"]) || blocks.is_some() || count_before(words, "daire").is_some()) || text.contains("daire duvar") {
        return;
    }
    p.input.mode = PlanMode::Block;
    p.is_edit = false;
    if let Some(n) = count_before(words, "daire") {
        let n = (n as usize).clamp(1, MAX_APARTMENTS);
        p.input.apartments.resize(n, Apartment::default());
        p.understood.push(format!("Her katta {n} daire"));
    }
    if let Some(n) = count_before(words, "kat").filter(|_| has(words, &["katlı"])) {
        p.input.block_floors = (n as u32).clamp(1, MAX_FLOORS as u32);
        p.understood.push(format!("{} katlı bina", p.input.block_floors));
    }
    let kind = words.iter().find_map(|w| w.split_once("+1").and_then(|(n, _)| n.parse::<u32>().ok()));
    let area = words.iter().position(|w| w.contains("m²")).and_then(|i| number(words[i].trim_end_matches("m²")).or_else(|| i.checked_sub(1).and_then(|j| number(words[j]))));
    for a in &mut p.input.apartments {
        if let Some(k) = kind {
            a.bedrooms = k.clamp(1, 5);
        }
        match area {
            Some(x) if x <= 250.0 => a.area = x.max(40.0),
            _ => a.area = a.area.max(a.min_area() + 30.0),
        }
    }
    if let Some(k) = kind {
        p.understood.push(format!("Daireler {k}+1"));
    }
    // Sayı verilirse bloklar yukarıdaki ortak programın kopyasıdır.
    if let Some(n) = blocks {
        let n = (n as usize).clamp(1, MAX_BLOCKS);
        p.input.extra_blocks.clear();
        p.input.set_block_count(n);
        p.understood.push(format!("{n} blok"));
    }
}

pub fn parse(text: &str, current: &PlanInput) -> Parsed {
    let text = lower_tr(text).replace("metre kare", "m²").replace("metrekare", "m²").replace("m2", "m²").replace("m^2", "m²");
    let all: Vec<&str> = text.split_whitespace().collect();
    let creates = has(&all, &["oluştur", "tasarla", "çiz", "yap", "istiyorum", "planla", "üret"]) && text.contains("m²");
    let edits = has(&all, &["ekle", "kaldır", "çıkar", "büyüt", "küçült", "artır", "arttır", "azalt", "aynala", "genişlet", "daralt", "iptal"]);
    let is_edit = edits && !creates;
    let mut input = if is_edit {
        current.clone()
    } else {
        let mut i = PlanInput { weights: current.weights, back_faces: current.back_faces, auto_furnish: current.auto_furnish, ..Default::default() };
        // Açıkça istenmeyen ek mekânlar eklenmez.
        i.wcs = 0;
        i.laundry = false;
        i.terrace = false;
        i
    };
    let mut understood = Vec::new();
    let mut unknown = Vec::new();
    let mut mirror = false;

    for clause in split_clauses(&text) {
        let words: Vec<&str> = clause.split_whitespace().collect();
        let before = understood.len();
        let no = negated(&words);
        let add = has(&words, &["ekle", "daha", "ilave"]);
        let grow = has(&words, &["büyüt", "genişlet", "artır", "arttır", "geniş", "büyük", "ferah"]);
        let shrink = has(&words, &["küçült", "daralt", "azalt", "küçük"]);

        // Alan.
        if let Some(i) = words.iter().position(|w| w.contains("m²")) {
            let glued = words[i].split("m²").next().and_then(number);
            let value = glued.or_else(|| (i > 0).then(|| number(words[i - 1])).flatten());
            if let Some(v) = value {
                if is_edit && has(&words, &["artır", "arttır", "büyüt", "ekle"]) && room_word(&words).is_none() {
                    input.total_area += v;
                    understood.push(format!("Toplam alan {v:.0} m² artırıldı → {:.0} m²", input.total_area));
                } else if is_edit && has(&words, &["azalt", "küçült"]) && room_word(&words).is_none() {
                    input.total_area -= v;
                    understood.push(format!("Toplam alan {v:.0} m² azaltıldı → {:.0} m²", input.total_area));
                } else if let Some(kind) = room_word(&words).filter(|_| words.len() <= 4 || is_edit) {
                    set_area(&mut input, kind, v);
                    understood.push(format!("{} için yaklaşık {v:.0} m²", kind.label()));
                } else {
                    input.total_area = v;
                    understood.push(format!("Toplam kapalı alan {v:.0} m²"));
                }
            }
        }
        // "3+1" yazımı.
        if let Some((beds, _)) = words.iter().find_map(|w| w.split_once('+')) {
            if let Some(b) = number(beds) {
                input.bedrooms = b as u32;
                understood.push(format!("{}+1: {} yatak odası", b, b));
            }
        }
        // Kat.
        if has(&words, &["katlı"]) {
            if let Some(n) = count_before(&words, "katlı") {
                input.floors = n as u32;
                understood.push(format!("{} katlı", n));
            }
        } else if has(&words, &["dubleks"]) {
            input.floors = 2;
            understood.push("Dubleks (2 kat)".into());
        } else if has(&words, &["tripleks"]) {
            input.floors = 3;
            understood.push("Tripleks (3 kat)".into());
        }
        // Sayılı mekânlar.
        let counted = |key: &str, label: &str, slot: &mut u32, min: u32, out: &mut Vec<String>| {
            if !has(&words, &[key]) {
                return;
            }
            let n = count_before(&words, key).map(|v| v as u32);
            if grow && !add && n.is_none() {
                return; // "yatak odalarını büyüt" alan isteğidir.
            }
            *slot = if no {
                if is_edit { slot.saturating_sub(n.unwrap_or(*slot)) } else { 0 }
            } else if is_edit && add {
                *slot + n.unwrap_or(1)
            } else {
                n.unwrap_or((*slot).max(1))
            }
            .max(min);
            out.push(format!("{label}: {slot}"));
        };
        counted("yatak", "Yatak odası", &mut input.bedrooms, 1, &mut understood);
        counted("banyo", "Banyo", &mut input.bathrooms, 0, &mut understood);
        counted("wc", "WC", &mut input.wcs, 0, &mut understood);
        counted("tuvalet", "WC", &mut input.wcs, 0, &mut understood);
        // Açık/kapalı mekânlar.
        for (keys, label, slot) in [
            (["çamaşır", "teknik"].as_slice(), "Çamaşır/teknik oda", &mut input.laundry),
            (&["depo", "kiler"], "Depo", &mut input.storage),
            (&["teras"], "Teras", &mut input.terrace),
            (&["balkon"], "Balkon", &mut input.balcony),
            (&["garaj", "otopark"], "Garaj", &mut input.garage),
            (&["çalışma", "ofis"], "Çalışma odası", &mut input.study),
        ] {
            if has(&words, keys) && !(grow && !add) {
                *slot = !no;
                understood.push(format!("{label}: {}", if no { "yok" } else { "var" }));
            }
        }
        // Balkon sayısı ("2 balkon", "bir balkon daha").
        if has(&words, &["balkon"]) && !no {
            if let Some(n) = count_before(&words, "balkon") {
                input.balcony_count = (n as u32).clamp(1, 4);
                input.balcony = true;
                understood.push(format!("Balkon sayısı: {}", input.balcony_count));
            } else if is_edit && add && has(&words, &["daha"]) {
                input.balcony_count = (input.balcony_count + 1).min(4);
                input.balcony = true;
                understood.push(format!("Balkon sayısı: {}", input.balcony_count));
            }
        }
        // Mutfak tipi.
        if has(&words, &["amerikan", "açık"]) && has(&words, &["mutfa", "mutfağ"]) {
            input.open_kitchen = true;
            understood.push("Açık (salonla birleşik) mutfak".into());
        } else if has(&words, &["ayrı", "kapalı"]) && has(&words, &["mutfa", "mutfağ"]) {
            input.open_kitchen = false;
            understood.push("Ayrı mutfak".into());
        } else if has(&words, &["birleşik"]) {
            input.open_kitchen = true;
            understood.push("Salon ve mutfak birleşik".into());
        }
        // Büyüklük istekleri.
        if let Some(kind) = room_word(&words) {
            if kind == RoomKind::Corridor && (shrink || has(&words, &["kısalt"])) {
                input.weights.circulation = 3.0;
                understood.push("Koridor/dolaşım alanı en aza indirilecek".into());
            } else if grow || shrink {
                if kind == RoomKind::Living && grow {
                    input.large_living = true;
                }
                if kind == RoomKind::Living && shrink {
                    input.large_living = false;
                }
                if is_edit || kind != RoomKind::Living {
                    let current = input.area_requests.iter().find(|r| r.0 == kind).map_or_else(|| default_area(kind, &input), |r| r.1);
                    set_area(&mut input, kind, current * if grow { 1.2 } else { 0.82 });
                }
                understood.push(format!("{} {}", kind.label(), if grow { "büyütülecek" } else { "küçültülecek" }));
            }
        }
        // Yön / cephe.
        let looks = has(&words, &["baksın", "bakan", "cephe", "yönü", "yönlü"]);
        if looks {
            let compass = [("güney", Compass::South), ("kuzey", Compass::North), ("doğu", Compass::East), ("batı", Compass::West)]
                .into_iter()
                .find(|(k, _)| has(&words, &[k]));
            if has(&words, &["bahçe", "arka"]) {
                input.living_side = Side::Back;
                understood.push("Salon bahçe (arka) cephesine bakacak".into());
                if let Some((k, c)) = compass {
                    input.back_faces = c;
                    understood.push(format!("Bahçe cephesi {k} yönünde"));
                }
            } else if let Some((k, c)) = compass {
                input.living_side = Side::ALL.into_iter().find(|s| Compass::of_side(input.back_faces, *s) == c).unwrap_or(Side::Back);
                understood.push(format!("Salon {k} cephesine bakacak ({})", input.living_side.label()));
            } else if has(&words, &["ön", "yol", "sokak"]) {
                input.living_side = Side::Front;
                understood.push("Salon ön cepheye bakacak".into());
            }
        }
        if has(&words, &["aynala"]) {
            mirror = true;
            understood.push("Plan yatayda aynalanacak".into());
        }
        if understood.len() == before && !matches!(clause.as_str(), "olsun" | "lütfen") {
            let filler = words.iter().all(|w| ["bir", "ev", "evi", "plan", "planı", "olsun", "oluştur", "lütfen", "tek", "ve", "istiyorum", "yap", "tasarla"].contains(w));
            if !filler {
                unknown.push(clause);
            }
        }
    }
    input.area_requests.retain(|r| r.1.is_finite() && r.1 > 0.0);
    let mut parsed = Parsed { input, understood, unknown, mirror, is_edit };
    parse_block(&text, &all, &mut parsed);
    parsed
}

fn set_area(input: &mut PlanInput, kind: RoomKind, v: f64) {
    input.area_requests.retain(|r| r.0 != kind);
    input.area_requests.push((kind, v));
}

/// Mevcut tasarım için eyleme dönük öneriler.
pub fn suggestions(project: &Project) -> Vec<String> {
    let mut out = Vec::new();
    let mut corridor = 0.0;
    let mut net = 0.0;
    for floor in &project.floors {
        for v in floor.room_views() {
            if v.kind().outdoor() || v.kind() == RoomKind::Garage {
                continue;
            }
            net += v.area();
            if v.kind() == RoomKind::Corridor {
                corridor += v.area();
            }
            let bb = crate::geometry::Bounds::of(&v.face.net);
            let ratio = bb.width().max(bb.height()) / bb.width().min(bb.height()).max(1.0);
            if ratio > 2.2 && matches!(v.kind(), RoomKind::Living | RoomKind::Bedroom | RoomKind::MasterBedroom) {
                out.push(format!("{} dar ve uzun ({ratio:.1}:1). Bölme duvarını kaydırın veya başka bir alternatifi seçin.", v.name()));
            }
        }
    }
    let house = project.input.mode == PlanMode::House;
    if house && net > 0.0 && corridor / net > 0.11 {
        out.push(format!("Koridor net alanın %{:.0}'i. “koridoru azalt” komutunu deneyin.", 100.0 * corridor / net));
    }
    let issues = analyze(project);
    let errors = issues.iter().filter(|i| i.severity == Severity::Error).count();
    let warnings = issues.iter().filter(|i| i.severity == Severity::Warning).count();
    if errors + warnings > 0 {
        out.push(format!("Kontrol raporunda {errors} hata ve {warnings} uyarı var; Kontrol sekmesinden inceleyin."));
    }
    if project.floors.iter().all(|f| f.furniture.is_empty()) && project.floors.iter().any(|f| !f.walls.is_empty()) {
        out.push("Henüz mobilya yok. Mobilya sekmesindeki “Otomatik yerleştir” ile öneri alabilirsiniz.".into());
    }
    let input = &project.input;
    if house && input.bedrooms >= 3 && input.bathrooms < 2 {
        out.push("3 ve üzeri yatak odasında ikinci banyo konforu artırır.".into());
    }
    if house && Compass::of_side(input.back_faces, input.living_side).daylight() < 0.6 {
        out.push("Salon kuzeye bakıyor; güney veya batı cephesi daha fazla gün ışığı alır.".into());
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn apartman_istegi_anlasilir() {
        let p = super::parse("5 katlı apartman yap, her katta 4 daire olsun, daireler 3+1 120 m²", &Default::default());
        assert_eq!(p.input.mode, super::PlanMode::Block);
        assert_eq!((p.input.block_floors, p.input.apartments.len()), (5, 4));
        let site = parse("3 bloklu site, her blokta 5 katlı ve her katta 2 daire, apartman olsun", &PlanInput::default());
        assert_eq!((site.input.block_count(), site.input.block_floors, site.input.apartments.len()), (3, 5, 2), "{:?}", site.understood);
        assert_eq!(site.input.extra_blocks[1].floors, 5);
        assert_eq!((p.input.apartments[0].bedrooms, p.input.apartments[0].area), (3, 120.0));
    }

    use super::*;

    #[test]
    fn yol_haritasi_ornek_komutu() {
        let p = parse(
            "150 m² tek katlı ev oluştur. 3 yatak odası, geniş salon, ayrı mutfak, 2 banyo, 1 WC, çamaşır odası ve teras olsun. Salon bahçeye baksın.",
            &PlanInput::default(),
        );
        let i = &p.input;
        assert_eq!((i.total_area, i.floors, i.bedrooms, i.bathrooms, i.wcs), (150.0, 1, 3, 2, 1));
        assert!(i.large_living && !i.open_kitchen && i.laundry && i.terrace);
        assert!(!i.garage && !i.balcony && !p.is_edit);
        assert_eq!(i.living_side, Side::Back);
        assert!(p.unknown.is_empty(), "{:?}", p.unknown);
    }

    #[test]
    fn duzenleme_komutlari() {
        let base = PlanInput { bedrooms: 2, total_area: 100.0, garage: true, ..Default::default() };
        let p = parse("bir yatak odası ekle, garajı kaldır", &base);
        assert!(p.is_edit && !p.input.garage);
        assert_eq!(p.input.bedrooms, 3);
        assert_eq!(parse("alanı 20 m² artır", &base).input.total_area, 120.0);
        let p = parse("salonu büyüt", &base);
        assert!(p.input.large_living && p.input.area_requests[0].1 > 24.0);
        assert!(parse("planı aynala", &base).mirror);
        assert!(parse("havuz ekle", &base).unknown.len() == 1);
    }

    #[test]
    fn yazili_sayilar_ve_artı_bir() {
        let p = parse("Dubleks 3+1, iki banyo, açık mutfak, garaj olmasın, 180 metrekare istiyorum", &PlanInput::default());
        assert_eq!((p.input.floors, p.input.bedrooms, p.input.bathrooms, p.input.total_area), (2, 3, 2, 180.0));
        assert!(p.input.open_kitchen && !p.input.garage);
    }
}
