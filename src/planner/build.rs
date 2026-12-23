//! Yerleşim araması ve seçilen adaydan duvar/kapı/pencere üretimi.

use super::*;
use crate::doors_windows::{placement_error, Opening, OpeningKind};
use crate::geometry::*;
use crate::project::{floor_name, Floor, Room, RoomKind};
use crate::walls::{Wall, WallKind, EXTERIOR_T};
use std::collections::BTreeMap;

/// Eksene paralel dikdörtgen (mm).
#[derive(Clone, Copy, Debug)]
pub struct R {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl R {
    pub(super) fn w(&self) -> f64 {
        self.x1 - self.x0
    }
    pub(super) fn h(&self) -> f64 {
        self.y1 - self.y0
    }
    pub(super) fn area(&self) -> f64 {
        self.w() * self.h()
    }
    pub(super) fn center(&self) -> Pt {
        pt((self.x0 + self.x1) / 2.0, (self.y0 + self.y1) / 2.0)
    }
    /// Ortak kenar uzunluğu.
    pub(super) fn touch(&self, o: &R) -> f64 {
        let ox = self.x1.min(o.x1) - self.x0.max(o.x0);
        let oy = self.y1.min(o.y1) - self.y0.max(o.y0);
        if ox.abs() < 1.0 {
            oy.max(0.0)
        } else if oy.abs() < 1.0 {
            ox.max(0.0)
        } else {
            0.0
        }
    }
}

#[derive(Clone, Debug)]
pub struct Cell {
    pub spec: Spec,
    pub rects: Vec<R>,
    /// Daire numarası (0: ortak alan / müstakil ev).
    pub unit: u32,
}

impl Cell {
    pub(super) fn main(&self) -> R {
        *self.rects.iter().max_by(|a, b| a.area().total_cmp(&b.area())).expect("boş oda")
    }
    pub(super) fn area_m2(&self) -> f64 {
        self.rects.iter().map(R::area).sum::<f64>() / 1e6
    }
    pub(super) fn touch(&self, o: &Cell) -> f64 {
        self.rects.iter().flat_map(|a| o.rects.iter().map(move |b| a.touch(b))).sum()
    }
}

pub(super) struct Rng(pub(super) u64);
impl Rng {
    pub(super) fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    pub(super) fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    pub(super) fn coin(&mut self) -> bool {
        self.next() & 1 == 1
    }
    pub(super) fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            v.swap(i, self.below(i + 1));
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Template {
    Central,
    Wing,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Params {
    pub(super) template: Template,
    pub(super) transpose: bool,
    pub(super) mirror_x: bool,
    pub(super) mirror_y: bool,
    pub(super) short_corridor: bool,
    pub(super) aspect: f64,
}

struct FloorPlan {
    cells: Vec<Cell>,
    width: f64,
    depth: f64,
}

pub(super) fn snap50(v: f64) -> f64 {
    (v / 50.0).round() * 50.0
}

fn is_private(k: RoomKind) -> bool {
    matches!(k, RoomKind::Bedroom | RoomKind::MasterBedroom | RoomKind::Bathroom)
}

/// Şerit boyunca genişlik dağıtımı: asgari genişliklere uyarak hedef alanlara oranlar.
fn widths(specs: &[Spec], len: f64, depth: f64, relax: f64, input: &PlanInput) -> Option<Vec<f64>> {
    let min: Vec<f64> = specs
        .iter()
        .map(|s| if s.kind == RoomKind::Stairwell { 2400.0 } else { (s.min_width * relax).max(s.min_area * 1e6 * relax / depth) })
        .collect();
    let max: Vec<f64> = specs
        .iter()
        .zip(&min)
        .map(|(s, m)| {
            if s.kind == RoomKind::Stairwell {
                2600.0
            } else {
                (s.max_area(input) * 1.15e6 / depth).max(*m)
            }
        })
        .collect();
    if min.iter().sum::<f64>() > len {
        return None;
    }
    let solve = |cap: &[f64]| -> Vec<f64> {
        let (mut lo, mut hi) = (0.0f64, 1000.0f64);
        for _ in 0..50 {
            let k = (lo + hi) / 2.0;
            let sum: f64 = specs.iter().enumerate().map(|(i, s)| (k * s.target * 1e6 / depth).clamp(min[i], cap[i])).sum();
            if sum > len {
                hi = k
            } else {
                lo = k
            }
        }
        specs.iter().enumerate().map(|(i, s)| (lo * s.target * 1e6 / depth).clamp(min[i], cap[i])).collect()
    };
    let mut w = if max.iter().sum::<f64>() >= len {
        solve(&max)
    } else {
        // Azami sınırlar şeridi dolduramıyor: büyük mekânlar fazlalığı paylaşır.
        let cap: Vec<f64> = specs
            .iter()
            .zip(&max)
            .map(|(s, m)| if matches!(s.kind, RoomKind::Wc | RoomKind::Stairwell | RoomKind::Storage | RoomKind::Bathroom) { *m } else { len })
            .collect();
        solve(&cap)
    };
    let total: f64 = w.iter().sum();
    if total < len - 1.0 {
        let i = (0..w.len()).filter(|i| specs[*i].kind != RoomKind::Stairwell).max_by(|a, b| w[*a].total_cmp(&w[*b]))?;
        w[i] += len - total;
    }
    Some(w)
}

/// Uzunluk ekseni u, derinlik ekseni v olan yerel çerçevede kat yerleşimi.
#[allow(clippy::too_many_arguments)]
pub(super) fn layout(
    specs: &[Spec],
    a: &[usize],
    b: &[usize],
    wing: Option<usize>,
    p: &Params,
    len: f64,
    across: f64,
    depth_a: f64,
    corridor: f64,
    wing_len: f64,
    relax: f64,
    input: &PlanInput,
) -> Option<Vec<Cell>> {
    let start = wing_len;
    let strip_len = len - start;
    let depth_b = across - corridor - depth_a;
    if depth_a < 2200.0 * relax || depth_b < 2200.0 * relax || a.is_empty() || b.is_empty() {
        return None;
    }
    let pick = |ids: &[usize]| ids.iter().map(|i| specs[*i].clone()).collect::<Vec<_>>();
    let (sa, sb) = (pick(a), pick(b));
    let wa = widths(&sa, strip_len, depth_a, relax, input)?;
    let wb = widths(&sb, strip_len, depth_b, relax, input)?;
    let place = |s: &[Spec], w: &[f64], y0: f64, y1: f64| -> Vec<Cell> {
        let mut x = start;
        let n = s.len();
        s.iter()
            .zip(w)
            .enumerate()
            .map(|(i, (spec, w))| {
                let x1 = if i + 1 == n { len } else { snap50(x + w) };
                let r = R { x0: x, y0, x1, y1 };
                x = x1;
                Cell { spec: spec.clone(), rects: vec![r], unit: 0 }
            })
            .collect()
    };
    let mut ca = place(&sa, &wa, 0.0, depth_a);
    let mut cb = place(&sb, &wb, depth_a + corridor, across);
    let (mut c0, mut c1) = (start, len);
    if p.short_corridor {
        // Koridor uçlarını komşu odaya katarak dolaşım alanını azalt.
        for end in [false, true] {
            if !end && wing.is_some() {
                continue; // Kanat odasının geçişi bu uçtan.
            }
            let (ia, ib) = if end { (ca.len() - 1, cb.len() - 1) } else { (0, 0) };
            let (ra, rb) = (ca[ia].rects[0], cb[ib].rects[0]);
            let absorbable = |k: RoomKind| !matches!(k, RoomKind::Stairwell | RoomKind::Hall | RoomKind::Wc);
            let take_a = ra.w() >= rb.w();
            let (abs_w, other_w, kind) = if take_a { (ra.w(), rb.w(), ca[ia].spec.kind) } else { (rb.w(), ra.w(), cb[ib].spec.kind) };
            if !absorbable(kind) {
                continue;
            }
            let e = snap50((other_w - 1200.0).min(abs_w));
            if e < 400.0 {
                continue;
            }
            let (x0, x1) = if end { (len - e, len) } else { (start, start + e) };
            let r = R { x0, y0: depth_a, x1, y1: depth_a + corridor };
            if take_a {
                ca[ia].rects.push(r);
            } else {
                cb[ib].rects.push(r);
            }
            if end {
                c1 -= e;
            } else {
                c0 += e;
            }
        }
    }
    if c1 - c0 < 900.0 {
        return None;
    }
    let mut cells = Vec::new();
    if let Some(i) = wing {
        cells.push(Cell { spec: specs[i].clone(), rects: vec![R { x0: 0.0, y0: 0.0, x1: wing_len, y1: across }], unit: 0 });
    }
    cells.append(&mut ca);
    cells.append(&mut cb);
    let mut cs = spec(RoomKind::Corridor, "Koridor".into(), input);
    cs.target = 0.0;
    cs.min_area = 0.0;
    cells.push(Cell { spec: cs, rects: vec![R { x0: c0, y0: depth_a, x1: c1, y1: depth_a + corridor }], unit: 0 });
    Some(cells)
}

pub(super) fn transform(cells: &mut [Cell], p: &Params, width: f64, depth: f64) {
    for c in cells {
        for r in &mut c.rects {
            if p.transpose {
                *r = R { x0: r.y0, y0: r.x0, x1: r.y1, y1: r.x1 };
            }
            if p.mirror_x {
                (r.x0, r.x1) = (width - r.x1, width - r.x0);
            }
            if p.mirror_y {
                (r.y0, r.y1) = (depth - r.y1, depth - r.y0);
            }
        }
    }
}

/// Bir dikdörtgenin plan dış kenarlarındaki uzunlukları.
pub(super) fn exterior(c: &Cell, w: f64, d: f64) -> Vec<(Side, f64)> {
    let mut out = Vec::new();
    for r in &c.rects {
        if r.y0 < 1.0 {
            out.push((Side::Back, r.w()));
        }
        if r.y1 > d - 1.0 {
            out.push((Side::Front, r.w()));
        }
        if r.x0 < 1.0 {
            out.push((Side::Left, r.h()));
        }
        if r.x1 > w - 1.0 {
            out.push((Side::Right, r.h()));
        }
    }
    out
}

fn candidate(input: &PlanInput, program: &[Vec<Spec>], floor_area: f64, relax: f64, p: Params, rng: &mut Rng) -> Option<Vec<FloorPlan>> {
    // Eksen ölçüleri: dış yüzden dış yüze alan = floor_area.
    let area = floor_area * 1e6;
    let outer_w = (area * p.aspect).sqrt();
    let width = snap50(outer_w - EXTERIOR_T);
    let depth = snap50(area / outer_w - EXTERIOR_T);
    let (len, across) = if p.transpose { (depth, width) } else { (width, depth) };
    let corridor = if floor_area > 160.0 { 1400.0 } else { 1200.0 };
    let multi = program.len() > 1;

    let mut plans = Vec::new();
    let mut shared: Option<(f64, f64)> = None;
    for (floor, specs) in program.iter().enumerate() {
        let mut specs = specs.clone();
        let mut wing = None;
        if p.template == Template::Wing {
            wing = if floor == 0 {
                specs.iter().position(|s| s.kind == RoomKind::Living)
            } else {
                let mut s = spec(RoomKind::Other, "Aile Salonu".into(), input);
                s.target = floor_area * 0.16;
                specs.push(s);
                Some(specs.len() - 1)
            };
        }
        let mut a = Vec::new();
        let mut b = Vec::new();
        let mut stair = None;
        let public_in_a = rng.coin();
        for (i, s) in specs.iter().enumerate() {
            if Some(i) == wing {
                continue;
            }
            if s.kind == RoomKind::Stairwell {
                stair = Some(i);
                continue;
            }
            // Çoğunlukla bölge mantığı, ara sıra serbest atama.
            let to_a = if rng.below(4) == 0 { rng.coin() } else { is_private(s.kind) != public_in_a };
            if to_a {
                a.push(i)
            } else {
                b.push(i)
            }
        }
        // Boş kalan şeride yedek mekân ekle (az odalı üst katlar).
        for side in [true, false] {
            let empty = if side { a.is_empty() } else { b.is_empty() };
            if empty {
                let mut s = spec(RoomKind::Other, "Hobi Odası".into(), input);
                s.target = floor_area * 0.12;
                specs.push(s);
                if side {
                    a.push(specs.len() - 1)
                } else {
                    b.push(specs.len() - 1)
                }
            }
        }
        rng.shuffle(&mut a);
        rng.shuffle(&mut b);
        if let Some(s) = stair {
            a.insert(0, s);
        }
        let sum = |ids: &[usize]| ids.iter().map(|i| specs[*i].target).sum::<f64>();
        if wing.is_some() && len * 0.55 < 3200.0 * relax {
            return None;
        }
        let wing_len = match wing {
            Some(i) => shared.map_or_else(
                || snap50((specs[i].target * 1e6 / across).clamp(3200.0 * relax, len * 0.55)),
                |s| s.1,
            ),
            None => 0.0,
        };
        let usable = across - corridor;
        let depth_a = match shared {
            Some((d, _)) => d,
            None => {
                let (ta, tb) = (sum(&a), sum(&b));
                let frac = if ta + tb > 0.0 { ta / (ta + tb) } else { 0.5 };
                snap50((usable * frac).clamp((2400.0 * relax).min(usable / 2.0), usable - (2400.0 * relax).min(usable / 2.0)))
            }
        };
        if multi && shared.is_none() {
            shared = Some((depth_a, wing_len));
        }
        let mut cells = layout(&specs, &a, &b, wing, &p, len, across, depth_a, corridor, wing_len, relax, input)?;
        transform(&mut cells, &p, width, depth);
        // Antre bir dış duvara değmelidir (giriş kapısı).
        if let Some(h) = cells.iter().find(|c| c.spec.kind == RoomKind::Hall) {
            if exterior(h, width, depth).iter().all(|e| e.1 < 1200.0) {
                return None;
            }
        }
        plans.push(FloorPlan { cells, width, depth });
    }
    Some(plans)
}

fn score(input: &PlanInput, plans: &[FloorPlan]) -> Score {
    let (mut fit, mut prop, mut n) = (0.0f64, 0.0f64, 0.0f64);
    let (mut circ, mut total) = (0.0, 0.0);
    let (mut light, mut light_n) = (0.0, 0.0);
    let (mut privacy, mut privacy_n) = (0.0, 0.0);
    let (mut wet, mut wet_n) = (0.0, 0.0);
    let (mut adj, mut adj_n) = (0.0, 0.0);
    for plan in plans {
        let (w, d) = (plan.width, plan.depth);
        let diag = w.hypot(d);
        let cells = &plan.cells;
        let find = |k: RoomKind| cells.iter().find(|c| c.spec.kind == k);
        for c in cells {
            let r = c.main();
            total += c.area_m2();
            if matches!(c.spec.kind, RoomKind::Corridor) {
                circ += c.area_m2();
                continue;
            }
            if c.spec.kind == RoomKind::Hall {
                circ += c.area_m2() * 0.5;
                // Giriş ön cephede olmalı.
                adj += if exterior(c, w, d).iter().any(|e| e.0 == Side::Front) { 2.0 } else { 0.0 };
                adj_n += 2.0;
            }
            if c.spec.target > 0.0 && c.spec.kind != RoomKind::Stairwell {
                let dev = (c.area_m2() - c.spec.target) / c.spec.target;
                fit += dev.abs().min(1.0);
                let ratio = r.w().max(r.h()) / r.w().min(r.h()).max(1.0);
                let allowed = match c.spec.kind {
                    RoomKind::Wc | RoomKind::Storage | RoomKind::Laundry | RoomKind::Hall => 2.6,
                    RoomKind::Bathroom => 2.0,
                    _ => 1.5,
                };
                prop += ((ratio - allowed).max(0.0) / 1.5).min(1.0);
                n += 1.0;
            }
            if matches!(c.spec.kind, RoomKind::Living | RoomKind::Kitchen | RoomKind::Bedroom | RoomKind::MasterBedroom | RoomKind::Study) {
                let ext = exterior(c, w, d);
                let weight = if c.spec.kind == RoomKind::Living { 2.5 } else { 1.0 };
                let mut v = 0.0;
                if ext.iter().any(|e| e.1 >= 1500.0) {
                    v = 0.7;
                    let best = ext.iter().map(|e| Compass::of_side(input.back_faces, e.0).daylight()).fold(0.0, f64::max);
                    v += 0.3 * best;
                }
                if c.spec.kind == RoomKind::Living {
                    let wanted = ext.iter().any(|e| e.0 == input.living_side && e.1 >= 2500.0);
                    v *= if wanted { 1.0 } else { 0.35 };
                }
                light += v * weight;
                light_n += weight;
            }
        }
        if let Some(living) = find(RoomKind::Living) {
            let lc = living.main().center();
            for c in cells.iter().filter(|c| matches!(c.spec.kind, RoomKind::Bedroom | RoomKind::MasterBedroom)) {
                privacy += (c.main().center().dist(lc) / (diag * 0.55)).min(1.0) * 0.6;
                privacy += if c.touch(living) < 1.0 { 0.4 } else { 0.0 };
                privacy_n += 1.0;
            }
            if let Some(k) = find(RoomKind::Kitchen) {
                adj += if k.touch(living) >= 900.0 { 3.0 } else { (1.0 - k.main().center().dist(lc) / diag).max(0.0) };
                adj_n += 3.0;
            }
            if let Some(h) = find(RoomKind::Hall) {
                adj += (1.0 - h.main().center().dist(lc) / diag).max(0.0);
                adj_n += 1.0;
            }
        }
        for bath in cells.iter().filter(|c| c.spec.kind == RoomKind::Bathroom) {
            let near = cells
                .iter()
                .filter(|c| matches!(c.spec.kind, RoomKind::Bedroom | RoomKind::MasterBedroom))
                .map(|c| c.main().center().dist(bath.main().center()))
                .fold(f64::MAX, f64::min);
            if near < f64::MAX {
                adj += (1.0 - near / diag).max(0.0);
                adj_n += 1.0;
            }
        }
        let wets: Vec<Pt> = cells.iter().filter(|c| c.spec.kind.wet()).map(|c| c.main().center()).collect();
        for i in 0..wets.len() {
            let nearest = (0..wets.len()).filter(|j| *j != i).map(|j| wets[i].dist(wets[j])).fold(f64::MAX, f64::min);
            if nearest < f64::MAX {
                wet += (1.0 - (nearest - 2000.0).max(0.0) / (diag * 0.6)).max(0.0);
                wet_n += 1.0;
            }
        }
    }
    let ratio = |v: f64, n: f64| if n > 0.0 { 100.0 * v / n } else { 100.0 };
    let share = if total > 0.0 { circ / total } else { 0.0 };
    let mut s = Score {
        area_fit: (100.0 - ratio(fit, n.max(1.0)) * 1.5).clamp(0.0, 100.0),
        proportion: (100.0 - ratio(prop, n.max(1.0)) * 2.0).clamp(0.0, 100.0),
        circulation: (100.0 - (share - 0.07).max(0.0) * 550.0).clamp(0.0, 100.0),
        daylight: ratio(light, light_n),
        privacy: ratio(privacy, privacy_n),
        wet_group: ratio(wet, wet_n),
        adjacency: ratio(adj, adj_n),
        total: 0.0,
    };
    s.finish(&input.weights);
    s
}

pub(super) fn search(
    input: &PlanInput,
    program: &[Vec<Spec>],
    floor_area: f64,
    relax: f64,
    count: usize,
    next_id: &mut dyn FnMut() -> u64,
) -> Vec<Alternative> {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut best: BTreeMap<(u8, bool, u8), (f64, Vec<FloorPlan>, Score, Params)> = BTreeMap::new();
    let aspects = [1.0, 1.15, 1.3, 1.45, 1.6, 0.85, 0.72];
    for i in 0..24_000usize {
        let template = if i % 2 == 0 { Template::Central } else { Template::Wing };
        let p = Params {
            template,
            transpose: rng.coin(),
            mirror_x: rng.coin(),
            mirror_y: rng.coin(),
            short_corridor: rng.below(3) != 0,
            aspect: aspects[rng.below(aspects.len())],
        };
        let Some(plans) = candidate(input, program, floor_area, relax, p, &mut rng) else { continue };
        let s = score(input, &plans);
        // Aile: şablon + koridor yönü + salonun bulunduğu çeyrek.
        let living = plans[0]
            .cells
            .iter()
            .find(|c| c.spec.kind == RoomKind::Living)
            .map(|c| c.main().center())
            .unwrap_or_default();
        let quad = (living.x > plans[0].width / 2.0) as u8 + 2 * ((living.y > plans[0].depth / 2.0) as u8);
        let key = (template as u8, p.transpose, quad);
        if best.get(&key).is_none_or(|b| s.total > b.0) {
            best.insert(key, (s.total, plans, s, p));
        }
    }
    let mut all: Vec<_> = best.into_values().collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    // Önce farklı şablon/yön birleşimleri, sonra kalan en iyiler.
    let mut chosen = Vec::new();
    let mut rest = Vec::new();
    let mut seen = Vec::new();
    for c in all {
        let key = (c.3.template == Template::Wing, c.3.transpose);
        if seen.contains(&key) {
            rest.push(c);
        } else {
            seen.push(key);
            chosen.push(c);
        }
    }
    chosen.extend(rest);
    chosen.truncate(count);
    chosen.sort_by(|a, b| b.0.total_cmp(&a.0));
    chosen
        .into_iter()
        .enumerate()
        .map(|(i, (_, plans, score, p))| {
            let title = format!(
                "{}. {} · {} koridor",
                i + 1,
                if p.template == Template::Wing { "Salon kanadı" } else { "Merkezi koridor" },
                if p.transpose { "dikey" } else { "yatay" }
            );
            let mut warnings = Vec::new();
            let mut areas = Vec::new();
            let floors: Vec<Floor> = plans.into_iter().enumerate().map(|(n, plan)| realize(input, plan, n, next_id, &mut warnings)).collect();
            for (n, floor) in floors.iter().enumerate() {
                for v in floor.room_views() {
                    let target = v.room.map_or(0.0, |r| {
                        program[n].iter().find(|s| s.name == r.name).map_or(0.0, |s| s.target)
                    });
                    areas.push((n, v.name().to_string(), target, v.area() / 1e6));
                }
            }
            if input.auto_furnish {
                let mut floors = floors;
                for f in floors.iter_mut() {
                    super::furnish::furnish_floor(f, next_id);
                }
                return Alternative { title, floors, score, areas, warnings, target: None };
            }
            Alternative { title, floors, score, areas, warnings, target: None }
        })
        .collect()
}

// ---------------------------------------------------------------- Geometri üretimi

pub(super) fn walls_from_cells(cells: &[Cell], next_id: &mut dyn FnMut() -> u64) -> Vec<Wall> {
    let mut xs: Vec<f64> = cells.iter().flat_map(|c| c.rects.iter().flat_map(|r| [r.x0, r.x1])).collect();
    let mut ys: Vec<f64> = cells.iter().flat_map(|c| c.rects.iter().flat_map(|r| [r.y0, r.y1])).collect();
    for v in [&mut xs, &mut ys] {
        v.sort_by(f64::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < 1.0);
    }
    let label = |i: isize, j: isize| -> Option<usize> {
        if i < 0 || j < 0 || i as usize + 1 >= xs.len() || j as usize + 1 >= ys.len() {
            return None;
        }
        let c = pt((xs[i as usize] + xs[i as usize + 1]) / 2.0, (ys[j as usize] + ys[j as usize + 1]) / 2.0);
        cells.iter().position(|cell| cell.rects.iter().any(|r| c.x > r.x0 && c.x < r.x1 && c.y > r.y0 && c.y < r.y1))
    };
    let kind = |a: Option<usize>, b: Option<usize>| -> Option<WallKind> {
        if a == b {
            return None;
        }
        let outdoor = |i: Option<usize>| i.is_none_or(|i| cells[i].spec.kind.outdoor());
        Some(match (outdoor(a), outdoor(b)) {
            (true, true) => WallKind::Railing,
            (false, false) => {
                let garage = |i: Option<usize>| i.is_some_and(|i| cells[i].spec.kind == RoomKind::Garage);
                if garage(a) || garage(b) {
                    WallKind::Exterior
                } else {
                    WallKind::Interior
                }
            }
            _ => WallKind::Exterior,
        })
    };
    let thick = |a: Option<usize>, b: Option<usize>, k: WallKind| match (a, b) {
        (Some(a), Some(b)) if k == WallKind::Interior && cells[a].unit != cells[b].unit => 200.0,
        _ => k.default_thickness(),
    };
    let mut walls = Vec::new();
    let mut emit = |a: Pt, b: Pt, k: WallKind, thickness: f64| {
        walls.push(Wall { id: next_id(), a, b, thickness, kind: k, bulge: 0.0, look_a: None, look_b: None });
    };
    for vertical in [true, false] {
        let (lines, steps) = if vertical { (&xs, &ys) } else { (&ys, &xs) };
        for (i, line) in lines.iter().enumerate() {
            let mut run: Option<(f64, (WallKind, f64))> = None;
            for j in 0..steps.len() {
                let k = if j + 1 < steps.len() {
                    let (i, j) = (i as isize, j as isize);
                    let (a, b) = if vertical { (label(i - 1, j), label(i, j)) } else { (label(j, i - 1), label(j, i)) };
                    kind(a, b).map(|k| (k, thick(a, b, k)))
                } else {
                    None
                };
                if run.map(|r| Some(r.1) != k).unwrap_or(false) {
                    let (s, rk) = run.take().expect("koşu");
                    if vertical {
                        emit(pt(*line, s), pt(*line, steps[j]), rk.0, rk.1);
                    } else {
                        emit(pt(s, *line), pt(steps[j], *line), rk.0, rk.1);
                    }
                }
                if run.is_none() {
                    run = k.map(|k| (steps[j], k));
                }
            }
        }
    }
    walls
}

/// İki oda arasındaki duvar parçaları: (duvar indeksi, başlangıç ofseti, bitiş ofseti).
pub(super) fn shared_segments(walls: &[Wall], a: &Cell, b: Option<&Cell>, cells: &[Cell]) -> Vec<(usize, f64, f64)> {
    let mut out = Vec::new();
    let inside = |c: &Cell, p: Pt| c.rects.iter().any(|r| p.x > r.x0 && p.x < r.x1 && p.y > r.y0 && p.y < r.y1);
    let any = |p: Pt| cells.iter().any(|c| inside(c, p));
    for (wi, w) in walls.iter().enumerate() {
        let n = w.dir().perp() * 200.0;
        let step = 50.0;
        let count = (w.length() / step).floor() as usize;
        let mut start: Option<f64> = None;
        for i in 0..=count {
            let t = i as f64 * step;
            let ok = i < count && {
                let m = w.point_at(t + step / 2.0);
                let (p, q) = (m + n, m - n);
                match b {
                    Some(b) => (inside(a, p) && inside(b, q)) || (inside(a, q) && inside(b, p)),
                    None => (inside(a, p) && !any(q)) || (inside(a, q) && !any(p)),
                }
            };
            match (ok, start) {
                (true, None) => start = Some(t),
                (false, Some(s)) => {
                    out.push((wi, s, t));
                    start = None;
                }
                _ => {}
            }
        }
    }
    out.sort_by(|a, b| (b.2 - b.1).total_cmp(&(a.2 - a.1)));
    out
}

pub(super) struct Placer<'a> {
    pub(super) walls: &'a [Wall],
    pub(super) openings: Vec<Opening>,
}

impl Placer<'_> {
    /// Parça üzerinde geçerli ilk konuma açıklık koyar; `into` açılma yönündeki odadır.
    pub(super) fn place(
        &mut self,
        seg: (usize, f64, f64),
        kind: OpeningKind,
        width: f64,
        near_start: bool,
        into: Option<&Cell>,
        next_id: &mut dyn FnMut() -> u64,
    ) -> bool {
        let w = &self.walls[seg.0];
        let (s, e) = (seg.1 + 120.0, seg.2 - 120.0);
        if e - s < width {
            return false;
        }
        let (lo, hi) = (s + width / 2.0, e - width / 2.0);
        let mid = (lo + hi) / 2.0;
        let prefs: Vec<f64> = if near_start { vec![lo, mid, hi] } else { vec![mid, lo, hi, (lo + mid) / 2.0, (mid + hi) / 2.0] };
        for offset in prefs {
            let mut o = Opening::new(0, w.id, offset, kind);
            o.width = width;
            if placement_error(&o, w, self.walls, &self.openings).is_some() {
                continue;
            }
            if let Some(cell) = into {
                let c = o.center(w) + w.dir().perp() * 400.0;
                o.flip_swing = !cell.rects.iter().any(|r| c.x > r.x0 && c.x < r.x1 && c.y > r.y0 && c.y < r.y1);
                // Menteşe yakın köşede kalsın.
                o.flip_hinge = offset > mid + 1.0;
            }
            o.id = next_id();
            self.openings.push(o);
            return true;
        }
        false
    }

    pub(super) fn connect(
        &mut self,
        segs: &[(usize, f64, f64)],
        kind: OpeningKind,
        widths: &[f64],
        near_start: bool,
        into: Option<&Cell>,
        next_id: &mut dyn FnMut() -> u64,
    ) -> bool {
        widths.iter().any(|w| segs.iter().any(|s| self.place(*s, kind, *w, near_start, into, next_id)))
    }
}

/// `members` içindeki odaları kendi koridorlarına, salon–mutfak ve balkonlara bağlar.
/// `all` dış cephe sınaması için kattaki bütün mekânlardır.
pub(super) fn connect_rooms(
    placer: &mut Placer,
    walls: &[Wall],
    all: &[Cell],
    members: &[&Cell],
    next_id: &mut dyn FnMut() -> u64,
    warnings: &mut Vec<String>,
) {
    let find = |k: RoomKind| members.iter().copied().find(|c| c.spec.kind == k);
    let corridor = find(RoomKind::Corridor);
    let living = find(RoomKind::Living);
    // 2) Her mekânı koridora bağla.
    if let Some(cor) = corridor {
        for c in members.iter().copied() {
            let k = c.spec.kind;
            if k == RoomKind::Corridor || k.outdoor() || k == RoomKind::Garage {
                continue;
            }
            let segs = shared_segments(walls, c, Some(cor), all);
            let (kind, sizes): (OpeningKind, &[f64]) = match k {
                RoomKind::Hall | RoomKind::Stairwell => (OpeningKind::Passage, &[1400.0, 1000.0, 900.0]),
                RoomKind::Living => (OpeningKind::DoubleDoor, &[1500.0, 1100.0, 900.0, 800.0]),
                RoomKind::Wc | RoomKind::Storage | RoomKind::Laundry => (OpeningKind::SingleDoor, &[800.0, 700.0]),
                RoomKind::Bathroom => (OpeningKind::SingleDoor, &[800.0, 700.0]),
                _ => (OpeningKind::SingleDoor, &[900.0, 800.0, 700.0]),
            };
            // Antre ve merdiven geçişi ortalanır, kapılar köşeye yakın.
            let near = kind == OpeningKind::SingleDoor;
            let mut ok = placer.connect(&segs, kind, sizes, near, Some(c), next_id)
                || (kind == OpeningKind::DoubleDoor && placer.connect(&segs, OpeningKind::SingleDoor, &[900.0, 800.0], true, Some(c), next_id));
            if !ok {
                // Koridora doğrudan bağlanamıyorsa bağlı bir komşu üzerinden geç.
                let order = [RoomKind::Hall, RoomKind::Living, RoomKind::Kitchen, RoomKind::MasterBedroom, RoomKind::Bedroom];
                ok = order.iter().filter_map(|k| find(*k)).any(|n| {
                    let segs = shared_segments(walls, c, Some(n), all);
                    placer.connect(&segs, OpeningKind::SingleDoor, &[800.0, 700.0], true, Some(c), next_id)
                });
                if !ok {
                    warnings.push(format!("{} için kapı yerleştirilemedi.", c.spec.name));
                }
            }
        }
    }
    // 3) Salon – mutfak bağlantısı.
    if let Some(l) = living {
        if let Some(k) = find(RoomKind::Kitchen) {
            let segs = shared_segments(walls, k, Some(l), all);
            placer.connect(&segs, OpeningKind::SlidingDoor, &[1400.0, 1000.0, 900.0], false, Some(k), next_id);
        }
    }
    // 4) Balkon / teras kapıları.
    for c in members.iter().copied().filter(|c| c.spec.kind.outdoor()) {
        let order = [RoomKind::Living, RoomKind::MasterBedroom, RoomKind::Kitchen, RoomKind::Bedroom, RoomKind::Other, RoomKind::Study, RoomKind::Corridor];
        let ok = order.iter().filter_map(|k| find(*k)).any(|n| {
            let segs = shared_segments(walls, n, Some(c), all);
            placer.connect(&segs, OpeningKind::BalconyDoor, &[1000.0, 900.0], false, Some(n), next_id)
        });
        if !ok {
            warnings.push(format!("{} için kapı yerleştirilemedi.", c.spec.name));
        }
    }
}

pub(super) fn add_windows(placer: &mut Placer, walls: &[Wall], cells: &[Cell], next_id: &mut dyn FnMut() -> u64) {
    // 6) Pencereler.
    for c in cells {
        let k = c.spec.kind;
        if k.outdoor() || matches!(k, RoomKind::Garage | RoomKind::Storage | RoomKind::Hall) {
            continue;
        }
        let segs = shared_segments(walls, c, None, cells);
        let mut placed = 0;
        let want = match k {
            RoomKind::Living => 3,
            RoomKind::Kitchen | RoomKind::MasterBedroom => 2,
            _ => 1,
        };
        for seg in &segs {
            if placed >= want {
                break;
            }
            let len = seg.2 - seg.1;
            let (kind, sizes): (OpeningKind, &[f64]) = match k {
                RoomKind::Living => (OpeningKind::FrenchWindow, &[2400.0, 1800.0, 1200.0, 900.0]),
                RoomKind::Bathroom | RoomKind::Wc | RoomKind::Laundry => (OpeningKind::SmallWindow, &[600.0, 500.0]),
                RoomKind::Corridor => (OpeningKind::Window, &[700.0, 600.0]),
                _ => (OpeningKind::Window, &[1600.0, 1400.0, 1000.0, 700.0]),
            };
            let sizes: Vec<f64> = sizes.iter().copied().filter(|s| *s <= len * 0.75).collect();
            if placer.connect(&[*seg], kind, &sizes, false, None, next_id) {
                placed += 1;
            }
        }
    }

}

fn realize(input: &PlanInput, plan: FloorPlan, floor_index: usize, next_id: &mut dyn FnMut() -> u64, warnings: &mut Vec<String>) -> Floor {
    let (w, d) = (plan.width, plan.depth);
    let mut cells = plan.cells;
    add_outdoor(input, &mut cells, floor_index, w, d, warnings);
    let walls = walls_from_cells(&cells, next_id);
    let mut placer = Placer { walls: &walls, openings: Vec::new() };
    let find = |k: RoomKind| cells.iter().find(|c| c.spec.kind == k);
    let corridor = find(RoomKind::Corridor);

    // 1) Giriş kapısı.
    if floor_index == 0 {
        if let Some(hall) = find(RoomKind::Hall) {
            let mut segs = shared_segments(&walls, hall, None, &cells);
            // Ön cepheyi (en büyük y) tercih et.
            segs.sort_by(|a, b| walls[b.0].a.y.min(walls[b.0].b.y).total_cmp(&walls[a.0].a.y.min(walls[a.0].b.y)));
            if !placer.connect(&segs, OpeningKind::EntranceDoor, &[1000.0, 900.0], false, Some(hall), next_id) {
                warnings.push("Giriş kapısı için uygun dış duvar bulunamadı.".into());
            }
        }
    }
    connect_rooms(&mut placer, &walls, &cells, &cells.iter().collect::<Vec<_>>(), next_id, warnings);
    // 5) Garaj kapısı.
    if let Some(g) = find(RoomKind::Garage) {
        let mut segs = shared_segments(&walls, g, None, &cells);
        segs.sort_by(|a, b| walls[b.0].a.y.min(walls[b.0].b.y).total_cmp(&walls[a.0].a.y.min(walls[a.0].b.y)));
        placer.connect(&segs, OpeningKind::SlidingDoor, &[2600.0, 2400.0], false, None, next_id);
        if let Some(h) = find(RoomKind::Hall).or(corridor) {
            let segs = shared_segments(&walls, g, Some(h), &cells);
            placer.connect(&segs, OpeningKind::SingleDoor, &[900.0], true, Some(g), next_id);
        }
    }
    add_windows(&mut placer, &walls, &cells, next_id);

    let openings = placer.openings;
    let mut floor = Floor { name: floor_name(floor_index), walls, openings, ..Default::default() };
    for c in &cells {
        let seed = c.main().center();
        floor.rooms.push(Room::new(next_id(), c.spec.name.clone(), c.spec.kind, seed));
    }
    floor
}

pub(super) fn overlaps(cells: &[Cell], r: &R) -> bool {
    cells.iter().any(|c| c.rects.iter().any(|a| a.x0 < r.x1 - 1.0 && a.x1 > r.x0 + 1.0 && a.y0 < r.y1 - 1.0 && a.y1 > r.y0 + 1.0))
}

/// Verilen odanın dış kenarına bitişik, verilen derinlikte açık alan dikdörtgeni.
pub(super) fn attach(cells: &[Cell], host: &Cell, preferred: Side, depth_mm: f64, max_len: f64, w: f64, d: f64) -> Option<R> {
    let mut sides = vec![preferred];
    sides.extend(Side::ALL.into_iter().filter(|s| *s != preferred && *s != Side::Front));
    sides.push(Side::Front);
    for side in sides {
        for r in &host.rects {
            let (ok, len) = match side {
                Side::Back => (r.y0 < 1.0, r.w()),
                Side::Front => (r.y1 > d - 1.0, r.w()),
                Side::Left => (r.x0 < 1.0, r.h()),
                Side::Right => (r.x1 > w - 1.0, r.h()),
            };
            if !ok || len < 1800.0 {
                continue;
            }
            let l = len.min(max_len);
            let off = (len - l) / 2.0;
            let a = match side {
                Side::Back => R { x0: r.x0 + off, y0: -depth_mm, x1: r.x0 + off + l, y1: 0.0 },
                Side::Front => R { x0: r.x0 + off, y0: d, x1: r.x0 + off + l, y1: d + depth_mm },
                Side::Left => R { x0: -depth_mm, y0: r.y0 + off, x1: 0.0, y1: r.y0 + off + l },
                Side::Right => R { x0: w, y0: r.y0 + off, x1: w + depth_mm, y1: r.y0 + off + l },
            };
            if !overlaps(cells, &a) {
                return Some(a);
            }
        }
    }
    None
}

fn add_outdoor(input: &PlanInput, cells: &mut Vec<Cell>, floor_index: usize, w: f64, d: f64, warnings: &mut Vec<String>) {
    let mut add = |cells: &mut Vec<Cell>, kind: RoomKind, name: String, hosts: &[RoomKind], side: Side, depth: f64, len: f64| {
        let found = hosts
            .iter()
            .flat_map(|k| cells.iter().filter(move |c| c.spec.kind == *k))
            .find_map(|host| attach(cells, host, side, depth, len, w, d));
        match found {
            Some(r) => {
                let mut s = spec(kind, name, input);
                s.target = 0.0;
                cells.push(Cell { spec: s, rects: vec![r], unit: 0 });
            }
            None => warnings.push(format!("{} için uygun cephe bulunamadı.", name)),
        }
    };
    let multi = input.floors > 1;
    if input.terrace && floor_index == 0 {
        add(cells, RoomKind::Terrace, RoomKind::Terrace.label().into(), &[RoomKind::Living, RoomKind::Kitchen], input.living_side, 2500.0, 6000.0);
    }
    if input.balcony && floor_index == usize::from(multi) {
        let hosts: &[RoomKind] = if input.terrace && !multi {
            &[RoomKind::MasterBedroom, RoomKind::Bedroom, RoomKind::Kitchen]
        } else {
            &[RoomKind::MasterBedroom, RoomKind::Living, RoomKind::Bedroom, RoomKind::Other]
        };
        let count = input.balcony_count.clamp(1, 4);
        for n in 0..count {
            let name = if count == 1 { RoomKind::Balcony.label().to_string() } else { format!("{} {}", RoomKind::Balcony.label(), n + 1) };
            add(cells, RoomKind::Balcony, name, hosts, input.living_side, 1500.0, 3500.0);
        }
    }
    if input.garage && floor_index == 0 {
        let (gw, gl) = (3400.0, 5600.0);
        let spots = [
            R { x0: -gw, y0: d - gl, x1: 0.0, y1: d },
            R { x0: w, y0: d - gl, x1: w + gw, y1: d },
            R { x0: -gw, y0: 0.0, x1: 0.0, y1: gl },
            R { x0: w, y0: 0.0, x1: w + gw, y1: gl },
        ];
        if let Some(r) = spots.iter().find(|r| !overlaps(cells, r)) {
            let mut s = spec(RoomKind::Garage, "Garaj".into(), input);
            s.target = 0.0;
            cells.push(Cell { spec: s, rects: vec![*r], unit: 0 });
        } else {
            warnings.push("Garaj için uygun yan cephe bulunamadı.".into());
        }
    }
}
