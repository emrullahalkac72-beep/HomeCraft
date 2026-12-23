//! Platform katmanı: masaüstünde dosya iletişim kutuları ve dosya yazma, web (iOS Safari) sürümünde
//! tarayıcıya indirme ve dosya seçici. Uygulamanın geri kalanı bu fonksiyonları kullanır.

use std::path::{Path, PathBuf};

/// Dışarıdan seçilen dosyanın ne için istendiği (web sürümünde seçim eşzamansızdır).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pick {
    Project,
    Image,
}

impl Pick {
    #[cfg(target_arch = "wasm32")]
    fn key(self) -> &'static str {
        match self {
            Pick::Project => "project",
            Pick::Image => "image",
        }
    }
}

/// Kaydetme yeri sorar. Web'de soru yoktur: dosya adı döner ve yazılınca tarayıcı indirir.
pub fn save_dialog(label: &str, exts: &[&str], name: String) -> Option<PathBuf> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        rfd::FileDialog::new().add_filter(label, exts).set_file_name(name).save_file()
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (label, exts);
        Some(PathBuf::from(name))
    }
}

/// Dosyayı yazar (web'de tarayıcıya indirtir).
pub fn write(path: &Path, data: &[u8]) -> std::io::Result<()> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::fs::write(path, data)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let name = path.file_name().map_or_else(|| "dosya".to_string(), |n| n.to_string_lossy().into_owned());
        web::download(&name, data);
        Ok(())
    }
}

/// Masaüstünde iletişim kutusunu açıp yolu verir. Web'de seçimi başlatır, `None` döner;
/// sonuç `take_picked` ile alınır.
pub fn pick_dialog(kind: Pick, label: &str, exts: &[&str]) -> Option<PathBuf> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = kind;
        rfd::FileDialog::new().add_filter(label, exts).pick_file()
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = label;
        let accept: Vec<String> = exts.iter().map(|e| format!(".{e}")).collect();
        web::request_pick(kind.key(), &accept.join(","));
        None
    }
}

/// Web'de bir seçim bekleniyor mu (ekranda "dokunun" bilgisi için).
pub fn pick_waiting() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        web::pick_waiting()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        false
    }
}

/// Web'de tamamlanmış dosya seçimini (ad, içerik) verir.
pub fn take_picked(kind: Pick) -> Option<(String, Vec<u8>)> {
    #[cfg(target_arch = "wasm32")]
    {
        web::take_picked(kind.key())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = kind;
        None
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use js_sys::{Function, Reflect, Uint8Array};
    use wasm_bindgen::{JsCast, JsValue};

    fn window() -> JsValue {
        web_sys::window().map(JsValue::from).unwrap_or(JsValue::NULL)
    }

    pub fn download(name: &str, data: &[u8]) {
        if let Ok(f) = Reflect::get(&window(), &"hcDownload".into()) {
            if let Ok(f) = f.dyn_into::<Function>() {
                let _ = f.call2(&JsValue::NULL, &name.into(), &Uint8Array::from(data));
            }
        }
    }

    pub fn request_pick(kind: &str, accept: &str) {
        let w = window();
        let _ = Reflect::set(&w, &"__hc_pick".into(), &kind.into());
        let _ = Reflect::set(&w, &"__hc_accept".into(), &accept.into());
    }

    pub fn pick_waiting() -> bool {
        Reflect::get(&window(), &"__hc_pick".into()).map(|v| v.is_string()).unwrap_or(false)
    }

    pub fn take_picked(kind: &str) -> Option<(String, Vec<u8>)> {
        let w = window();
        let obj = Reflect::get(&w, &"__hc_picked".into()).ok().filter(|v| v.is_object())?;
        if Reflect::get(&obj, &"kind".into()).ok()?.as_string()? != kind {
            return None;
        }
        let name = Reflect::get(&obj, &"name".into()).ok()?.as_string()?;
        let data = Uint8Array::new(&Reflect::get(&obj, &"data".into()).ok()?).to_vec();
        let _ = Reflect::set(&w, &"__hc_picked".into(), &JsValue::UNDEFINED);
        Some((name, data))
    }
}
