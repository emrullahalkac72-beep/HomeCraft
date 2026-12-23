//! Apartman katı: ortak kat holü, merdiven–asansör çekirdeği ve hol çevresinde 1–8 daire.
//!
//! Daireler holün iki yanında iki sıra oluşturur; ön sıranın ortasında merdiven çekirdeği
//! bulunur. Her dairenin yaşam mekânları dış cepheye (köşe dairelerde yan cepheye de)
//! bakacak biçimde, tohumlu aramayla yerleştirilir. Dış ölçü katlar arasında korunur.

use super::build::*;
use super::*;
use crate::doors_windows::OpeningKind;
use crate::project::{floor_name, Floor, Room, MAX_FLOORS};
use crate::walls::WallKind;

pub const MAX_APARTMENTS: usize = 8;
/// Ortak kat holü ve merdiven çekirdeği ölçüleri (mm).
const HALL: f64 = 1800.0;
const STAIR: f64 = 2600.0;
const LIFT: f64 = 2200.0;
const CORE: f64 = STAIR + LIFT;
const ENTRY_NAME: &str = "Bina Girişi";

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Apartment {
    /// Brüt daire alanı (m²).
    pub area: f64,
    pub bedrooms: u32,
    pub bathrooms: u32,
    pub wcs: u32,
    pub open_kitchen: bool,
    pub balcony: bool,
    pub balcony_count: u32,
}

impl Default for Apartment {
    fn default() -> Self {
        Self { area: 100.0, bedrooms: 2, bathrooms: 1, wcs: 0, open_kitchen: false, balcony: true, balcony_count: 1 }
    }
}

impl Apartment {
    /// "2+1" gösterimi.
    pub fn kind(&self) -> String {
        format!("{}+1", self.bedrooms)
    }
    pub fn min_area(&self) -> f64 {
        40.0 + 14.0 * (self.bedrooms.saturating_sub(1)) as f64 + 4.0 * self.bathrooms.saturating_sub(1) as f64 + 2.5 * self.wcs as f64
    }
}

/// Apartman katının dış ölçüsü (mm): uzunluk, arka ve ön sıra derinlikleri.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub len: f64,
    pub back: f64,
    pub front: f64,
}

impl Frame {
    /// Daha önce üretilmiş bir apartman katından ölçüyü çıkarır.
    pub fn of(floor: &Floor) -> Option<Frame> {
        Self::of_block(floor, 0)
    }

    /// Kat holünün sol üst köşesi.
    pub fn hall_corner(floor: &Floor) -> Option<crate::geometry::Pt> {
        let block = floor.rooms.iter().find(|r| r.name.ends_with("Kat Holü"))?.block;
        Self::corner_of(floor, block)
    }

    pub fn corner_of(floor: &Floor, block: u32) -> Option<crate::geometry::Pt> {
        let views = floor.room_views();
        let hall = views.iter().find(|v| v.room.is_some_and(|r| r.block == block && r.name.ends_with("Kat Holü")))?;
        let b = crate::geometry::Bounds::of(&hall.face.axis);
        Some(b.min)
    }

    /// Çok bloklu planda tek bir bloğun ölçüsü (0: tek apartman).
    pub fn of_block(floor: &Floor, block: u32) -> Option<Frame> {
        let mut views = floor.room_views();
        views.retain(|v| v.room.is_none_or(|r| r.block == block));
        let hall = views.iter().find(|v| v.room.is_some() && v.name().ends_with("Kat Holü"))?;
        let y0 = hall.face.axis.iter().map(|p| p.y).fold(f64::MAX, f64::min);
        let y1 = hall.face.axis.iter().map(|p| p.y).fold(f64::MIN, f64::max);
        let xs = || hall.face.axis.iter().map(|p| p.x);
        let len = xs().fold(f64::MIN, f64::max) - xs().fold(f64::MAX, f64::min);
        let top = views
            .iter()
            .filter(|v| v.room.is_some() && v.kind() != RoomKind::Balcony)
            .flat_map(|v| v.face.axis.iter().map(|p| p.y))
            .fold(f64::MAX, f64::min);
        let front = views
            .iter()
            .filter(|v| v.kind() == RoomKind::Stairwell)
            .flat_map(|v| v.face.axis.iter().map(|p| p.y))
            .fold(f64::MIN, f64::max)
            - y1;
        let back = y0 - top;
        (len > CORE && back > 1000.0 && front > 1000.0).then_some(Frame { len, back, front })
    }
}

fn program(a: &Apartment, input: &PlanInput) -> Option<(Vec<Spec>, PlanInput)> {
    let sub = PlanInput {
        total_area: a.area.max(a.min_area()),
        floors: 1,
        bedrooms: a.bedrooms.clamp(1, 5),
        bathrooms: a.bathrooms.clamp(1, 3),
        wcs: a.wcs.min(2),
        open_kitchen: a.open_kitchen,
        study: false,
        laundry: false,
        storage: false,
        area_requests: Vec::new(),
        weights: input.weights,
        back_faces: input.back_faces,
        ..Default::default()
    };
    let mut specs = room_program(&sub).into_iter().next()?;
    distribute(&mut specs, sub.total_area, &sub);
    Some((specs, sub))
}

fn habitable(k: RoomKind) -> bool {
    matches!(k, RoomKind::Living | RoomKind::Kitchen | RoomKind::Bedroom | RoomKind::MasterBedroom | RoomKind::Study)
}

/// Yerel çerçevede (cephe y=0, hol y=derinlik, yan cephe x=0) en iyi daire yerleşimi.
#[allow(clippy::too_many_arguments)]
fn fit_apartment(specs: &[Spec], sub: &PlanInput, width: f64, depth: f64, corner: bool, relax: f64, rng: &mut Rng) -> Option<(f64, Vec<Cell>)> {
    let corridor = 1100.0;
    let mut best: Option<(f64, Vec<Cell>)> = None;
    for i in 0..1200usize {
        let mut specs = specs.to_vec();
        let wing = (corner && i % 2 == 1 && width * 0.55 >= 3200.0 * relax).then(|| specs.iter().position(|s| s.kind == RoomKind::Living)).flatten();
        let (mut a, mut b) = (Vec::new(), Vec::new());
        for (j, s) in specs.iter().enumerate() {
            if Some(j) == wing {
                continue;
            }
            // Yaşam mekânları çoğunlukla cepheye, servis mekânları hol tarafına.
            let to_a = if rng.below(5) == 0 { rng.coin() } else { habitable(s.kind) };
            if to_a {
                a.push(j)
            } else {
                b.push(j)
            }
        }
        if a.is_empty() || b.is_empty() {
            continue;
        }
        rng.shuffle(&mut a);
        rng.shuffle(&mut b);
        // Yan cepheden ışık alacak oda hol tarafında en uca.
        if let Some(k) = b.iter().position(|j| habitable(specs[*j].kind)) {
            let x = b.remove(k);
            b.insert(0, x);
        }
        let wing_len = wing.map_or(0.0, |w| snap50((specs[w].target * 1e6 / depth).clamp(3200.0 * relax, width * 0.55)));
        if wing.is_some() {
            specs[wing.unwrap_or(0)].min_width = 3200.0;
        }
        let sum = |ids: &[usize]| ids.iter().map(|j| specs[*j].target).sum::<f64>();
        let usable = depth - corridor;
        let low = (2300.0 * relax).min(usable / 2.0);
        let share = sum(&a) / (sum(&a) + sum(&b)).max(1.0);
        let jitter = 0.9 + rng.below(5) as f64 * 0.06;
        let depth_a = snap50((usable * share * jitter).clamp(low, usable - (1900.0 * relax).min(usable / 2.0)));
        let params = Params {
            template: if wing.is_some() { Template::Wing } else { Template::Central },
            transpose: false,
            mirror_x: false,
            mirror_y: false,
            short_corridor: rng.coin(),
            aspect: 1.0,
        };
        let Some(cells) = layout(&specs, &a, &b, wing, &params, width, depth, depth_a, corridor, wing_len, relax, sub) else { continue };
        // Kurallar: her yaşam mekânı pencere alabilmeli, antre hole değmeli.
        let lit = cells.iter().filter(|c| habitable(c.spec.kind)).all(|c| {
            c.rects.iter().any(|r| (r.y0 < 1.0 && r.w() >= 1500.0) || (corner && r.x0 < 1.0 && r.h() >= 1500.0))
        });
        let entry = cells.iter().any(|c| c.spec.kind == RoomKind::Hall && c.rects.iter().any(|r| r.y1 > depth - 1.0 && r.w() >= 1150.0));
        if !lit || !entry {
            continue;
        }
        let mut score = 100.0;
        let mut n = 0.0;
        let mut penalty = 0.0;
        for c in cells.iter().filter(|c| c.spec.target > 0.0) {
            let r = c.main();
            let ratio = r.w().max(r.h()) / r.w().min(r.h()).max(1.0);
            let allowed = if habitable(c.spec.kind) { 1.6 } else { 2.4 };
            penalty += ((c.area_m2() - c.spec.target) / c.spec.target).abs().min(1.0) * 40.0 + (ratio - allowed).max(0.0).min(2.0) * 30.0;
            n += 1.0;
        }
        score -= penalty / f64::max(n, 1.0);
        let find = |k: RoomKind| cells.iter().find(|c| c.spec.kind == k);
        if let (Some(l), Some(k)) = (find(RoomKind::Living), find(RoomKind::Kitchen)) {
            if l.touch(k) >= 900.0 {
                score += 6.0;
            }
        }
        if best.as_ref().is_none_or(|b| score > b.0) {
            best = Some((score, cells));
        }
    }
    best
}

struct Candidate {
    score: f64,
    frame: Frame,
    cells: Vec<Cell>,
}

fn common(kind: RoomKind, name: &str, input: &PlanInput, r: R) -> Cell {
    let mut s = spec(kind, name.into(), input);
    s.target = 0.0;
    s.min_area = 0.0;
    Cell { spec: s, rects: vec![r], unit: 0 }
}

/// Verilen dış ölçüde bütün katı kurar.
fn assemble(input: &PlanInput, frame: Frame, relax: f64) -> Option<Candidate> {
    let apartments = &input.apartments;
    let n = apartments.len();
    let back = n.div_ceil(2);
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ (frame.len as u64));
    let mut cells = Vec::new();
    let mut score = 0.0;
    for (row, ids) in [(0, (0..back).collect::<Vec<_>>()), (1, (back..n).collect::<Vec<_>>())] {
        let depth = if row == 0 { frame.back } else { frame.front };
        let room = if row == 0 { frame.len } else { frame.len - CORE };
        let total: f64 = ids.iter().map(|i| apartments[*i].area.max(apartments[*i].min_area())).sum();
        // Ön sırada çekirdek ortada kalır.
        let core_after = ids.len() / 2;
        let mut x = 0.0;
        let core = |x: f64, cells: &mut Vec<Cell>| {
            let y0 = frame.back + HALL;
            let y1 = y0 + frame.front;
            cells.push(common(RoomKind::Stairwell, "Merdiven", input, R { x0: x, y0, x1: x + STAIR, y1 }));
            cells.push(common(RoomKind::Other, "Asansör", input, R { x0: x + STAIR, y0, x1: x + CORE, y1: y0 + 2200.0 }));
            cells.push(common(RoomKind::Other, ENTRY_NAME, input, R { x0: x + STAIR, y0: y0 + 2200.0, x1: x + CORE, y1 }));
        };
        if ids.is_empty() {
            // Tek daire: çekirdeğin yanında kalan ön alan ortak depo olur.
            core(0.0, &mut cells);
            if frame.len - CORE > 900.0 {
                let y0 = frame.back + HALL;
                cells.push(common(RoomKind::Storage, "Ortak Depo", input, R { x0: CORE, y0, x1: frame.len, y1: y0 + frame.front }));
            }
            continue;
        }
        for (pos, &i) in ids.iter().enumerate() {
            if row == 1 && pos == core_after {
                core(x, &mut cells);
                x += CORE;
            }
            let a = &apartments[i];
            let share = a.area.max(a.min_area()) / total;
            let last = pos + 1 == ids.len();
            let width = if last && !(row == 1 && core_after == ids.len()) { frame.len - x } else { snap50(room * share) };
            let corner_left = x < 1.0;
            let corner_right = x + width > frame.len - 1.0;
            let (specs, sub) = program(a, input)?;
            let (s, mut local) = fit_apartment(&specs, &sub, width, depth, corner_left || corner_right, relax, &mut rng)?;
            // Yerel yan cephe x=0; sağ köşedeyse aynala.
            let mirror = corner_right && !corner_left;
            for c in &mut local {
                c.unit = i as u32 + 1;
                c.spec.name = format!("D{} · {}", i + 1, c.spec.name);
                for r in &mut c.rects {
                    if mirror {
                        (r.x0, r.x1) = (width - r.x1, width - r.x0);
                    }
                    (r.x0, r.x1) = (r.x0 + x, r.x1 + x);
                    if row == 1 {
                        let base = frame.back + HALL + frame.front;
                        (r.y0, r.y1) = (base - r.y1, base - r.y0);
                    }
                }
            }
            score += s;
            cells.append(&mut local);
            x += width;
        }
        if row == 1 && core_after == ids.len() {
            core(x, &mut cells);
        }
    }
    cells.push(common(RoomKind::Corridor, "Kat Holü", input, R { x0: 0.0, y0: frame.back, x1: frame.len, y1: frame.back + HALL }));
    Some(Candidate { score: score / n as f64, frame, cells })
}

fn frames(input: &PlanInput) -> Vec<Frame> {
    if let Some(f) = input.frame {
        return vec![f];
    }
    let n = input.apartments.len();
    let back = n.div_ceil(2);
    let area = |a: &Apartment| a.area.max(a.min_area()) * 1e6;
    let a_back: f64 = input.apartments[..back].iter().map(area).sum();
    let a_front: f64 = input.apartments[back..].iter().map(area).sum();
    [8200.0, 9000.0, 9800.0, 7400.0, 10600.0, 11600.0]
        .into_iter()
        .map(|depth| {
            let len = snap50((a_back / depth).max(a_front / depth + CORE));
            let len = len.max(CORE + 3000.0);
            let front = if a_front > 0.0 { snap50((a_front / (len - CORE)).clamp(6500.0, 13000.0)) } else { 5000.0 };
            Frame { len, back: snap50((a_back / len).clamp(6500.0, 13000.0)), front }
        })
        .collect()
}

pub fn validate_block(input: &PlanInput) -> Result<Vec<String>, Vec<String>> {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let n = input.apartments.len();
    if n == 0 || n > MAX_APARTMENTS {
        errors.push(format!("Bir katta 1–{MAX_APARTMENTS} daire olabilir."));
    }
    if input.block_floors == 0 || input.block_floors as usize > MAX_FLOORS {
        errors.push(format!("Kat sayısı 1–{MAX_FLOORS} arasında olmalıdır."));
    }
    for (i, a) in input.apartments.iter().enumerate() {
        if !a.area.is_finite() || a.area > 250.0 {
            errors.push(format!("Daire {}: alan en fazla 250 m² olabilir.", i + 1));
        } else if a.area < a.min_area() {
            warnings.push(format!("Daire {}: {} için en az {:.0} m² gerekir; alan buna yükseltildi.", i + 1, a.kind(), a.min_area()));
        }
        if a.bedrooms == 0 || a.bedrooms > 5 {
            errors.push(format!("Daire {}: yatak odası 1–5 arasında olmalıdır.", i + 1));
        }
    }
    if errors.is_empty() {
        Ok(warnings)
    } else {
        Err(errors)
    }
}

fn realize_block(input: &PlanInput, c: &Candidate, next_id: &mut dyn FnMut() -> u64, warnings: &mut Vec<String>) -> Floor {
    let mut cells = c.cells.clone();
    let depth = c.frame.back + HALL + c.frame.front;
    // Balkonlar: dairenin dış cephesine.
    let back = input.apartments.len().div_ceil(2);
    for (i, a) in input.apartments.iter().enumerate() {
        if !a.balcony {
            continue;
        }
        let unit = i as u32 + 1;
        let side = if i < back { Side::Back } else { Side::Front };
        for n in 0..a.balcony_count.clamp(1, 4) {
        let outer = |r: &R| if i < back { r.y0 < 1.0 && r.w() >= 1800.0 } else { r.y1 > depth - 1.0 && r.w() >= 1800.0 };
        let spot = [RoomKind::Living, RoomKind::MasterBedroom, RoomKind::Kitchen, RoomKind::Bedroom]
            .iter()
            .filter_map(|k| cells.iter().find(|c| c.unit == unit && c.spec.kind == *k && c.rects.iter().any(outer)))
            .find_map(|host| {
                let only = Cell { spec: host.spec.clone(), rects: host.rects.iter().copied().filter(outer).collect(), unit };
                attach(&cells, &only, side, 1400.0, 3500.0, c.frame.len, depth)
            });
        match spot {
            Some(r) => {
                let name = if n == 0 { format!("D{unit} · Balkon") } else { format!("D{unit} · Balkon {}", n + 1) };
                let mut s = spec(RoomKind::Balcony, name, input);
                s.target = 0.0;
                cells.push(Cell { spec: s, rects: vec![r], unit });
            }
            None => warnings.push(format!("Daire {unit}: balkon için uygun cephe bulunamadı.")),
        }
        }
    }
    let walls = walls_from_cells(&cells, next_id);
    let mut placer = Placer { walls: &walls, openings: Vec::new() };
    let find = |name: &str| cells.iter().find(|c| c.spec.name == name);
    let hall = find("Kat Holü");
    // Ortak alanlar: bina girişi, merdiven, asansör.
    if let (Some(hall), Some(stair), Some(entry), Some(lift)) = (hall, find("Merdiven"), find(ENTRY_NAME), find("Asansör")) {
        let mut link = |a: &Cell, b: Option<&Cell>, kind, sizes: &[f64], into: &Cell, placer: &mut Placer| {
            let segs = shared_segments(&walls, a, b, &cells);
            if !placer.connect(&segs, kind, sizes, false, Some(into), next_id) {
                warnings.push(format!("{} için kapı yerleştirilemedi.", into.spec.name));
            }
        };
        link(stair, Some(hall), OpeningKind::Passage, &[1800.0, 1400.0, 1000.0], stair, &mut placer);
        link(lift, Some(hall), OpeningKind::SlidingDoor, &[1200.0, 900.0], lift, &mut placer);
        link(entry, Some(stair), OpeningKind::Passage, &[1400.0, 1000.0, 900.0], entry, &mut placer);
        link(entry, None, OpeningKind::EntranceDoor, &[1500.0, 1200.0, 1000.0], entry, &mut placer);
    }
    if let Some(depo) = find("Ortak Depo") {
        if let Some(h) = hall {
            let segs = shared_segments(&walls, depo, Some(h), &cells);
            placer.connect(&segs, OpeningKind::SingleDoor, &[900.0, 800.0], true, Some(depo), next_id);
        }
    }
    for unit in 1..=input.apartments.len() as u32 {
        let members: Vec<&Cell> = cells.iter().filter(|c| c.unit == unit).collect();
        connect_rooms(&mut placer, &walls, &cells, &members, next_id, warnings);
        // Daire kapısı: antre – kat holü.
        if let (Some(h), Some(antre)) = (hall, members.iter().find(|c| c.spec.kind == RoomKind::Hall)) {
            let segs = shared_segments(&walls, antre, Some(h), &cells);
            if !placer.connect(&segs, OpeningKind::SingleDoor, &[1000.0, 900.0], false, Some(antre), next_id) {
                warnings.push(format!("Daire {unit} için giriş kapısı yerleştirilemedi."));
            }
        }
    }
    add_windows(&mut placer, &walls, &cells, next_id);
    // Kat holünün iki ucuna pencere.
    if let Some(h) = hall {
        for seg in shared_segments(&walls, h, None, &cells) {
            if walls[seg.0].kind == WallKind::Exterior && !placer.openings.iter().any(|o| o.wall == walls[seg.0].id) {
                placer.connect(&[seg], OpeningKind::Window, &[1000.0, 700.0], false, None, next_id);
            }
        }
    }
    let openings = placer.openings;
    let mut floor = Floor { name: floor_name(0), walls, openings, ..Default::default() };
    for c in &cells {
        let mut room = Room::new(next_id(), c.spec.name.clone(), c.spec.kind, c.main().center());
        room.unit = c.unit;
        floor.rooms.push(room);
    }
    floor
}

/// Bir katı üst kata uyarlar: yeni kimlikler verir, dışa açılan giriş kapısını pencere yapar.
pub fn copy_to_upper(floor: &Floor, index: usize, next_id: &mut dyn FnMut() -> u64) -> Floor {
    let mut f = floor.clone();
    f.name = floor_name(index);
    let mut map = std::collections::HashMap::new();
    for w in &mut f.walls {
        let id = next_id();
        map.insert(w.id, id);
        w.id = id;
    }
    let exterior: std::collections::HashSet<u64> = f.walls.iter().filter(|w| w.kind == WallKind::Exterior).map(|w| w.id).collect();
    for o in &mut f.openings {
        o.id = next_id();
        o.wall = map.get(&o.wall).copied().unwrap_or(o.wall);
        if index > 0 && o.kind == OpeningKind::EntranceDoor && exterior.contains(&o.wall) {
            let width = o.width;
            *o = crate::doors_windows::Opening::new(o.id, o.wall, o.offset, OpeningKind::Window);
            o.width = width;
        }
    }
    for r in &mut f.rooms {
        r.id = next_id();
        if index > 0 && r.name.ends_with(ENTRY_NAME) {
            r.name = r.name.replace(ENTRY_NAME, "Teknik Oda");
            r.kind = RoomKind::Laundry;
        }
    }
    f.furniture.iter_mut().for_each(|x| x.id = next_id());
    f.shapes.iter_mut().for_each(|x| x.id = next_id());
    f.dims.iter_mut().for_each(|x| x.id = next_id());
    f
}

pub(super) fn generate(input: &PlanInput, count: usize, next_id: &mut dyn FnMut() -> u64) -> Result<PlanResult, Vec<String>> {
    let mut warnings = validate_block(input)?;
    let mut found = Vec::new();
    for relax in [1.0, 0.88, 0.75, 0.65] {
        found = frames(input).into_iter().filter_map(|f| assemble(input, f, relax)).collect::<Vec<_>>();
        if !found.is_empty() {
            if relax < 1.0 {
                warnings.push(format!("Asgari oda genişlikleri %{:.0} oranında esnetildi.", (1.0 - relax) * 100.0));
            }
            break;
        }
    }
    if found.is_empty() {
        let hint = if input.frame.is_some() { " Mevcut bina ölçüsüne sığmıyor olabilir: daire sayısını veya oda sayısını azaltın." } else { " Daire alanlarını artırın veya oda sayısını azaltın." };
        return Err(vec![format!("Bu daireler için uygun yerleşim bulunamadı.{hint}")]);
    }
    found.sort_by(|a, b| b.score.total_cmp(&a.score));
    found.truncate(count);
    let alternatives = found
        .iter()
        .enumerate()
        .map(|(k, c)| {
            let mut warnings = Vec::new();
            let mut ground = realize_block(input, c, next_id, &mut warnings);
            if input.auto_furnish {
                super::furnish::furnish_floor(&mut ground, next_id);
            }
            let areas = ground
                .room_views()
                .iter()
                .map(|v| {
                    let target = v.room.and_then(|r| c.cells.iter().find(|x| x.spec.name == r.name)).map_or(0.0, |x| x.spec.target);
                    (0, v.name().to_string(), target, v.area() / 1e6)
                })
                .collect();
            let floors = if input.only_active_floor {
                vec![ground]
            } else {
                let mut floors = vec![ground.clone()];
                for i in 1..input.block_floors as usize {
                    floors.push(copy_to_upper(&ground, i, next_id));
                }
                floors
            };
            let depth = c.frame.back + HALL + c.frame.front;
            let q = c.score.clamp(0.0, 100.0);
            let mut score = Score { area_fit: q, proportion: q, circulation: q, daylight: 100.0, privacy: q, wet_group: q, adjacency: q, total: 0.0 };
            score.finish(&input.weights);
            let title = format!("{}. {} daire · {:.1} × {:.1} m", k + 1, input.apartments.len(), c.frame.len / 1000.0, depth / 1000.0);
            Alternative { title, floors, score, areas, warnings, target: None }
        })
        .collect();
    Ok(PlanResult { alternatives, warnings })
}
