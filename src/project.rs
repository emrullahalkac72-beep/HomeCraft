//! Proje verisi, birimler, sürümlü JSON dosya biçimi, güvenli kayıt ve geri al/yinele.

use crate::cost::CostSettings;
use crate::doors_windows::Opening;
use crate::furniture::Furniture;
use crate::geometry::*;
use crate::planner::PlanInput;
use crate::walls::{detect_faces, Face, Wall};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const FORMAT_VERSION: u32 = 3;
pub const PUBLISHER: &str = "Emrullah ALKAÇ";
pub const APP_NAME: &str = "HomeCraft";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const FILE_EXT: &str = "evplan";
pub const MAX_FLOORS: usize = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Unit {
    Mm,
    Cm,
    #[default]
    M,
}

impl Unit {
    pub const ALL: [Unit; 3] = [Unit::Mm, Unit::Cm, Unit::M];
    pub fn label(self) -> &'static str {
        match self {
            Unit::Mm => "mm",
            Unit::Cm => "cm",
            Unit::M => "m",
        }
    }
    pub fn factor(self) -> f64 {
        match self {
            Unit::Mm => 1.0,
            Unit::Cm => 10.0,
            Unit::M => 1000.0,
        }
    }
    pub fn from_mm(self, mm: f64) -> f64 {
        mm / self.factor()
    }
    pub fn to_mm(self, v: f64) -> f64 {
        v * self.factor()
    }
    pub fn format(self, mm: f64) -> String {
        match self {
            Unit::Mm => format!("{:.0} mm", mm),
            Unit::Cm => format!("{:.1} cm", mm / 10.0),
            Unit::M => format!("{:.2} m", mm / 1000.0),
        }
    }
}

pub fn fmt_m2(mm2: f64) -> String {
    format!("{:.1} m²", mm2 / 1e6)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FloorMaterial {
    #[default]
    Parquet,
    Ceramic,
    Marble,
    Carpet,
    Concrete,
    Deck,
}

impl FloorMaterial {
    pub const ALL: [FloorMaterial; 6] = [Self::Parquet, Self::Ceramic, Self::Marble, Self::Carpet, Self::Concrete, Self::Deck];
    pub fn label(self) -> &'static str {
        match self {
            Self::Parquet => "Parke",
            Self::Ceramic => "Seramik",
            Self::Marble => "Mermer",
            Self::Carpet => "Halı",
            Self::Concrete => "Beton",
            Self::Deck => "Ahşap deck",
        }
    }
    pub fn color(self) -> [u8; 3] {
        match self {
            Self::Parquet => [222, 190, 150],
            Self::Ceramic => [205, 220, 226],
            Self::Marble => [232, 228, 220],
            Self::Carpet => [190, 178, 200],
            Self::Concrete => [190, 190, 188],
            Self::Deck => [186, 146, 110],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum WallFinish {
    #[default]
    Paint,
    Tile,
    Wallpaper,
    Wood,
}

impl WallFinish {
    pub const ALL: [WallFinish; 4] = [Self::Paint, Self::Tile, Self::Wallpaper, Self::Wood];
    pub fn label(self) -> &'static str {
        match self {
            Self::Paint => "Boya",
            Self::Tile => "Seramik",
            Self::Wallpaper => "Duvar kâğıdı",
            Self::Wood => "Ahşap kaplama",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RoomKind {
    Living,
    Kitchen,
    Bedroom,
    MasterBedroom,
    Bathroom,
    Wc,
    Study,
    Laundry,
    Storage,
    Hall,
    Corridor,
    Stairwell,
    Balcony,
    Terrace,
    Garage,
    #[default]
    Other,
}

impl RoomKind {
    pub const ALL: [RoomKind; 16] = [
        Self::Living, Self::Kitchen, Self::MasterBedroom, Self::Bedroom, Self::Bathroom, Self::Wc, Self::Study, Self::Laundry,
        Self::Storage, Self::Hall, Self::Corridor, Self::Stairwell, Self::Balcony, Self::Terrace, Self::Garage, Self::Other,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Living => "Salon",
            Self::Kitchen => "Mutfak",
            Self::Bedroom => "Yatak Odası",
            Self::MasterBedroom => "Ebeveyn Yatak Odası",
            Self::Bathroom => "Banyo",
            Self::Wc => "WC",
            Self::Study => "Çalışma Odası",
            Self::Laundry => "Çamaşır / Teknik",
            Self::Storage => "Depo",
            Self::Hall => "Antre",
            Self::Corridor => "Koridor",
            Self::Stairwell => "Merdiven",
            Self::Balcony => "Balkon",
            Self::Terrace => "Teras",
            Self::Garage => "Garaj",
            Self::Other => "Oda",
        }
    }
    pub fn outdoor(self) -> bool {
        matches!(self, Self::Balcony | Self::Terrace)
    }
    pub fn wet(self) -> bool {
        matches!(self, Self::Bathroom | Self::Wc | Self::Laundry | Self::Kitchen)
    }
    pub fn floor(self) -> FloorMaterial {
        match self {
            Self::Kitchen | Self::Bathroom | Self::Wc | Self::Laundry | Self::Hall | Self::Storage => FloorMaterial::Ceramic,
            Self::Balcony => FloorMaterial::Ceramic,
            Self::Terrace => FloorMaterial::Deck,
            Self::Garage => FloorMaterial::Concrete,
            Self::Stairwell => FloorMaterial::Marble,
            _ => FloorMaterial::Parquet,
        }
    }
}

/// Oda etiketi. Geometri duvarlardan türetilir; `seed` odanın içindeki bir noktadır.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Room {
    pub id: u64,
    pub name: String,
    pub kind: RoomKind,
    pub seed: Pt,
    /// Daire numarası (0: ortak alan veya müstakil ev).
    #[serde(default)]
    pub unit: u32,
    /// Blok numarası (0: tek yapı, 1: A blok…).
    #[serde(default)]
    pub block: u32,
    #[serde(default)]
    pub floor_material: FloorMaterial,
    #[serde(default)]
    pub wall_finish: WallFinish,
    #[serde(default = "default_wall_color")]
    pub wall_color: [u8; 3],
    /// Kullanıcının seçtiği zemin/duvar görünümü (yoksa kaplama türünden türetilir).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub floor_look: Option<crate::finish::Finish>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_look: Option<crate::finish::Finish>,
}

fn default_wall_color() -> [u8; 3] {
    [240, 236, 228]
}

impl Room {
    pub fn new(id: u64, name: impl Into<String>, kind: RoomKind, seed: Pt) -> Self {
        Self {
            id,
            name: name.into(),
            kind,
            seed,
            unit: 0,
            block: 0,
            floor_material: kind.floor(),
            wall_finish: if matches!(kind, RoomKind::Bathroom | RoomKind::Wc) { WallFinish::Tile } else { WallFinish::Paint },
            wall_color: default_wall_color(),
            floor_look: None,
            wall_look: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum ShapeKind {
    Line,
    /// Dikdörtgen/kare/çokgen: kapalı çokgen.
    Polygon,
    /// points[0] merkez, points[1] çember üzerinde bir nokta.
    Circle,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Shape {
    pub id: u64,
    pub kind: ShapeKind,
    pub points: Vec<Pt>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Dimension {
    pub id: u64,
    pub a: Pt,
    pub b: Pt,
    /// Ölçü çizgisinin a-b'ye dik uzaklığı.
    pub offset: f64,
    /// Dolu ise açı ölçüsüdür: tepe noktası `c`, kollar c→a ve c→b, `offset` yay yarıçapı.
    #[serde(default)]
    pub c: Option<Pt>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Floor {
    pub name: String,
    pub walls: Vec<Wall>,
    pub openings: Vec<Opening>,
    pub rooms: Vec<Room>,
    pub furniture: Vec<Furniture>,
    pub shapes: Vec<Shape>,
    pub dims: Vec<Dimension>,
}

/// Bir etiketle eşleşmiş algılanan oda.
pub struct RoomView<'a> {
    pub room: Option<&'a Room>,
    pub face: Face,
}

impl RoomView<'_> {
    pub fn area(&self) -> f64 {
        area(&self.face.net)
    }
    pub fn name(&self) -> &str {
        self.room.map_or("Adsız oda", |r| r.name.as_str())
    }
    pub fn kind(&self) -> RoomKind {
        self.room.map_or(RoomKind::Other, |r| r.kind)
    }
}

impl Floor {
    pub fn wall(&self, id: u64) -> Option<&Wall> {
        self.walls.iter().find(|w| w.id == id)
    }
    /// Duvarlardan algılanan odaları etiketlerle eşleştirir.
    pub fn room_views(&self) -> Vec<RoomView<'_>> {
        let mut faces = detect_faces(&self.walls);
        faces.sort_by(|a, b| area(&a.axis).total_cmp(&area(&b.axis)));
        let mut used = vec![false; self.rooms.len()];
        faces
            .into_iter()
            .map(|face| {
                let found = self.rooms.iter().enumerate().find(|(i, r)| !used[*i] && point_in_polygon(r.seed, &face.axis));
                let room = found.map(|(i, r)| {
                    used[i] = true;
                    r
                });
                RoomView { room, face }
            })
            .collect()
    }
    pub fn bounds(&self) -> Bounds {
        let mut b = Bounds::empty();
        for w in &self.walls {
            w.polygon(w.thickness / 2.0).iter().for_each(|p| b.add(*p));
        }
        for f in &self.furniture {
            f.corners().iter().for_each(|p| b.add(*p));
        }
        for s in &self.shapes {
            if s.kind == ShapeKind::Circle && s.points.len() == 2 {
                let r = s.points[0].dist(s.points[1]);
                b.add(s.points[0] - pt(r, r));
                b.add(s.points[0] + pt(r, r));
            } else {
                s.points.iter().for_each(|p| b.add(*p));
            }
        }
        for d in &self.dims {
            if let Some(c) = d.c {
                b.add(c);
                b.add(c + (d.a - c).norm() * d.offset);
                b.add(c + (d.b - c).norm() * d.offset);
                continue;
            }
            let n = (d.b - d.a).norm().perp() * d.offset;
            b.add(d.a + n);
            b.add(d.b + n);
        }
        b
    }
    /// Algılanamayan (artık kapalı bir alana denk gelmeyen) etiket sayısı.
    pub fn orphan_rooms(&self) -> Vec<&Room> {
        let used: Vec<u64> = self.room_views().iter().filter_map(|v| v.room.map(|r| r.id)).collect();
        self.rooms.iter().filter(|r| !used.contains(&r.id)).collect()
    }
    /// Silinen duvarlara bağlı açıklıkları temizler.
    pub fn prune(&mut self) {
        let ids: std::collections::HashSet<u64> = self.walls.iter().map(|w| w.id).collect();
        self.openings.retain(|o| ids.contains(&o.wall));
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub unit: Unit,
    pub grid_visible: bool,
    pub grid_snap: bool,
    pub object_snap: bool,
    pub grid_step: f64,
    /// Izgara rengi (RGB); boş ise temaya uygun varsayılan.
    pub grid_color: Option<[u8; 3]>,
    /// Izgara görünürlüğü (0,1 – 1,0).
    pub grid_opacity: f32,
    pub wall_thickness: f64,
    pub wall_height: f64,
    /// Plan çıktılarında ölçek paydası (1:scale).
    pub scale: f64,
    /// Yuvarlat / pah aracı ölçüsü (yarıçap veya pah uzaklığı, mm).
    pub corner_size: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Self { unit: Unit::M, grid_visible: true, grid_snap: true, object_snap: true, grid_step: 100.0, grid_color: None, grid_opacity: 1.0, wall_thickness: 100.0, wall_height: 2800.0, scale: 100.0, corner_size: 500.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RoofKind {
    Flat,
    #[default]
    Gable,
    Hip,
    Shed,
    Mansard,
    Barrel,
    Dome,
    Sawtooth,
}

impl RoofKind {
    pub const ALL: [RoofKind; 8] = [Self::Flat, Self::Gable, Self::Hip, Self::Shed, Self::Mansard, Self::Barrel, Self::Dome, Self::Sawtooth];
    pub fn label(self) -> &'static str {
        match self {
            Self::Flat => "Düz (teras) çatı",
            Self::Gable => "Beşik çatı",
            Self::Hip => "Kırma çatı",
            Self::Shed => "Tek eğimli çatı",
            Self::Mansard => "Mansard çatı",
            Self::Barrel => "Tonoz (yuvarlak) çatı",
            Self::Dome => "Kubbe çatı",
            Self::Sawtooth => "Testere dişi çatı (AVM / fabrika)",
        }
    }
}

/// Taşıyıcı sistem türü: kullanıcı kolon, kiriş ya da ikisini seçer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum StructureMode {
    Columns,
    Beams,
    #[default]
    Both,
}

impl StructureMode {
    pub const ALL: [StructureMode; 3] = [StructureMode::Columns, StructureMode::Beams, StructureMode::Both];
    pub fn label(self) -> &'static str {
        match self {
            StructureMode::Columns => "Yalnız kolon",
            StructureMode::Beams => "Yalnız kiriş",
            StructureMode::Both => "Kolon + kiriş",
        }
    }
    pub fn columns(self) -> bool {
        self != StructureMode::Beams
    }
    pub fn beams(self) -> bool {
        self != StructureMode::Columns
    }
}

/// Taşıyıcı sistem (kolon/kiriş) ayarları; mm.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StructureSettings {
    pub mode: StructureMode,
    pub col_w: f64,
    pub col_d: f64,
    pub beam_w: f64,
    /// Kiriş derinliği (yüksekliği).
    pub beam_h: f64,
    /// Kolonlar arası en büyük açıklık.
    pub span: f64,
    /// Otomatik oluşturma yalnız etkin katta mı yapılsın.
    pub active_floor_only: bool,
}

impl Default for StructureSettings {
    fn default() -> Self {
        Self { mode: StructureMode::Both, col_w: 300.0, col_d: 300.0, beam_w: 250.0, beam_h: 400.0, span: 4500.0, active_floor_only: false }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    pub format_version: u32,
    pub name: String,
    pub client: String,
    pub notes: String,
    pub publisher: String,
    pub creator: String,
    pub settings: Settings,
    pub input: PlanInput,
    pub floors: Vec<Floor>,
    /// Dış cephe görünümü.
    pub facade: Option<crate::finish::Finish>,
    /// Kullanıcının yüklediği doku resimleri.
    pub textures: Vec<crate::finish::CustomTexture>,
    /// 3B modelleme cisimleri.
    pub solids: Vec<crate::solid::Solid>,
    pub roof: RoofKind,
    pub roof_pitch: f64,
    pub cost: CostSettings,
    pub structure: StructureSettings,
    next_id: u64,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            format_version: FORMAT_VERSION,
            name: "Yeni Proje".into(),
            client: String::new(),
            notes: String::new(),
            publisher: PUBLISHER.into(),
            creator: PUBLISHER.into(),
            settings: Settings::default(),
            input: PlanInput::default(),
            floors: vec![Floor { name: floor_name(0), ..Default::default() }],
            facade: None,
            textures: Vec::new(),
            solids: Vec::new(),
            roof: RoofKind::Gable,
            roof_pitch: 30.0,
            cost: CostSettings::default(),
            structure: StructureSettings::default(),
            next_id: 1,
        }
    }
}

pub fn floor_name(i: usize) -> String {
    if i == 0 {
        "Zemin Kat".into()
    } else {
        format!("{i}. Kat")
    }
}

impl Project {
    pub fn new_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }

    /// Eski sürümleri yükseltir, daha yeni sürümleri reddeder.
    pub fn from_json(text: &str) -> Result<Project, String> {
        let mut v: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("Geçersiz proje dosyası: {e}"))?;
        let version = v.get("format_version").and_then(|x| x.as_u64()).ok_or("Bu dosya bir ev planı projesi değil.")?;
        if version > FORMAT_VERSION as u64 {
            return Err(format!("Proje daha yeni bir sürümle kaydedilmiş (biçim {version}). Lütfen uygulamayı güncelleyin."));
        }
        if version < 2 {
            // Biçim 1: tek kat alanları kök düzeyindeydi.
            if v.get("floors").is_none() {
                let mut floor = serde_json::json!({ "name": floor_name(0) });
                for key in ["walls", "openings", "rooms", "furniture", "shapes", "dims"] {
                    if let Some(x) = v.get(key) {
                        floor[key] = x.clone();
                    }
                }
                v["floors"] = serde_json::json!([floor]);
            }
            v["format_version"] = FORMAT_VERSION.into();
        }
        let mut p: Project = serde_json::from_value(v).map_err(|e| format!("Proje okunamadı: {e}"))?;
        if p.floors.is_empty() {
            p.floors.push(Floor { name: floor_name(0), ..Default::default() });
        }
        p.publisher = PUBLISHER.into();
        let max_id = p
            .floors
            .iter()
            .flat_map(|f| {
                f.walls
                    .iter()
                    .map(|x| x.id)
                    .chain(f.openings.iter().map(|x| x.id))
                    .chain(f.rooms.iter().map(|x| x.id))
                    .chain(f.furniture.iter().map(|x| x.id))
                    .chain(f.shapes.iter().map(|x| x.id))
                    .chain(f.dims.iter().map(|x| x.id))
            })
            .chain(p.solids.iter().map(crate::solid::Solid::max_id))
            .chain(p.textures.iter().map(|t| t.id))
            .max()
            .unwrap_or(0);
        p.next_id = p.next_id.max(max_id);
        Ok(p)
    }

    /// Geçici dosyaya yazıp yeniden adlandırır; önceki sürüm `.bak` olarak saklanır.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let text = self.to_json()?;
        #[cfg(target_arch = "wasm32")]
        {
            return crate::platform::write(path, text.as_bytes()).map_err(|e| format!("Kaydedilemedi: {e}"));
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.save_native(path, &text)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn save_native(&self, path: &Path, text: &str) -> Result<(), String> {
        let tmp = with_suffix(path, ".tmp");
        std::fs::write(&tmp, text).map_err(|e| format!("Kaydedilemedi: {e}"))?;
        if path.exists() {
            std::fs::copy(path, with_suffix(path, ".bak")).map_err(|e| format!("Yedek alınamadı: {e}"))?;
        }
        std::fs::rename(&tmp, path).map_err(|e| format!("Kaydedilemedi: {e}"))
    }

    pub fn load(path: &Path) -> Result<Project, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("Dosya okunamadı: {e}"))?;
        Self::from_json(&text)
    }
}

pub fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

/// Anlık görüntü tabanlı geri al / yinele.
#[derive(Default)]
pub struct History {
    undo: Vec<String>,
    redo: Vec<String>,
}

impl History {
    const LIMIT: usize = 200;
    /// Değişiklikten ÖNCE çağrılır.
    pub fn push(&mut self, p: &Project) {
        if let Ok(s) = serde_json::to_string(p) {
            if self.undo.last() != Some(&s) {
                self.undo.push(s);
                if self.undo.len() > Self::LIMIT {
                    self.undo.remove(0);
                }
                self.redo.clear();
            }
        }
    }
    pub fn undo(&mut self, p: &mut Project) -> bool {
        Self::step(&mut self.undo, &mut self.redo, p)
    }
    pub fn redo(&mut self, p: &mut Project) -> bool {
        Self::step(&mut self.redo, &mut self.undo, p)
    }
    fn step(from: &mut Vec<String>, to: &mut Vec<String>, p: &mut Project) -> bool {
        let Some(s) = from.pop() else { return false };
        let Ok(mut old) = serde_json::from_str::<Project>(&s) else { return false };
        if let Ok(cur) = serde_json::to_string(p) {
            to.push(cur);
        }
        // Kimlik sayacı geri sarılmaz; böylece kimlikler yinelenmez.
        old.next_id = old.next_id.max(p.next_id);
        *p = old;
        true
    }
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}
