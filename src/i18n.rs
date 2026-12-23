//! Arayüz dili (Türkçe / İngilizce).
//!
//! Uygulamadaki metinler Türkçe yazılmıştır. İngilizce seçildiğinde çizilecek her
//! metin, gömülü sözlük (`i18n/en.tsv`) ile görüntü katmanında çevrilir:
//! tam eşleşme, `{}` yer tutuculu şablon eşleşmesi ve parça parça çeviri.
//! Yayıncı / oluşturan: Emrullah ALKAÇ

use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Tr,
    En,
}

static LANG: AtomicU8 = AtomicU8::new(0);

pub fn lang() -> Lang {
    if LANG.load(Ordering::Relaxed) == 1 {
        Lang::En
    } else {
        Lang::Tr
    }
}

pub fn set_lang(l: Lang) {
    LANG.store(if l == Lang::En { 1 } else { 0 }, Ordering::Relaxed);
    if let Ok(mut c) = cache().lock() {
        c.clear();
    }
}

pub fn is_en() -> bool {
    lang() == Lang::En
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::Tr => "tr",
            Lang::En => "en",
        }
    }
    pub fn from_code(s: &str) -> Lang {
        if s.trim().eq_ignore_ascii_case("en") {
            Lang::En
        } else {
            Lang::Tr
        }
    }
}

/// Dil seçimine göre metin: Türkçe veya İngilizce.
pub fn pick<'a>(tr: &'a str, en: &'a str) -> &'a str {
    if is_en() {
        en
    } else {
        tr
    }
}

/// Bir metni etkin dile çevirir (Türkçe ise aynen döner).
pub fn t(s: &str) -> String {
    if !is_en() {
        return s.to_string();
    }
    translate(s).unwrap_or_else(|| s.to_string())
}

/// `epaint` metin kancası: çeviri gerekmiyorsa `None`.
pub fn hook(s: &str) -> Option<String> {
    if !is_en() {
        return None;
    }
    translate(s)
}

/// Kancayı kurar (bir kez çağrılır).
pub fn install() {
    eframe::egui::epaint::text::set_text_hook(hook);
}

// --------------------------------------------------------------------------

enum Seg {
    Lit(String),
    Ph(String),
}

struct Template {
    segs: Vec<Seg>,
    english: String,
}

struct Dict {
    exact: HashMap<String, String>,
    templates: Vec<Template>,
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('\\') => out.push('\\'),
                Some(o) => {
                    out.push('\\');
                    out.push(o);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn split_template(key: &str) -> Option<Vec<Seg>> {
    let mut segs = Vec::new();
    let mut lit = String::new();
    let mut rest = key;
    let mut any = false;
    while let Some(i) = rest.find('{') {
        let Some(j) = rest[i..].find('}') else { break };
        lit.push_str(&rest[..i]);
        if !lit.is_empty() {
            segs.push(Seg::Lit(std::mem::take(&mut lit)));
        }
        segs.push(Seg::Ph(rest[i..i + j + 1].to_string()));
        any = true;
        rest = &rest[i + j + 1..];
    }
    lit.push_str(rest);
    if !lit.is_empty() {
        segs.push(Seg::Lit(lit));
    }
    // Yan yana iki yer tutucu belirsizdir.
    for w in segs.windows(2) {
        if matches!((&w[0], &w[1]), (Seg::Ph(_), Seg::Ph(_))) {
            return None;
        }
    }
    any.then_some(segs)
}

fn dict() -> &'static Dict {
    static D: OnceLock<Dict> = OnceLock::new();
    D.get_or_init(|| {
        let mut exact = HashMap::new();
        let mut templates = Vec::new();
        for line in include_str!("i18n/en.tsv").lines() {
            let Some((a, b)) = line.split_once('\t') else { continue };
            let (a, b) = (unescape(a), unescape(b));
            if let Some(segs) = split_template(&a) {
                templates.push(Template { segs, english: b });
            } else {
                exact.insert(a, b);
            }
        }
        // Uzun (özgül) şablonlar önce denenir.
        templates.sort_by_key(|t| {
            std::cmp::Reverse(t.segs.iter().map(|s| if let Seg::Lit(l) = s { l.len() } else { 0 }).sum::<usize>())
        });
        Dict { exact, templates }
    })
}

fn cache() -> &'static Mutex<HashMap<String, Option<String>>> {
    static C: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

fn misses() -> &'static Mutex<BTreeSet<String>> {
    static M: OnceLock<Mutex<BTreeSet<String>>> = OnceLock::new();
    M.get_or_init(|| Mutex::new(BTreeSet::new()))
}

/// Çevrilemeyen (Türkçe karakter içeren) metinler; test ve hata ayıklama içindir.
pub fn take_misses() -> Vec<String> {
    let mut m = misses().lock().unwrap();
    let v: Vec<String> = m.iter().cloned().collect();
    m.clear();
    v
}

fn log_misses() -> bool {
    static F: OnceLock<bool> = OnceLock::new();
    *F.get_or_init(|| std::env::var_os("EV_I18N_LOG").is_some())
}

fn translate(s: &str) -> Option<String> {
    if s.is_empty() {
        return None;
    }
    if let Ok(c) = cache().lock() {
        if let Some(v) = c.get(s) {
            return v.clone();
        }
    }
    let r = translate_uncached(s, 0);
    if let Ok(mut c) = cache().lock() {
        if c.len() > 6000 {
            c.clear();
        }
        c.insert(s.to_string(), r.clone());
    }
    if r.is_none() && (log_misses() || cfg!(test)) && has_turkish(s) {
        if let Ok(mut m) = misses().lock() {
            if m.insert(s.to_string()) {
                if let Some(path) = std::env::var_os("EV_I18N_LOG").filter(|p| p != "1") {
                    use std::io::Write;
                    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
                        let _ = writeln!(f, "{}", s.replace('\n', "\\n"));
                    }
                }
            }
        }
    }
    r
}

fn has_turkish(s: &str) -> bool {
    s.chars().any(|c| "çğıöşüÇĞİÖŞÜ".contains(c))
        || s.split(|c: char| !c.is_alphabetic()).any(|w| {
            matches!(w, "Oda" | "Kat" | "Duvar" | "Kapı" | "Yeni" | "Plan" | "Alan" | "Salon" | "Mutfak" | "Banyo")
        })
}

fn translate_uncached(s: &str, depth: u32) -> Option<String> {
    if depth > 6 {
        return None;
    }
    let d = dict();
    if let Some(e) = d.exact.get(s) {
        return Some(e.clone());
    }
    // Baştaki/sondaki boşluk ve noktalama
    let core_start = s.len() - s.trim_start().len();
    let core_end = s.trim_end().len();
    if core_start > 0 || core_end < s.len() {
        let core = &s[core_start..core_end.max(core_start)];
        if !core.is_empty() {
            if let Some(t) = translate_uncached(core, depth + 1) {
                return Some(format!("{}{}{}", &s[..core_start], t, &s[core_end.max(core_start)..]));
            }
        }
    }
    // Madde işareti gibi önekler
    for pre in ["• ", "- ", "⚠ ", "✔ "] {
        if let Some(core) = s.strip_prefix(pre) {
            if let Some(t) = translate_uncached(core, depth + 1) {
                return Some(format!("{pre}{t}"));
            }
        }
    }
    // Şablonlar
    for t in &d.templates {
        if let Some(caps) = match_template(&t.segs, s) {
            return Some(fill(t, &caps, depth));
        }
    }
    // Sondaki noktalama / üç nokta
    for tail in ["...", "…", ".", ":", "!", "?"] {
        if let Some(core) = s.strip_suffix(tail) {
            if !core.is_empty() {
                if let Some(t) = translate_uncached(core, depth + 1) {
                    return Some(format!("{t}{tail}"));
                }
            }
        }
    }
    // Parçalara böl
    split_translate(s, depth)
}

const SEPS: [&str; 14] = ["\n", " · ", " — ", " | ", " → ", ": ", ", ", "; ", " / ", " ve ", " (", ") ", " – ", " - "];

fn split_translate(s: &str, depth: u32) -> Option<String> {
    for sep in SEPS {
        if !s.contains(sep) {
            continue;
        }
        let parts: Vec<&str> = s.split(sep).collect();
        if parts.len() < 2 {
            continue;
        }
        let mut any = false;
        let mut out: Vec<String> = Vec::with_capacity(parts.len());
        for p in &parts {
            match if p.is_empty() { None } else { translate_uncached(p, depth + 1) } {
                Some(t) => {
                    any = true;
                    out.push(t);
                }
                None => out.push((*p).to_string()),
            }
        }
        if any {
            let sep_en = match sep {
                " ve " => " and ",
                o => o,
            };
            return Some(out.join(sep_en));
        }
    }
    None
}

fn match_template<'a>(segs: &[Seg], s: &'a str) -> Option<Vec<&'a str>> {
    let mut caps = Vec::new();
    let mut pos = 0usize;
    let n = segs.len();
    let mut i = 0;
    while i < n {
        match &segs[i] {
            Seg::Lit(l) => {
                if i == 0 {
                    if !s.starts_with(l.as_str()) {
                        return None;
                    }
                    pos = l.len();
                    if n == 1 && s != l {
                        return None;
                    }
                } else if i == n - 1 {
                    // Son sabit parça sonda olmalı
                    if s.len() < pos + l.len() || !s.ends_with(l.as_str()) {
                        return None;
                    }
                    let start = s.len() - l.len();
                    caps.push(&s[pos..start]);
                    pos = s.len();
                } else {
                    let rel = s[pos..].find(l.as_str())?;
                    caps.push(&s[pos..pos + rel]);
                    pos += rel + l.len();
                }
            }
            Seg::Ph(_) => {
                if i == n - 1 {
                    caps.push(&s[pos..]);
                    pos = s.len();
                }
            }
        }
        i += 1;
    }
    if pos != s.len() {
        return None;
    }
    // Boş yakalama kabul edilmez (ör. “{} ve altı” → “ ve altı”).
    if caps.iter().any(|c| c.is_empty()) {
        return None;
    }
    Some(caps)
}

fn fill(t: &Template, caps: &[&str], depth: u32) -> String {
    let phs: Vec<&str> = t.segs.iter().filter_map(|s| if let Seg::Ph(p) = s { Some(p.as_str()) } else { None }).collect();
    let mut used = vec![false; phs.len()];
    let mut out = String::new();
    let mut rest = t.english.as_str();
    while let Some(i) = rest.find('{') {
        let Some(j) = rest[i..].find('}') else { break };
        out.push_str(&rest[..i]);
        let tok = &rest[i..i + j + 1];
        let idx = (0..phs.len())
            .find(|&k| !used[k] && phs[k] == tok)
            .or_else(|| (0..phs.len()).find(|&k| !used[k]));
        match idx {
            Some(k) => {
                used[k] = true;
                let c = caps.get(k).copied().unwrap_or("");
                out.push_str(&translate_uncached(c, depth + 1).unwrap_or_else(|| c.to_string()));
            }
            None => out.push_str(tok),
        }
        rest = &rest[i + j + 1..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sozluk_okunur_ve_cevirir() {
        set_lang(Lang::En);
        assert_eq!(t("Kaydet"), "Save");
        assert_eq!(t("Salon"), "Living room");
        assert_eq!(t("Mutfak: Kapı"), "Kitchen: Door");
        assert_eq!(t("Salon eklendi."), "Living room added.");
        assert_eq!(t("Salon · Mutfak"), "Living room · Kitchen");
        set_lang(Lang::Tr);
        assert_eq!(t("Kaydet"), "Kaydet");
    }
}
