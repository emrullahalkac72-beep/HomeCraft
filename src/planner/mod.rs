//! Otomatik ev planlama: girdi doğrulama, alan dağıtımı, yerleşim araması ve puanlama.
//!
//! Yöntem: koridorlu şablonlar (merkezi koridor / salon kanadı; yatay veya dikey) üzerinde
//! tohumlu rastgele arama. Her aday geometrik olarak geçerlidir (odalar çakışmaz, her
//! mekân koridora açılır) ve ölçülebilir kriterlerle puanlanır.

mod block;
mod build;
pub mod furnish;
mod site;

pub use block::{copy_to_upper, Apartment, Frame, MAX_APARTMENTS};
pub use site::{block_letter, BlockPlan, MAX_BLOCKS};

use crate::project::{Floor, RoomKind};
use serde::{Deserialize, Serialize};

pub const MIN_AREA: f64 = 30.0;
pub const MAX_AREA: f64 = 400.0;

/// Planın kenarları. Ön = giriş cephesi (çizimde alt kenar).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Side {
    #[default]
    Back,
    Front,
    Left,
    Right,
}

impl Side {
    pub const ALL: [Side; 4] = [Side::Back, Side::Front, Side::Left, Side::Right];
    pub fn label(self) -> &'static str {
        match self {
            Side::Back => "Arka (bahçe)",
            Side::Front => "Ön (giriş)",
            Side::Left => "Sol",
            Side::Right => "Sağ",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Compass {
    North,
    East,
    #[default]
    South,
    West,
}

impl Compass {
    pub const ALL: [Compass; 4] = [Compass::North, Compass::East, Compass::South, Compass::West];
    pub fn label(self) -> &'static str {
        match self {
            Compass::North => "Kuzey",
            Compass::East => "Doğu",
            Compass::South => "Güney",
            Compass::West => "Batı",
        }
    }
    fn index(self) -> usize {
        match self {
            Compass::North => 0,
            Compass::East => 1,
            Compass::South => 2,
            Compass::West => 3,
        }
    }
    /// Arka cephe bu yöne bakarken verilen kenarın baktığı yön.
    pub fn of_side(back: Compass, side: Side) -> Compass {
        let turn = match side {
            Side::Back => 0,
            Side::Right => 1,
            Side::Front => 2,
            Side::Left => 3,
        };
        Compass::ALL[(back.index() + turn) % 4]
    }
    pub fn daylight(self) -> f64 {
        match self {
            Compass::South => 1.0,
            Compass::West => 0.8,
            Compass::East => 0.75,
            Compass::North => 0.45,
        }
    }
}

/// Puanlama ağırlıkları (0–3).
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Weights {
    pub area_fit: f64,
    pub proportion: f64,
    pub circulation: f64,
    pub daylight: f64,
    pub privacy: f64,
    pub wet_group: f64,
    pub adjacency: f64,
}

impl Default for Weights {
    fn default() -> Self {
        Self { area_fit: 2.0, proportion: 2.0, circulation: 1.5, daylight: 1.5, privacy: 1.0, wet_group: 1.0, adjacency: 1.5 }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct PlanInput {
    /// Toplam kapalı alan (brüt, m²), tüm katlar.
    pub total_area: f64,
    pub floors: u32,
    pub bedrooms: u32,
    pub open_kitchen: bool,
    pub bathrooms: u32,
    pub wcs: u32,
    pub study: bool,
    pub laundry: bool,
    pub storage: bool,
    pub balcony: bool,
    /// Balkon sayısı (balkon açıkken).
    pub balcony_count: u32,
    pub terrace: bool,
    pub garage: bool,
    pub large_living: bool,
    /// Salonun bakması istenen kenar.
    pub living_side: Side,
    /// Arka (bahçe) cephesinin baktığı yön.
    pub back_faces: Compass,
    /// Kullanıcının istediği yaklaşık oda alanları (m²).
    pub area_requests: Vec<(RoomKind, f64)>,
    pub weights: Weights,
    pub auto_furnish: bool,
    pub mode: PlanMode,
    /// Sonuç yalnız etkin kata mı uygulansın?
    pub only_active_floor: bool,
    /// Apartman: bir kattaki daireler.
    pub apartments: Vec<Apartment>,
    /// Apartman: kat sayısı (zemin dahil).
    pub block_floors: u32,
    /// A bloktan sonraki bloklar (boşsa tek apartman).
    pub extra_blocks: Vec<BlockPlan>,
    /// Bloklar arası mesafe (m).
    pub block_gap: f64,
    pub blocks_per_row: u32,
    #[serde(skip)]
    pub first_keep: Option<(Frame, crate::geometry::Pt)>,
    #[serde(skip)]
    pub first_skip: bool,
    /// Müstakil evde tek kat üretirken merdiven ekle.
    pub add_stair: bool,
    /// Apartmanda mevcut katlarla aynı dış ölçü (merdiven üst üste gelsin).
    #[serde(skip)]
    pub frame: Option<Frame>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PlanMode {
    #[default]
    House,
    Block,
}

impl Default for PlanInput {
    fn default() -> Self {
        Self {
            total_area: 120.0,
            floors: 1,
            bedrooms: 3,
            open_kitchen: false,
            bathrooms: 1,
            wcs: 1,
            study: false,
            laundry: true,
            storage: false,
            balcony: false,
            balcony_count: 1,
            terrace: true,
            garage: false,
            large_living: false,
            living_side: Side::Back,
            back_faces: Compass::South,
            area_requests: Vec::new(),
            weights: Weights::default(),
            auto_furnish: true,
            mode: PlanMode::House,
            only_active_floor: false,
            apartments: vec![Apartment::default(); 4],
            block_floors: 4,
            extra_blocks: Vec::new(),
            block_gap: 8.0,
            blocks_per_row: 4,
            first_keep: None,
            first_skip: false,
            add_stair: false,
            frame: None,
        }
    }
}

/// Yerleştirilecek mekân.
#[derive(Clone, Debug)]
pub struct Spec {
    pub kind: RoomKind,
    pub name: String,
    pub target: f64,
    pub min_area: f64,
    pub min_width: f64,
}

fn base(kind: RoomKind) -> (f64, f64, f64, f64) {
    // (ağırlık, asgari m², azami m², asgari genişlik m)
    use RoomKind::*;
    match kind {
        Living => (26.0, 14.0, 70.0, 3.2),
        Kitchen => (11.0, 6.0, 24.0, 2.2),
        MasterBedroom => (15.0, 10.0, 28.0, 2.9),
        Bedroom => (12.0, 8.0, 20.0, 2.5),
        Bathroom => (5.5, 3.5, 9.0, 1.7),
        Wc => (2.5, 1.5, 3.5, 1.1),
        Study => (8.5, 6.0, 16.0, 2.3),
        Laundry => (4.0, 2.5, 7.0, 1.4),
        Storage => (3.5, 2.0, 7.0, 1.2),
        Hall => (6.0, 3.0, 12.0, 1.6),
        Stairwell => (10.0, 8.0, 14.0, 2.4),
        _ => (10.0, 6.0, 25.0, 2.4),
    }
}

fn spec(kind: RoomKind, name: String, input: &PlanInput) -> Spec {
    let (mut weight, min_area, mut max_area, min_width) = base(kind);
    if kind == RoomKind::Living {
        if input.open_kitchen {
            weight += 8.0;
        }
        if input.large_living {
            weight *= 1.35;
            max_area = 95.0;
        }
    }
    // target geçici olarak ağırlık/azami taşır; distribute() m²'ye çevirir.
    Spec { kind, name, target: weight, min_area, min_width: min_width * 1000.0 }.with_max(max_area, input)
}

impl Spec {
    fn with_max(self, _max: f64, _input: &PlanInput) -> Self {
        self
    }
    pub fn max_area(&self, input: &PlanInput) -> f64 {
        let max = base(self.kind).2;
        if self.kind == RoomKind::Living && (input.large_living || input.open_kitchen) {
            max * 1.35
        } else {
            max
        }
    }
}

fn named(list: &mut Vec<Spec>, kind: RoomKind, count: u32, input: &PlanInput) {
    for i in 0..count {
        let name = if count > 1 { format!("{} {}", kind.label(), i + 1) } else { kind.label().to_string() };
        list.push(spec(kind, name, input));
    }
}

/// İstenen mekânların kat kat listesi (hedef alanlar henüz hesaplanmamış).
pub fn room_program(input: &PlanInput) -> Vec<Vec<Spec>> {
    use RoomKind::*;
    let floors = input.floors.clamp(1, 3) as usize;
    let mut out: Vec<Vec<Spec>> = vec![Vec::new(); floors];
    let living_name = if input.open_kitchen { "Salon / Mutfak" } else { "Salon" };
    out[0].push(spec(Living, living_name.into(), input));
    if !input.open_kitchen {
        out[0].push(spec(Kitchen, "Mutfak".into(), input));
    }
    out[0].push(spec(Hall, "Antre".into(), input));
    if floors > 1 || input.add_stair {
        for f in out.iter_mut() {
            f.push(spec(Stairwell, "Merdiven".into(), input));
        }
    }
    let upper = floors - 1;
    let target_floor = |i: usize| if upper == 0 { 0 } else { 1 + i % upper };
    let beds = input.bedrooms.clamp(1, 8);
    for i in 0..beds {
        let (kind, name) = if i == 0 && beds > 1 {
            (MasterBedroom, MasterBedroom.label().to_string())
        } else if beds == 1 {
            (MasterBedroom, "Yatak Odası".to_string())
        } else {
            (Bedroom, format!("Yatak Odası {}", i + 1))
        };
        out[target_floor(i as usize)].push(spec(kind, name, input));
    }
    let mut baths = Vec::new();
    named(&mut baths, Bathroom, input.bathrooms.min(4), input);
    for (i, b) in baths.into_iter().enumerate() {
        out[target_floor(i)].push(b);
    }
    named(&mut out[0], Wc, input.wcs.min(3), input);
    if input.study {
        out[floors - 1].push(spec(Study, Study.label().into(), input));
    }
    if input.laundry {
        out[0].push(spec(Laundry, Laundry.label().into(), input));
    }
    if input.storage {
        out[0].push(spec(Storage, Storage.label().into(), input));
    }
    out
}

/// Kat alanını mekânlara dağıtır (m²).
pub fn distribute(specs: &mut [Spec], floor_area: f64, input: &PlanInput) {
    let usable = floor_area * 0.82;
    let mut fixed = vec![false; specs.len()];
    let weights: Vec<f64> = specs.iter().map(|s| s.target).collect();
    for (i, s) in specs.iter_mut().enumerate() {
        if let Some((_, a)) = input.area_requests.iter().find(|(k, _)| *k == s.kind) {
            s.target = a.max(1.0);
            fixed[i] = true;
        }
    }
    for _ in 0..6 {
        let used: f64 = specs.iter().zip(&fixed).filter(|(_, f)| **f).map(|(s, _)| s.target).sum();
        let total: f64 = weights.iter().zip(&fixed).filter(|(_, f)| !**f).map(|(w, _)| *w).sum();
        if total <= 0.0 {
            break;
        }
        let k = ((usable - used) / total).max(0.0);
        let mut changed = false;
        for i in 0..specs.len() {
            if fixed[i] {
                continue;
            }
            let t = weights[i] * k;
            let max = specs[i].max_area(input);
            let min = specs[i].min_area;
            specs[i].target = t.clamp(min, max);
            if t < min || t > max {
                fixed[i] = true;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Score {
    pub area_fit: f64,
    pub proportion: f64,
    pub circulation: f64,
    pub daylight: f64,
    pub privacy: f64,
    pub wet_group: f64,
    pub adjacency: f64,
    pub total: f64,
}

impl Score {
    pub fn rows(&self) -> [(&'static str, f64); 7] {
        [
            ("Alan uyumu", self.area_fit),
            ("Oda oranları", self.proportion),
            ("Dolaşım verimi", self.circulation),
            ("Gün ışığı / cephe", self.daylight),
            ("Mahremiyet", self.privacy),
            ("Tesisat birlikteliği", self.wet_group),
            ("Komşuluk ilişkileri", self.adjacency),
        ]
    }
    pub(crate) fn finish(&mut self, w: &Weights) {
        let pairs = [
            (self.area_fit, w.area_fit),
            (self.proportion, w.proportion),
            (self.circulation, w.circulation),
            (self.daylight, w.daylight),
            (self.privacy, w.privacy),
            (self.wet_group, w.wet_group),
            (self.adjacency, w.adjacency),
        ];
        let sum: f64 = pairs.iter().map(|p| p.1).sum();
        self.total = if sum > 0.0 { pairs.iter().map(|p| p.0 * p.1).sum::<f64>() / sum } else { 0.0 };
    }
}

#[derive(Clone, Debug)]
pub struct Alternative {
    pub title: String,
    pub floors: Vec<Floor>,
    pub score: Score,
    /// (kat, oda adı, hedef m², gerçekleşen net m²)
    pub areas: Vec<(usize, String, f64, f64)>,
    pub warnings: Vec<String>,
    /// `Some(k)`: yalnız k. kata uygulanır.
    pub target: Option<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct PlanResult {
    pub alternatives: Vec<Alternative>,
    pub warnings: Vec<String>,
}

/// Girdileri denetler; `Err` ise plan üretilemez, `Ok` içindekiler uyarıdır.
pub fn validate(input: &PlanInput) -> Result<Vec<String>, Vec<String>> {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    if !input.total_area.is_finite() || input.total_area < MIN_AREA || input.total_area > MAX_AREA {
        errors.push(format!("Toplam alan {MIN_AREA:.0}–{MAX_AREA:.0} m² aralığında olmalıdır."));
        return Err(errors);
    }
    if input.floors == 0 || input.floors > 3 {
        errors.push("Kat sayısı 1–3 arasında olmalıdır.".into());
    }
    if input.bedrooms == 0 || input.bedrooms > 8 {
        errors.push("Yatak odası sayısı 1–8 arasında olmalıdır.".into());
    }
    if input.bathrooms + input.wcs == 0 {
        errors.push("En az bir banyo veya WC gereklidir.".into());
    }
    if input.bathrooms == 0 {
        warnings.push("Banyo seçilmedi; konutlarda en az bir banyo beklenir.".into());
    }
    let program = room_program(input);
    let per_floor = input.total_area / program.len() as f64;
    for (i, f) in program.iter().enumerate() {
        let need: f64 = f.iter().map(|s| s.min_area).sum::<f64>() / 0.82;
        if need > per_floor {
            errors.push(format!(
                "{} için istenen mekânlar en az {:.0} m² gerektiriyor; kata düşen alan {:.0} m². Toplam alanı artırın veya oda sayısını azaltın.",
                crate::project::floor_name(i),
                need,
                per_floor
            ));
        }
    }
    let requested: f64 = input.area_requests.iter().map(|r| r.1).sum();
    if requested > input.total_area * 0.82 {
        errors.push(format!("İstenen oda alanlarının toplamı ({requested:.0} m²) kullanılabilir alanı aşıyor."));
    }
    if errors.is_empty() {
        Ok(warnings)
    } else {
        Err(errors)
    }
}

/// En iyi alternatifleri (en fazla `count`) puan sırasıyla üretir.
/// `next_id` yeni nesnelere benzersiz kimlik verir.
pub fn generate(input: &PlanInput, count: usize, next_id: &mut dyn FnMut() -> u64) -> Result<PlanResult, Vec<String>> {
    if input.mode == PlanMode::Block {
        return if input.extra_blocks.is_empty() { block::generate(input, count, next_id) } else { site::generate(input, count, next_id) };
    }
    let mut warnings = validate(input)?;
    let mut program = room_program(input);
    let per_floor = input.total_area / program.len() as f64;
    for f in program.iter_mut() {
        distribute(f, per_floor, input);
    }
    for relax in [1.0, 0.88, 0.75] {
        let alternatives = build::search(input, &program, per_floor, relax, count, next_id);
        if !alternatives.is_empty() {
            if relax < 1.0 {
                warnings.push(format!(
                    "Kısıtların tamamı karşılanamadı: asgari oda genişlikleri %{:.0} oranında esnetildi.",
                    (1.0 - relax) * 100.0
                ));
            }
            if alternatives.len() < 3 {
                warnings.push(format!("Bu girdilerle yalnızca {} farklı alternatif bulunabildi.", alternatives.len()));
            }
            return Ok(PlanResult { alternatives, warnings });
        }
    }
    Err(vec!["Bu girdilerle geometrik olarak uygun bir yerleşim bulunamadı. Alanı artırın veya oda sayısını azaltın.".into()])
}

#[cfg(test)]
mod tests;
