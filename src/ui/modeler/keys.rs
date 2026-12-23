//! 3B Modelleme kısayolları: tüm işlevlerin kaydı, varsayılan tuşlar, kısayol düzenleyici ve kaydetme.

use super::view::{StdView, Tool3, Xform, USER_AXES};
use super::{EvApp, Shape, Sub};
use crate::solid::BoolOp;
use eframe::egui::{self, Key, Modifiers, RichText};
use std::collections::BTreeMap;

/// Tuş + değiştiriciler. `ctrl` Windows/Linux'ta Ctrl, macOS'ta Cmd anlamındadır.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Binding {
    pub key: Key,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

/// Tuş adı: rakamlar "Num3", eksi "Minus", eşittir "Equals" (okunaklı ve belirsiz değil).
fn key_label(k: Key) -> String {
    match k {
        Key::Minus => "Minus".into(),
        Key::Equals => "Equals".into(),
        Key::Plus => "Plus".into(),
        Key::Num0 | Key::Num1 | Key::Num2 | Key::Num3 | Key::Num4 | Key::Num5 | Key::Num6 | Key::Num7 | Key::Num8 | Key::Num9 => {
            format!("Num{}", k.name())
        }
        _ => k.name().to_string(),
    }
}

fn key_from_label(n: &str) -> Option<Key> {
    match n {
        "Minus" => Some(Key::Minus),
        "Equals" => Some(Key::Equals),
        "Plus" => Some(Key::Plus),
        _ => {
            if let Some(d) = n.strip_prefix("Num") {
                if d.len() == 1 {
                    return Key::from_name(d);
                }
            }
            Key::from_name(n)
        }
    }
}

impl Binding {
    pub fn modifiers(&self) -> Modifiers {
        let mut m = if self.ctrl { Modifiers::COMMAND } else { Modifiers::NONE };
        m.shift = self.shift;
        m.alt = self.alt;
        m
    }

    fn count(&self) -> usize {
        self.ctrl as usize + self.shift as usize + self.alt as usize
    }

    /// "Ctrl+Shift+D" biçiminde yazı (kayıt ve görüntü için).
    pub fn text(&self) -> String {
        let mut s = String::new();
        if self.ctrl {
            s += "Ctrl+";
        }
        if self.shift {
            s += "Shift+";
        }
        if self.alt {
            s += "Alt+";
        }
        s + &key_label(self.key)
    }

    pub fn parse(text: &str) -> Option<Binding> {
        let mut b = Binding { key: Key::A, ctrl: false, shift: false, alt: false };
        let mut parts: Vec<&str> = text.split('+').collect();
        let last = parts.pop()?;
        // "Ctrl++" gibi artı tuşu yazımı için.
        let key_name = if last.is_empty() { "Plus" } else { last };
        b.key = key_from_label(key_name)?;
        for p in parts {
            match p.trim().to_lowercase().as_str() {
                "ctrl" | "cmd" | "command" => b.ctrl = true,
                "shift" => b.shift = true,
                "alt" => b.alt = true,
                "" => {}
                _ => return None,
            }
        }
        Some(b)
    }

    /// Uygulamanın başka yerlerinde kullanılan, atanamayan kombinasyonlar.
    pub fn reserved(&self) -> bool {
        let plain = !self.ctrl && !self.shift && !self.alt;
        let ctrl_only = self.ctrl && !self.shift && !self.alt;
        let ctrl_shift = self.ctrl && self.shift && !self.alt;
        (ctrl_only && matches!(self.key, Key::N | Key::O | Key::S | Key::Z | Key::Y))
            || (ctrl_shift && matches!(self.key, Key::S | Key::Z))
            || (plain && matches!(self.key, Key::Num2 | Key::Num3 | Key::Num4 | Key::G))
    }
}

macro_rules! commands {
    ($( $v:ident, $id:literal, $group:literal, $label:literal, $def:literal; )*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum Cmd { $( $v, )* }
        impl Cmd {
            pub const ALL: &'static [Cmd] = &[ $( Cmd::$v, )* ];
            pub fn id(self) -> &'static str { match self { $( Cmd::$v => $id, )* } }
            pub fn group(self) -> &'static str { match self { $( Cmd::$v => $group, )* } }
            pub fn label(self) -> &'static str { match self { $( Cmd::$v => $label, )* } }
            pub fn help(self) -> &'static str { match self {
            Cmd::ToolSelect => "Cisimleri tıklayarak seçer; Ctrl veya Shift ile birden çok cisim seçilir.",
            Cmd::ToolMove => "Seçili cisimleri görünümde sürükleyerek taşır (ok tutamaçlarıyla eksen kilitlenir).",
            Cmd::ToolRotate => "Seçili cisimleri sürükleyerek döndürür.",
            Cmd::ToolScale => "Seçili cisimleri sürükleyerek ölçekler.",
            Cmd::EditToggle => "Seçili cismin köşe, kenar ve yüzlerini düzenlemek için ağ düzenleme kipine girer veya çıkar.",
            Cmd::PivotOrigin => "Kapalıyken döndürme/ölçekleme cismin merkezinden, açıkken kökeninden yapılır.",
            Cmd::ShortcutEditor => "Tüm 3B Modelleme kısayollarını görüntüleyip değiştiren pencereyi açar.",
            Cmd::AddBox => "Sahneye bir kutu ekler.",
            Cmd::AddCylinder => "Sahneye bir silindir ekler.",
            Cmd::AddCone => "Sahneye bir koni ekler.",
            Cmd::AddSphere => "Sahneye bir küre ekler.",
            Cmd::AddTorus => "Sahneye bir halka (simit) ekler.",
            Cmd::ExtrudePlan => "2B plandaki çember, çokgen veya dikdörtgen çizimlerini verilen yükseklikte cisme çevirir.",
            Cmd::ImportHouse => "Evi (duvar, döşeme, kapı/pencere, mobilya, çatı) düzenlenebilir cisimlere çevirir; önceki aktarımın yerine geçer.",
            Cmd::ExportStl => "Cisimleri STL dosyası olarak kaydeder.",
            Cmd::ExportObj => "Cisimleri OBJ dosyası olarak kaydeder.",
            Cmd::Duplicate => "Seçili cisimlerin bir kopyasını oluşturur.",
            Cmd::Delete => "Seçili cisimleri siler.",
            Cmd::DeleteAlt => "Seçili cisimleri siler (ikinci tuş).",
            Cmd::SelectAll => "Bütün cisimleri seçer.",
            Cmd::Deselect => "Seçimi kaldırır.",
            Cmd::MirrorX => "Seçili cisimleri X eksenine göre aynalar.",
            Cmd::MirrorY => "Seçili cisimleri Y eksenine göre aynalar.",
            Cmd::MirrorZ => "Seçili cisimleri Z eksenine göre aynalar.",
            Cmd::Drop => "Cismin tabanını çalışma düzlemine (zemine) indirir.",
            Cmd::Center => "Cismi X ve Y yönünde çalışma düzleminin merkezine alır.",
            Cmd::Isolate => "Seçili olmayan cisimleri gizler.",
            Cmd::ShowAll => "Gizlenen bütün cisimleri tekrar gösterir.",
            Cmd::DistributeX => "Seçili cisimleri X yönünde eşit aralıklarla dağıtır (en az 3 cisim).",
            Cmd::DistributeY => "Seçili cisimleri Y yönünde eşit aralıklarla dağıtır (en az 3 cisim).",
            Cmd::DistributeZ => "Seçili cisimleri Z yönünde eşit aralıklarla dağıtır (en az 3 cisim).",
            Cmd::BoolUnion => "Seçili cisimleri tek cisimde birleştirir (en az iki cisim).",
            Cmd::BoolSubtract => "İlk seçilen cisimden diğerlerini çıkarır.",
            Cmd::BoolIntersect => "Cisimlerin yalnız ortak hacmini bırakır.",
            Cmd::BoolSeparate => "Boolean sonucunu yeniden ayrı parçalarına ayırır.",
            Cmd::Split => "Seçili cismi seçilen eksende verilen sayıda parçaya böler.",
            Cmd::Array => "Seçili cismi verilen adet ve adımla çoğaltarak sıralar.",
            Cmd::ViewPersp => "Perspektif kameraya döner.",
            Cmd::ViewFront => "Ön görünüme geçer.",
            Cmd::ViewBack => "Arka görünüme geçer.",
            Cmd::ViewRight => "Sağ görünüme geçer.",
            Cmd::ViewLeft => "Sol görünüme geçer.",
            Cmd::ViewTop => "Üst görünüme geçer.",
            Cmd::ViewBottom => "Alt görünüme geçer.",
            Cmd::ToggleOrtho => "Ortografik (perspektifsiz) ve perspektif kamera arasında geçiş yapar.",
            Cmd::ZoomIn => "Görünümü yakınlaştırır.",
            Cmd::ZoomOut => "Görünümü uzaklaştırır.",
            Cmd::FitAll => "Bütün cisimleri görünüme sığdırır.",
            Cmd::FocusSelection => "Kamerayı seçili cisimlere odaklar.",
            Cmd::ShadedMode => "Gölgeli (dolu) görünüme geçer.",
            Cmd::WireMode => "Tel kafes görünümünü açar/kapatır.",
            Cmd::EdgesToggle => "Cisim kenar çizgilerini gösterir/gizler.",
            Cmd::AxesToggle => "Eksen göstergelerini açar/kapatır.",
            Cmd::HouseToggle => "Evi cisimlerle birlikte gösterir/gizler.",
            Cmd::SubVert => "Ağ düzenlemede köşe seçimine geçer.",
            Cmd::SubEdge => "Ağ düzenlemede kenar seçimine geçer.",
            Cmd::SubFace => "Ağ düzenlemede yüz seçimine geçer.",
            Cmd::EditInvert => "Düzenleme seçimini tersine çevirir.",
            Cmd::EditClear => "Düzenlemede seçili öğeleri bırakır.",
            Cmd::EditXray => "Açıkken arkadaki öğeler de seçilir.",
            Cmd::EditExtrude => "Seçili yüzleri dışarı çıkarır.",
            Cmd::EditExtrudeEdge => "Seçili kenarları komşu yüzlerin normali yönünde çıkarır; araya kanat yüzü eklenir.",
            Cmd::EditExtrudeVert => "Seçili köşeyi normal yönünde sivri uca çevirir (negatif mesafe çukur açar).",
            Cmd::EditInset => "Seçili yüzlerin içine küçük bir yüz ekler.",
            Cmd::EditSubdivide => "Seçili yüzleri böler.",
            Cmd::EditSimplify => "Aynı düzlemdeki bitişik yüzleri (üçgenlenmiş kapaklar, bölünmüş duvarlar) tek yüzde toplar; yüz sayısını azaltır.",
            Cmd::EditMergeFaces => "Bitişik, aynı düzlemdeki seçili yüzleri tek yüzde birleştirir (Yüz: böl işleminin tersi).",
            Cmd::EditCutFace => "Seçili yüzün üzerinde iki nokta tıklayın; yüz bu noktalardan geçen çizgi boyunca ikiye bölünür (köşe ve kenar ortalarına yapışır).",
            Cmd::EditFlip => "Seçili yüzlerin yönünü ters çevirir.",
            Cmd::EditSplitEdges => "Seçili kenarları ortadan böler.",
            Cmd::EditCollapse => "Seçili kenarları tek köşeye büzer.",
            Cmd::EditChamfer => "Seçili köşelere pah kırar.",
            Cmd::EditMerge => "Seçili köşeleri tek noktada birleştirir.",
            Cmd::EditSubdivideAll => "Cismin bütün yüzlerini böler.",
            Cmd::EditSelectLoop => "Seçili kenarların halkasını seçer (Alt+tık ile de olur).",
            Cmd::EditSelectRing => "Seçili kenarların kesitini (paralel kenar dizisi) seçer (Ctrl+Alt+tık).",
            Cmd::EditBridge => "İki yüz grubu veya iki açık kenar halkası arasında köprü kurar (Blender: Bridge Edge Loops).",
            Cmd::EditSpin => "Seçili yüzleri bir eksen çevresinde döndürerek yüzey oluşturur (Blender: Spin).",
            Cmd::EditProportional => "Taşı/döndür/ölçekle işlemlerinde yakındaki köşeleri de yumuşak düşüşle etkiler.",
            Cmd::EditBevel => "Seçili kenarları pahlar (Blender: Bevel). Uç köşeler 3 yüze bağlı olmalı.",
            Cmd::EditLoopCut => "Seçili kenarın geçtiği dörtgen halkayı kesitlerle böler (Blender: Loop Cut).",
            Cmd::EditSmooth => "Cismi Catmull-Clark ile yumuşatır; her basışta bir seviye (Blender: Subdivision Surface).",
            Cmd::EditSolidify => "Yüzeye kalınlık verir; açık kenarlar kapatılır (Blender: Solidify).",
            Cmd::EditMove => "Seçili öğeleri sayısal değerle taşır.",
            Cmd::EditScale => "Seçili öğeleri sayısal değerle ölçekler.",
            Cmd::EditRotX => "Seçili öğeleri X çevresinde sayısal döndürür.",
            Cmd::EditRotY => "Seçili öğeleri Y çevresinde sayısal döndürür.",
            Cmd::EditRotZ => "Seçili öğeleri Z çevresinde sayısal döndürür.",
                _ => "",
            } }
            pub fn default_text(self) -> &'static str { match self { $( Cmd::$v => $def, )* } }
            pub fn from_id(id: &str) -> Option<Cmd> { match id { $( $id => Some(Cmd::$v), )* _ => None } }
        }
    };
}

commands! {
    ToolSelect, "arac_sec", "Araçlar", "Seç aracı", "Q";
    ToolMove, "arac_tasi", "Araçlar", "Taşı aracı", "W";
    ToolRotate, "arac_dondur", "Araçlar", "Döndür aracı", "E";
    ToolScale, "arac_olcekle", "Araçlar", "Ölçekle aracı", "R";
    EditToggle, "duzenle_ac", "Araçlar", "Ağ düzenleme kipine gir / çık", "Enter";
    PivotOrigin, "kok_etrafinda", "Araçlar", "Köken etrafında dönüştür (aç/kapat)", "-";
    ShortcutEditor, "kisayol_duzenleyici", "Araçlar", "Kısayol düzenleyiciyi aç", "Ctrl+K";

    AddBox, "ekle_kutu", "Cisim ekle", "Kutu ekle", "Ctrl+Alt+Num1";
    AddCylinder, "ekle_silindir", "Cisim ekle", "Silindir ekle", "Ctrl+Alt+Num2";
    AddCone, "ekle_koni", "Cisim ekle", "Koni ekle", "Ctrl+Alt+Num3";
    AddSphere, "ekle_kure", "Cisim ekle", "Küre ekle", "Ctrl+Alt+Num4";
    AddTorus, "ekle_halka", "Cisim ekle", "Halka ekle", "Ctrl+Alt+Num5";
    ExtrudePlan, "cizimden_yukselt", "Cisim ekle", "Çizimden yükselt", "Ctrl+Alt+Num6";
    ImportHouse, "evi_aktar", "Cisim ekle", "Evi 3B cismine çevir", "Ctrl+Alt+Num7";
    ExportStl, "stl_kaydet", "Cisim ekle", "STL kaydet", "Ctrl+E";
    ExportObj, "obj_kaydet", "Cisim ekle", "OBJ kaydet", "Ctrl+Shift+E";

    Duplicate, "kopyala", "Düzen", "Kopyala (çoğalt)", "Ctrl+D";
    Delete, "sil", "Düzen", "Sil", "Delete";
    DeleteAlt, "sil_alt", "Düzen", "Sil (alternatif)", "Backspace";
    SelectAll, "tumunu_sec", "Düzen", "Tümünü seç", "Ctrl+A";
    Deselect, "secimi_kaldir", "Düzen", "Seçimi kaldır", "Escape";
    MirrorX, "aynala_x", "Düzen", "X'e göre aynala", "Alt+X";
    MirrorY, "aynala_y", "Düzen", "Y'ye göre aynala", "Alt+Y";
    MirrorZ, "aynala_z", "Düzen", "Z'ye göre aynala", "Alt+Z";
    Drop, "zemine_oturt", "Düzen", "Zemine oturt", "D";
    Center, "merkeze_al", "Düzen", "Merkeze al (X,Y)", "C";
    Isolate, "yalniz_goster", "Düzen", "Yalnız seçiliyi göster", "I";
    ShowAll, "hepsini_goster", "Düzen", "Hepsini göster", "Alt+H";
    AlignXMin, "hizala_x_min", "Hizala", "X: en küçüğe hizala", "-";
    AlignXMid, "hizala_x_orta", "Hizala", "X: ortaya hizala", "-";
    AlignXMax, "hizala_x_maks", "Hizala", "X: en büyüğe hizala", "-";
    AlignYMin, "hizala_y_min", "Hizala", "Y: en küçüğe hizala", "-";
    AlignYMid, "hizala_y_orta", "Hizala", "Y: ortaya hizala", "-";
    AlignYMax, "hizala_y_maks", "Hizala", "Y: en büyüğe hizala", "-";
    AlignZMin, "hizala_z_min", "Hizala", "Z: en küçüğe hizala", "-";
    AlignZMid, "hizala_z_orta", "Hizala", "Z: ortaya hizala", "-";
    AlignZMax, "hizala_z_maks", "Hizala", "Z: en büyüğe hizala", "-";
    DistributeX, "dagit_x", "Hizala", "X: eşit dağıt", "-";
    DistributeY, "dagit_y", "Hizala", "Y: eşit dağıt", "-";
    DistributeZ, "dagit_z", "Hizala", "Z: eşit dağıt", "-";

    BoolUnion, "bool_birlestir", "Boolean ve bölme", "Birleştir", "Ctrl+Shift+U";
    BoolSubtract, "bool_cikar", "Boolean ve bölme", "Çıkar", "Ctrl+Shift+M";
    BoolIntersect, "bool_kesistir", "Boolean ve bölme", "Kesiştir", "Ctrl+Shift+I";
    BoolSeparate, "bool_ayir", "Boolean ve bölme", "Ayır", "Ctrl+Shift+P";
    Split, "bol", "Boolean ve bölme", "Parçalara böl", "Ctrl+B";
    Array, "dizi", "Boolean ve bölme", "Dizi oluştur", "Ctrl+R";

    ViewPersp, "gorunum_perspektif", "Görünüm", "Perspektif", "Ctrl+Num0";
    ViewFront, "gorunum_on", "Görünüm", "Ön görünüm", "Ctrl+Num1";
    ViewBack, "gorunum_arka", "Görünüm", "Arka görünüm", "Ctrl+Shift+Num1";
    ViewRight, "gorunum_sag", "Görünüm", "Sağ görünüm", "Ctrl+Num3";
    ViewLeft, "gorunum_sol", "Görünüm", "Sol görünüm", "Ctrl+Shift+Num3";
    ViewTop, "gorunum_ust", "Görünüm", "Üst görünüm", "Ctrl+Num7";
    ViewBottom, "gorunum_alt", "Görünüm", "Alt görünüm", "Ctrl+Shift+Num7";
    ToggleOrtho, "ortografik", "Görünüm", "Ortografik / perspektif", "Ctrl+Num5";
    ZoomIn, "yakinlastir", "Görünüm", "Yakınlaştır", "Equals";
    ZoomOut, "uzaklastir", "Görünüm", "Uzaklaştır", "Minus";
    FitAll, "tumunu_sigdir", "Görünüm", "Tümünü sığdır", "Shift+F";
    FocusSelection, "secime_odaklan", "Görünüm", "Seçime odaklan", "F";
    ShadedMode, "golgeli", "Görünüm", "Gölgeli kip", "-";
    WireMode, "tel_kafes", "Görünüm", "Tel kafes (aç/kapat)", "Z";
    EdgesToggle, "kenarlar", "Görünüm", "Kenarları göster (aç/kapat)", "Shift+Z";
    AxesToggle, "eksenler", "Görünüm", "Eksenleri göster (aç/kapat)", "Shift+A";
    HouseToggle, "evi_goster", "Görünüm", "Evi de göster (aç/kapat)", "H";

    SubVert, "kip_kose", "Ağ düzenleme", "Köşe kipi", "Alt+Num1";
    SubEdge, "kip_kenar", "Ağ düzenleme", "Kenar kipi", "Alt+Num2";
    SubFace, "kip_yuz", "Ağ düzenleme", "Yüz kipi", "Alt+Num3";
    EditInvert, "duz_ters_cevir", "Ağ düzenleme", "Seçimi ters çevir", "Ctrl+I";
    EditClear, "duz_secimi_kaldir", "Ağ düzenleme", "Düzenleme seçimini kaldır", "Alt+A";
    EditXray, "duz_xray", "Ağ düzenleme", "Arka öğeleri de seç (X-ray)", "X";
    EditExtrude, "duz_cikar", "Ağ düzenleme", "Yüz: çıkar (Extrude)", "Shift+E";
    EditExtrudeEdge, "duz_kenar_cikar", "Ağ düzenleme", "Kenar: çıkar (Extrude)", "Alt+E";
    EditExtrudeVert, "duz_kose_cikar", "Ağ düzenleme", "Köşe: çıkar (Extrude)", "Alt+V";
    EditInset, "duz_iceri_ekle", "Ağ düzenleme", "Yüz: içeri ekle (Inset)", "Shift+I";
    EditSubdivide, "duz_yuz_bol", "Ağ düzenleme", "Yüz: böl", "Shift+D";
    EditMergeFaces, "duz_yuz_birlestir", "Ağ düzenleme", "Yüz: birleştir", "Shift+J";
    EditCutFace, "duz_yuz_kes", "Ağ düzenleme", "Yüz: çizgiyle böl (fareyle)", "Shift+K";
    EditSimplify, "duz_sadelestir", "Ağ düzenleme", "Düz yüzleri sadeleştir", "Shift+Q";
    EditFlip, "duz_yon_cevir", "Ağ düzenleme", "Yüz: yönü ters çevir", "Shift+N";
    EditSplitEdges, "duz_kenar_bol", "Ağ düzenleme", "Kenar: ortadan böl", "Shift+S";
    EditCollapse, "duz_kenar_buz", "Ağ düzenleme", "Kenar: büz", "Shift+C";
    EditChamfer, "duz_kose_pah", "Ağ düzenleme", "Köşe: pah", "Shift+B";
    EditMerge, "duz_kose_birlestir", "Ağ düzenleme", "Köşe: birleştir", "Shift+M";
    EditSubdivideAll, "duz_hepsini_bol", "Ağ düzenleme", "Tüm yüzleri böl", "Shift+W";
    EditSelectLoop, "duz_kenar_halka", "Ağ düzenleme", "Kenar halkası seç", "Alt+L";
    EditSelectRing, "duz_kenar_kesit", "Ağ düzenleme", "Kenar kesiti (ring) seç", "Alt+K";
    EditBridge, "duz_kopru", "Ağ düzenleme", "Köprü kur (Bridge)", "Alt+G";
    EditSpin, "duz_spin", "Ağ düzenleme", "Döndürerek yüzey (Spin)", "Alt+N";
    EditProportional, "duz_orantili", "Ağ düzenleme", "Orantılı düzenleme aç/kapat", "O";
    EditBevel, "duz_kenar_pah", "Ağ düzenleme", "Kenar: pah (Bevel)", "Alt+B";
    EditLoopCut, "duz_dongu_kes", "Ağ düzenleme", "Kenar: döngü kes (Loop Cut)", "Alt+R";
    EditSmooth, "duz_yumusat", "Ağ düzenleme", "Yumuşat (Subdivision Surface)", "Alt+W";
    EditSolidify, "duz_kalinlastir", "Ağ düzenleme", "Kalınlaştır (Solidify)", "Alt+T";
    EditMove, "duz_tasi", "Ağ düzenleme", "Sayısal taşı", "Alt+M";
    EditScale, "duz_olcekle", "Ağ düzenleme", "Sayısal ölçekle", "Alt+S";
    EditRotX, "duz_dondur_x", "Ağ düzenleme", "Sayısal döndür X", "-";
    EditRotY, "duz_dondur_y", "Ağ düzenleme", "Sayısal döndür Y", "-";
    EditRotZ, "duz_dondur_z", "Ağ düzenleme", "Sayısal döndür Z", "-";
}

/// Komut -> tuş eşlemesi.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyMap {
    map: BTreeMap<Cmd, Option<Binding>>,
}

impl Default for KeyMap {
    fn default() -> Self {
        Self { map: Cmd::ALL.iter().map(|c| (*c, if c.default_text() == "-" { None } else { Binding::parse(c.default_text()) })).collect() }
    }
}

impl KeyMap {
    pub fn get(&self, c: Cmd) -> Option<Binding> {
        self.map.get(&c).copied().flatten()
    }

    /// Kısa gösterim: "Ctrl+D" ya da boş.
    pub fn text(&self, c: Cmd) -> String {
        self.get(c).map(|b| b.text()).unwrap_or_default()
    }

    /// "Seç (Q)" gibi: tuş atanmamışsa yalnız ad.
    pub fn hint(&self, label: &str, c: Cmd) -> String {
        match self.get(c) {
            Some(b) => format!("{label} ({})", b.text()),
            None => label.to_string(),
        }
    }

    /// Atanmış komutların hangisinde bu tuş var (`except` hariç).
    pub fn owner(&self, b: Binding, except: Cmd) -> Option<Cmd> {
        self.map.iter().find(|(c, v)| **c != except && **v == Some(b)).map(|(c, _)| *c)
    }

    /// Tuşu atar. Başka komutta varsa oradan alır ve onu döndürür; ayrılmış tuşlarda `Err`.
    pub fn assign(&mut self, c: Cmd, b: Binding) -> Result<Option<Cmd>, String> {
        if b.reserved() {
            return Err(format!("{} tuşu uygulamada başka bir iş için ayrılmıştır.", b.text()));
        }
        let taken = self.owner(b, c);
        if let Some(o) = taken {
            self.map.insert(o, None);
        }
        self.map.insert(c, Some(b));
        Ok(taken)
    }

    pub fn clear(&mut self, c: Cmd) {
        self.map.insert(c, None);
    }

    pub fn reset(&mut self, c: Cmd) -> Option<Cmd> {
        let def = Binding::parse(c.default_text());
        let taken = def.and_then(|b| self.owner(b, c));
        if let Some(o) = taken {
            self.map.insert(o, None);
        }
        self.map.insert(c, def);
        taken
    }

    pub fn reset_all(&mut self) {
        *self = KeyMap::default();
    }

    pub fn is_default(&self, c: Cmd) -> bool {
        self.get(c) == Binding::parse(c.default_text())
    }

    /// Dosya biçimi: her satır `kimlik=Ctrl+D` ya da `kimlik=-`.
    pub fn serialize(&self) -> String {
        self.map.iter().map(|(c, b)| format!("{}={}\n", c.id(), b.map_or("-".to_string(), |b| b.text()))).collect()
    }

    pub fn parse(text: &str) -> KeyMap {
        let mut km = KeyMap::default();
        for line in text.lines() {
            let Some((id, val)) = line.split_once('=') else { continue };
            let Some(c) = Cmd::from_id(id.trim()) else { continue };
            let val = val.trim();
            if val == "-" {
                km.map.insert(c, None);
            } else if let Some(b) = Binding::parse(val) {
                km.map.insert(c, Some(b));
            }
        }
        km
    }

    /// Basılı kısayollar, en çok değiştiricili olan önce.
    fn pressed_order(&self) -> Vec<(Cmd, Binding)> {
        let mut v: Vec<(Cmd, Binding)> = self.map.iter().filter_map(|(c, b)| b.map(|b| (*c, b))).collect();
        v.sort_by_key(|(_, b)| std::cmp::Reverse(b.count()));
        v
    }
}

/// Düzenleyici penceresinin durumu.
#[derive(Default)]
pub struct KeyEditor {
    pub open: bool,
    pub capture: Option<Cmd>,
    pub filter: String,
    pub note: String,
}

fn shape_for(c: Cmd) -> Option<Shape> {
    Some(match c {
        Cmd::AddBox => Shape::Box { w: 1000.0, d: 1000.0, h: 1000.0, bevel: 0.0, segments: 1 },
        Cmd::AddCylinder => Shape::Cylinder { r: 500.0, h: 1000.0, sides: 32, bevel: 0.0, segments: 1 },
        Cmd::AddCone => Shape::Cone { r: 500.0, r_top: 0.0, h: 1000.0, sides: 32, bevel: 0.0, segments: 1 },
        Cmd::AddSphere => Shape::Sphere { r: 500.0, sides: 32 },
        Cmd::AddTorus => Shape::Torus { r: 500.0, tube: 120.0, sides: 32 },
        _ => return None,
    })
}

impl EvApp {
    /// Fare üzerine gelince komutun adı, açıklaması ve güncel kısayolu gösterilir.
    pub(super) fn tip(&self, r: egui::Response, c: Cmd) -> egui::Response {
        let key = self.modeler.keys.text(c);
        r.on_hover_ui(|ui| {
            ui.set_max_width(280.0);
            ui.strong(c.label());
            let h = c.help();
            if !h.is_empty() {
                ui.label(h);
            }
            ui.horizontal(|ui| {
                ui.label("Kısayol:");
                if key.is_empty() {
                    ui.weak("atanmamış");
                } else {
                    ui.monospace(&key);
                }
            });
        })
    }

    /// Tuşları okur ve basılan kısayolların komutlarını çalıştırır.
    pub(super) fn model_shortcuts(&mut self, ui: &mut egui::Ui, cam: &mut crate::renderer_3d::Camera) {
        if self.modeler.key_editor.capture.is_some() || ui.ctx().wants_keyboard_input() {
            return;
        }
        for (c, b) in self.modeler.keys.pressed_order() {
            if ui.input_mut(|i| i.consume_key(b.modifiers(), b.key)) {
                self.run_cmd(c, cam);
            }
        }
    }

    /// 3B Modelleme sağ tık menüsü: bütün komutlar gruplarıyla, kısayollarıyla. `true`: bir komut çalıştı.
    pub fn modeler_context_menu(&mut self, ui: &mut egui::Ui, cam: &mut crate::renderer_3d::Camera) -> bool {
        let editing = self.modeler.edit.is_some();
        let mut acted = false;
        let mut groups: Vec<&str> = Vec::new();
        for c in Cmd::ALL {
            if !groups.contains(&c.group()) {
                groups.push(c.group());
            }
        }
        ui.set_min_width(190.0);
        for g in groups {
            // Ağ düzenleme komutları yalnız düzenleme kipinde anlamlıdır.
            if g == "Ağ düzenleme" && !editing {
                continue;
            }
            ui.menu_button(g, |ui| {
                ui.set_min_width(260.0);
                for c in Cmd::ALL.iter().copied().filter(|c| c.group() == g) {
                    let text = self.modeler.keys.text(c);
                    let r = ui.add(egui::Button::new(c.label()).shortcut_text(text));
                    let help = c.help();
                    let r = if help.is_empty() { r } else { r.on_hover_text(help) };
                    if r.clicked() {
                        self.run_cmd(c, cam);
                        acted = true;
                        ui.close();
                    }
                }
            });
        }
        ui.separator();
        for (view, text) in [(super::super::View::Plan, "2B plana geç"), (super::super::View::Model, "3B modele geç")] {
            if ui.button(text).clicked() {
                self.view = view;
                ui.close();
            }
        }
        ui.menu_button("Dosya", |ui| self.file_menu(ui));
        acted
    }

    /// Bir 3B Modelleme komutunu çalıştırır (kısayol, düğme ve menülerin ortak yolu).
    pub fn run_cmd(&mut self, c: Cmd, cam: &mut crate::renderer_3d::Camera) {
        use super::min_dist;
        use Cmd as C;
        let editing = self.modeler.edit.is_some();
        let n_sel = self.modeler.selected.len();
        match c {
            C::ToolSelect => self.modeler.tool = Tool3::Select,
            C::ToolMove => self.modeler.tool = Tool3::Move,
            C::ToolRotate => self.modeler.tool = Tool3::Rotate,
            C::ToolScale => self.modeler.tool = Tool3::Scale,
            C::EditToggle => self.model_toggle_edit(),
            C::PivotOrigin => self.modeler.pivot_origin = !self.modeler.pivot_origin,
            C::ShortcutEditor => self.modeler.key_editor.open = !self.modeler.key_editor.open,
            C::AddBox | C::AddCylinder | C::AddCone | C::AddSphere | C::AddTorus => {
                if let Some(s) = shape_for(c) {
                    self.model_add(s);
                }
            }
            C::ExtrudePlan => self.model_extrude(),
            C::ImportHouse => self.model_import_house(),
            C::ExportStl => self.model_export_dialog("stl"),
            C::ExportObj => self.model_export_dialog("obj"),
            C::Duplicate => self.model_duplicate(),
            C::Delete | C::DeleteAlt => self.model_delete(),
            C::SelectAll => self.model_select_all(),
            C::Deselect => self.model_escape(),
            C::MirrorX => self.model_mirror(0),
            C::MirrorY => self.model_mirror(1),
            C::MirrorZ => self.model_mirror(2),
            C::Drop => self.model_drop(),
            C::Center => self.model_center(),
            C::Isolate => self.model_isolate(),
            C::ShowAll => {
                for s in &mut self.project.solids {
                    s.visible = true;
                }
            }
            C::AlignXMin | C::AlignXMid | C::AlignXMax | C::AlignYMin | C::AlignYMid | C::AlignYMax | C::AlignZMin | C::AlignZMid | C::AlignZMax => {
                if n_sel >= 2 {
                    let i = match c {
                        C::AlignXMin | C::AlignXMid | C::AlignXMax => 0,
                        C::AlignYMin | C::AlignYMid | C::AlignYMax => 1,
                        _ => 2,
                    };
                    let mode = match c {
                        C::AlignXMin | C::AlignYMin | C::AlignZMin => 0,
                        C::AlignXMid | C::AlignYMid | C::AlignZMid => 1,
                        _ => 2,
                    };
                    self.model_align(i, mode);
                }
            }
            C::DistributeX | C::DistributeY | C::DistributeZ => {
                if n_sel >= 3 {
                    self.model_distribute(match c {
                        C::DistributeX => 0,
                        C::DistributeY => 1,
                        _ => 2,
                    });
                }
            }
            C::BoolUnion => self.model_boolean(BoolOp::ALL[0]),
            C::BoolSubtract => self.model_boolean(BoolOp::ALL[1]),
            C::BoolIntersect => self.model_boolean(BoolOp::ALL[2]),
            C::BoolSeparate => self.model_separate(),
            C::Split => self.model_split(),
            C::Array => self.model_array(),
            C::ViewPersp => StdView::Persp.apply(cam),
            C::ViewFront => StdView::Front.apply(cam),
            C::ViewBack => StdView::Back.apply(cam),
            C::ViewRight => StdView::Right.apply(cam),
            C::ViewLeft => StdView::Left.apply(cam),
            C::ViewTop => StdView::Top.apply(cam),
            C::ViewBottom => StdView::Bottom.apply(cam),
            C::ToggleOrtho => cam.ortho = !cam.ortho,
            C::ZoomIn => cam.dist = (cam.dist / 1.25).clamp(min_dist(cam.ortho), 300_000.0),
            C::ZoomOut => cam.dist = (cam.dist * 1.25).clamp(min_dist(cam.ortho), 300_000.0),
            C::FitAll => *cam = self.fit_camera(*cam, false),
            C::FocusSelection => {
                if n_sel > 0 {
                    *cam = self.fit_camera(*cam, true);
                }
            }
            C::ShadedMode => self.modeler.wire = false,
            C::WireMode => self.modeler.wire = !self.modeler.wire,
            C::EdgesToggle => self.modeler.edges_on = !self.modeler.edges_on,
            C::AxesToggle => self.modeler.axes_on = !self.modeler.axes_on,
            C::HouseToggle => self.modeler.show_house = !self.modeler.show_house,
            C::SubVert if editing => self.edit_set_sub(Sub::Vert),
            C::SubEdge if editing => self.edit_set_sub(Sub::Edge),
            C::SubFace if editing => self.edit_set_sub(Sub::Face),
            C::EditInvert if editing => self.edit_invert(),
            C::EditClear if editing => {
                if let Some(e) = self.modeler.edit.as_mut() {
                    e.clear();
                }
            }
            C::EditXray if editing => {
                if let Some(e) = self.modeler.edit.as_mut() {
                    e.xray = !e.xray;
                }
            }
            C::EditExtrude if editing => self.edit_extrude(self.modeler.extrude_dist),
            C::EditExtrudeEdge if editing => self.edit_extrude_edges(self.modeler.extrude_dist),
            C::EditExtrudeVert if editing => self.edit_extrude_verts(self.modeler.extrude_dist),
            C::EditInset if editing => self.edit_inset(self.modeler.inset_amount),
            C::EditSubdivide if editing => self.edit_subdivide(),
            C::EditSimplify if editing => self.edit_simplify(),
            C::EditMergeFaces if editing => self.edit_merge_faces(),
            C::EditCutFace if editing => self.edit_toggle_cut(),
            C::EditFlip if editing => self.edit_flip(),
            C::EditSplitEdges if editing => self.edit_split_edges(),
            C::EditCollapse if editing => self.edit_collapse_edges(),
            C::EditChamfer if editing => self.edit_chamfer(self.modeler.chamfer_dist),
            C::EditMerge if editing => self.edit_merge_vertices(),
            C::EditSubdivideAll if editing => self.edit_subdivide_all(),
            C::EditSelectLoop if editing => self.edit_select_loop(false),
            C::EditSelectRing if editing => self.edit_select_loop(true),
            C::EditBridge if editing => self.edit_bridge(),
            C::EditSpin if editing => self.edit_spin(),
            C::EditProportional if editing => self.modeler.prop_on = !self.modeler.prop_on,
            C::EditBevel if editing => self.edit_bevel(self.modeler.bevel_width),
            C::EditLoopCut if editing => self.edit_loop_cut(self.modeler.cut_count),
            C::EditSmooth if editing => self.edit_smooth(),
            C::EditSolidify if editing => self.edit_solidify(self.modeler.solid_thick),
            C::EditMove if editing => {
                let d = self.modeler.edit_delta;
                self.edit_numeric(Xform::Move([d[0], -d[1], d[2]]));
            }
            C::EditScale if editing => {
                let f = self.modeler.edit_scale;
                self.edit_numeric(Xform::Scale(None, [1.0, 0.0, 0.0], f));
            }
            C::EditRotX | C::EditRotY | C::EditRotZ if editing => {
                let k = match c {
                    C::EditRotX => 0,
                    C::EditRotY => 1,
                    _ => 2,
                };
                let ang = self.modeler.edit_angle.to_radians();
                self.edit_numeric(Xform::Rotate(k, USER_AXES[k], ang));
            }
            _ => {}
        }
    }

    /// Ayarı kullanıcı klasörüne yazar.
    pub fn save_keymap(&self) {
        if let Some(path) = self.autosave_path.as_ref().map(|p| p.with_file_name("kisayol3d.txt")) {
            let _ = path.parent().map(std::fs::create_dir_all);
            let _ = std::fs::write(path, self.modeler.keys.serialize());
        }
    }

    pub fn load_keymap(&mut self) {
        if let Some(path) = self.autosave_path.as_ref().map(|p| p.with_file_name("kisayol3d.txt")) {
            if let Ok(t) = std::fs::read_to_string(path) {
                self.modeler.keys = KeyMap::parse(&t);
            }
        }
    }

    /// Kısayol düzenleyici penceresi.
    pub(super) fn key_editor_window(&mut self, ctx: &egui::Context) {
        if !self.modeler.key_editor.open {
            return;
        }
        // Tuş yakalama: basılan ilk tuş (Esc iptal eder).
        if let Some(target) = self.modeler.key_editor.capture {
            let found = ctx.input(|i| {
                i.events.iter().find_map(|e| match e {
                    egui::Event::Key { key, pressed: true, modifiers, repeat: false, .. } => Some((*key, *modifiers)),
                    _ => None,
                })
            });
            if let Some((key, m)) = found {
                self.modeler.key_editor.capture = None;
                if key == Key::Escape && !m.any() {
                    self.modeler.key_editor.note = "Atama iptal edildi.".into();
                } else {
                    let b = Binding { key, ctrl: m.command, shift: m.shift, alt: m.alt };
                    match self.modeler.keys.assign(target, b) {
                        Ok(Some(other)) => {
                            self.modeler.key_editor.note = format!("{} tuşu “{}” komutundan alınıp “{}” komutuna verildi.", b.text(), other.label(), target.label());
                            self.save_keymap();
                        }
                        Ok(None) => {
                            self.modeler.key_editor.note = format!("“{}” → {}", target.label(), b.text());
                            self.save_keymap();
                        }
                        Err(e) => self.modeler.key_editor.note = e,
                    }
                }
                ctx.request_repaint();
            }
        }
        let mut open = true;
        let mut changed = false;
        let mut reset_all = false;
        egui::Window::new("Modelleme kısayolları").open(&mut open).default_width(560.0).default_height(560.0).resizable(true).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Ara");
                ui.text_edit_singleline(&mut self.modeler.key_editor.filter);
                if ui.button("Hepsini varsayılana döndür").clicked() {
                    reset_all = true;
                }
            });
            ui.label(RichText::new("Bir komutun tuş düğmesine tıklayın, sonra yeni kısayola basın (Esc: iptal). Başka komutta kullanılan tuş otomatik oradan alınır.").small());
            if !self.modeler.key_editor.note.is_empty() {
                ui.colored_label(egui::Color32::from_rgb(200, 120, 30), self.modeler.key_editor.note.clone());
            }
            ui.separator();
            let filter = self.modeler.key_editor.filter.to_lowercase();
            egui::ScrollArea::vertical().show(ui, |ui| {
                let mut groups: Vec<&'static str> = Vec::new();
                for c in Cmd::ALL {
                    if !groups.contains(&c.group()) {
                        groups.push(c.group());
                    }
                }
                for g in groups {
                    let cmds: Vec<Cmd> = Cmd::ALL.iter().copied().filter(|c| c.group() == g && (filter.is_empty() || c.label().to_lowercase().contains(&filter) || self.modeler.keys.text(*c).to_lowercase().contains(&filter))).collect();
                    if cmds.is_empty() {
                        continue;
                    }
                    egui::CollapsingHeader::new(RichText::new(g).strong()).default_open(true).id_salt(g).show(ui, |ui| {
                        egui::Grid::new(("keys", g)).num_columns(4).spacing([10.0, 4.0]).show(ui, |ui| {
                            for c in cmds {
                                ui.label(c.label());
                                let capturing = self.modeler.key_editor.capture == Some(c);
                                let text = if capturing { "Tuşa basın…".to_string() } else { self.modeler.keys.get(c).map_or("— atanmamış —".to_string(), |b| b.text()) };
                                if ui.add_sized([150.0, 22.0], egui::Button::new(text).selected(capturing)).clicked() {
                                    self.modeler.key_editor.capture = if capturing { None } else { Some(c) };
                                    self.modeler.key_editor.note.clear();
                                }
                                if ui.small_button("Temizle").clicked() {
                                    self.modeler.keys.clear(c);
                                    changed = true;
                                }
                                ui.add_enabled_ui(!self.modeler.keys.is_default(c), |ui| {
                                    if ui.small_button("Varsayılan").clicked() {
                                        if let Some(o) = self.modeler.keys.reset(c) {
                                            self.modeler.key_editor.note = format!("Varsayılan tuş “{}” komutundan alındı.", o.label());
                                        }
                                        changed = true;
                                    }
                                });
                                ui.end_row();
                            }
                        });
                    });
                }
            });
        });
        if reset_all {
            self.modeler.keys.reset_all();
            self.modeler.key_editor.note = "Tüm kısayollar varsayılana döndürüldü.".into();
            changed = true;
        }
        if changed {
            self.save_keymap();
        }
        if !open {
            self.modeler.key_editor.open = false;
            self.modeler.key_editor.capture = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varsayilanlar_okunur_ve_cakismaz() {
        let km = KeyMap::default();
        let mut seen: BTreeMap<String, Cmd> = BTreeMap::new();
        for c in Cmd::ALL {
            let t = c.default_text();
            if t == "-" {
                assert!(km.get(*c).is_none());
                continue;
            }
            let b = Binding::parse(t).unwrap_or_else(|| panic!("{t} okunamadı ({:?})", c));
            assert!(!b.reserved(), "{t} ayrılmış tuş ({:?})", c);
            assert_eq!(Binding::parse(&b.text()), Some(b), "{t}");
            if let Some(o) = seen.insert(b.text(), *c) {
                panic!("{t}: {:?} ile {:?} çakışıyor", o, c);
            }
        }
        // Kimlikler benzersiz.
        let mut ids: Vec<&str> = Cmd::ALL.iter().map(|c| c.id()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), Cmd::ALL.len());
    }

    #[test]
    fn atama_cakisma_kaydet_yukle() {
        let mut km = KeyMap::default();
        let b = Binding::parse("Ctrl+Shift+K").unwrap();
        assert_eq!(km.assign(Cmd::ToolMove, b).unwrap(), None);
        // W boşaldı; Q tuşunu Taşı'ya verince Seç'ten alınır.
        let q = Binding::parse("Q").unwrap();
        assert_eq!(km.assign(Cmd::ToolMove, q).unwrap(), Some(Cmd::ToolSelect));
        assert!(km.get(Cmd::ToolSelect).is_none());
        assert!(km.assign(Cmd::ToolRotate, Binding::parse("Ctrl+Z").unwrap()).is_err());
        assert!(km.assign(Cmd::ToolRotate, Binding::parse("Num3").unwrap()).is_err());
        km.clear(Cmd::Duplicate);
        let again = KeyMap::parse(&km.serialize());
        assert_eq!(again, km);
        // Varsayılana dön: Q yine Seç'e geçer.
        assert_eq!(km.reset(Cmd::ToolSelect), Some(Cmd::ToolMove));
        assert_eq!(km.get(Cmd::ToolSelect), Binding::parse("Q"));
        km.reset_all();
        assert_eq!(km, KeyMap::default());
    }

    #[test]
    fn bilinmeyen_satirlar_yok_sayilir() {
        let km = KeyMap::parse("bilinmeyen=Q\nsil=Ctrl+Zz\nkopyala=-\nbozuk\n");
        assert!(km.get(Cmd::Duplicate).is_none());
        assert_eq!(km.get(Cmd::Delete), Binding::parse("Delete"));
    }
}
