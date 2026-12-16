//! Otomatik mobilya yerleşimi: nesneler sırtı duvara gelecek şekilde, kapı ve
//! pencere önlerini kapatmadan ve birbiriyle çakışmadan yerleştirilir.

use crate::furniture::{Furniture, FurnitureKind as K};
use crate::geometry::*;
use crate::project::{Floor, RoomKind};

/// Kapı önlerinde boş bırakılması gereken alanlar.
pub fn door_clearances(floor: &Floor) -> Vec<Vec<Pt>> {
    let mut out = Vec::new();
    for o in floor.openings.iter().filter(|o| o.kind.is_door()) {
        let Some(w) = floor.wall(o.wall) else { continue };
        out.extend(o.swing_zones(w));
        let c = o.center(w);
        let d = w.tangent_at(o.offset);
        let ang = d.y.atan2(d.x).to_degrees();
        out.push(oriented_rect(c, o.width, w.thickness + 1200.0, ang).to_vec());
    }
    out
}

fn window_zones(floor: &Floor) -> Vec<Vec<Pt>> {
    floor
        .openings
        .iter()
        .filter(|o| o.kind.is_window())
        .filter_map(|o| {
            let w = floor.wall(o.wall)?;
            let d = w.tangent_at(o.offset);
            let ang = d.y.atan2(d.x).to_degrees();
            Some(oriented_rect(o.center(w), o.width, w.thickness + 700.0, ang).to_vec())
        })
        .collect()
}

fn fits(f: &Furniture, poly: &[Pt], placed: &[Furniture], doors: &[Vec<Pt>], windows: &[Vec<Pt>]) -> bool {
    let corners = f.corners();
    let shrunk = oriented_rect(f.pos, (f.w - 20.0).max(1.0), (f.d - 20.0).max(1.0), f.rot);
    if !shrunk.iter().all(|p| point_in_polygon(*p, poly)) {
        return false;
    }
    // Oda köşesi mobilyanın içine giriyorsa (L biçimli oda) reddet.
    if poly.iter().any(|p| point_in_polygon(*p, &shrunk)) {
        return false;
    }
    if placed.iter().any(|o| o.kind.solid() && convex_overlap(&corners, &o.corners(), 5.0)) {
        return false;
    }
    if doors.iter().any(|z| convex_overlap(&corners, z, 20.0)) {
        return false;
    }
    !(f.h > 1200.0 && windows.iter().any(|z| convex_overlap(&corners, z, 20.0)))
}

/// Duvara dayalı en uygun konumu arar.
#[allow(clippy::too_many_arguments)]
fn against_wall(
    kind: K,
    size: (f64, f64),
    poly: &[Pt],
    placed: &[Furniture],
    doors: &[Vec<Pt>],
    windows: &[Vec<Pt>],
    center_pref: bool,
    near: Option<Pt>,
) -> Option<Furniture> {
    let cw = signed_area(poly) > 0.0;
    let mut best: Option<(f64, Furniture)> = None;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let len = a.dist(b);
        if len + 1.0 < size.0 {
            continue;
        }
        let dir = (b - a).norm();
        let inward = if cw { dir.perp() } else { dir.perp() * -1.0 };
        // Yerel -y (sırt) duvara bakacak açı.
        let rot = inward.y.atan2(inward.x).to_degrees() - 90.0;
        let steps = ((len - size.0) / 100.0).floor() as usize;
        for s in 0..=steps {
            let t = size.0 / 2.0 + 10.0 + s as f64 * 100.0;
            let t = t.min(len - size.0 / 2.0 - 10.0);
            let mut f = Furniture::new(0, kind, a + dir * t + inward * (size.1 / 2.0 + 10.0), rot);
            f.w = size.0;
            f.d = size.1;
            if !fits(&f, poly, placed, doors, windows) {
                continue;
            }
            let mut score = if center_pref { -(t - len / 2.0).abs() / 1000.0 + len / 4000.0 } else { (t - len / 2.0).abs() / 1000.0 };
            if let Some(p) = near {
                score = -f.pos.dist(p) / 1000.0;
            }
            if best.as_ref().is_none_or(|b| score > b.0) {
                best = Some((score, f));
            }
        }
    }
    best.map(|b| b.1)
}

struct Ctx<'a> {
    poly: &'a [Pt],
    doors: &'a [Vec<Pt>],
    windows: &'a [Vec<Pt>],
    placed: Vec<Furniture>,
}

impl Ctx<'_> {
    /// Seçenekleri sırayla dener; ilk sığanı yerleştirir.
    fn put(&mut self, options: &[(K, f64)], center: bool, near: Option<Pt>) -> Option<Furniture> {
        for (kind, width) in options {
            let (_, d, _) = kind.size();
            if let Some(f) = against_wall(*kind, (*width, d), self.poly, &self.placed, self.doors, self.windows, center, near) {
                self.placed.push(f.clone());
                return Some(f);
            }
        }
        None
    }
    fn std(&mut self, kind: K, center: bool, near: Option<Pt>) -> Option<Furniture> {
        self.put(&[(kind, kind.size().0)], center, near)
    }
    fn free(&mut self, kind: K, pos: Pt, rot: f64) -> bool {
        let f = Furniture::new(0, kind, pos, rot);
        let ok = fits(&f, self.poly, &self.placed, self.doors, &[]);
        if ok {
            self.placed.push(f);
        }
        ok
    }
}

fn furnish_room(kind: RoomKind, open_plan: bool, ctx: &mut Ctx) {
    let bb = Bounds::of(ctx.poly);
    let c = label_point(ctx.poly);
    match kind {
        RoomKind::MasterBedroom | RoomKind::Bedroom => {
            let bed_kind = if kind == RoomKind::MasterBedroom { [(K::DoubleBed, 1600.0), (K::DoubleBed, 1400.0), (K::SingleBed, 900.0)].as_slice() } else { [(K::SingleBed, 1000.0), (K::SingleBed, 900.0)].as_slice() };
            if let Some(bed) = ctx.put(bed_kind, true, None) {
                let head = bed.world(pt(bed.w / 2.0 + 250.0, -bed.d / 2.0 + 200.0));
                ctx.std(K::Nightstand, false, Some(head));
            }
            ctx.put(&[(K::Wardrobe, 1800.0), (K::Wardrobe, 1200.0), (K::Wardrobe, 900.0)], false, None);
        }
        RoomKind::Living => {
            if open_plan {
                if let Some(first) = ctx.put(&[(K::Fridge, 700.0)], false, None) {
                    for k in [K::KitchenCounter, K::KitchenSink, K::Stove, K::KitchenCounter] {
                        let w = if k == K::KitchenCounter { 900.0 } else { k.size().0 };
                        ctx.put(&[(k, w)], false, Some(first.pos));
                    }
                }
            }
            let sofa = ctx.put(&[(K::Sofa, 2100.0), (K::Sofa, 1800.0)], true, None);
            if let Some(sofa) = sofa {
                let front = sofa.world(pt(0.0, sofa.d / 2.0 + 750.0));
                ctx.free(K::CoffeeTable, front, sofa.rot);
                let tv = sofa.world(pt(0.0, sofa.d / 2.0 + 3200.0));
                ctx.put(&[(K::TvUnit, 1800.0), (K::TvUnit, 1200.0)], false, Some(tv));
                ctx.std(K::Armchair, false, Some(front));
            }
            let spots = [pt(bb.min.x + bb.width() * 0.25, c.y), pt(bb.min.x + bb.width() * 0.75, c.y), pt(c.x, bb.min.y + bb.height() * 0.25), pt(c.x, bb.min.y + bb.height() * 0.75), c];
            if area(ctx.poly) > 22e6 {
                let table = if area(ctx.poly) > 32e6 { K::DiningTable6 } else { K::DiningTable4 };
                let _ = spots.iter().any(|p| ctx.free(table, *p, 0.0) || ctx.free(table, *p, 90.0));
            }
            ctx.std(K::Plant, false, None);
        }
        RoomKind::Kitchen => {
            if let Some(first) = ctx.std(K::Fridge, false, None) {
                for k in [K::KitchenCounter, K::KitchenSink, K::KitchenCounter, K::Stove, K::Dishwasher] {
                    let w = if k == K::KitchenCounter { 900.0 } else { k.size().0 };
                    ctx.put(&[(k, w), (k, 600.0)], false, Some(first.pos));
                }
            }
            if area(ctx.poly) > 10e6 {
                let _ = ctx.free(K::DiningTable4, c, 0.0) || ctx.free(K::DiningTable4, c, 90.0);
            }
        }
        RoomKind::Bathroom => {
            ctx.put(&[(K::Bathtub, 1700.0), (K::Shower, 900.0), (K::Shower, 800.0)], false, None);
            ctx.std(K::Toilet, false, None);
            ctx.put(&[(K::Washbasin, 600.0), (K::Washbasin, 450.0)], false, None);
        }
        RoomKind::Wc => {
            ctx.std(K::Toilet, false, None);
            ctx.put(&[(K::Washbasin, 500.0), (K::Washbasin, 400.0)], false, None);
        }
        RoomKind::Study => {
            if let Some(d) = ctx.put(&[(K::Desk, 1400.0), (K::Desk, 1100.0)], true, None) {
                ctx.free(K::Chair, d.world(pt(0.0, d.d / 2.0 + 260.0)), d.rot + 180.0);
            }
            ctx.std(K::Bookshelf, false, None);
        }
        RoomKind::Laundry => {
            ctx.std(K::WashingMachine, false, None);
            ctx.std(K::WashingMachine, false, None);
        }
        RoomKind::Storage => {
            ctx.put(&[(K::Bookshelf, 900.0)], false, None);
        }
        RoomKind::Hall => {
            ctx.put(&[(K::ShoeCabinet, 900.0), (K::ShoeCabinet, 600.0)], false, None);
        }
        RoomKind::Garage => {
            let rot = if bb.width() > bb.height() { 90.0 } else { 0.0 };
            ctx.free(K::Car, bb.center(), rot);
        }
        RoomKind::Stairwell => {
            let pw = (bb.width().min(bb.height()) - 200.0).min(1100.0);
            let pd = (bb.width().max(bb.height()) - 900.0).clamp(2000.0, 4200.0);
            let rot = if bb.width() > bb.height() { 90.0 } else { 0.0 };
            // Merdiven tüm katlarda aynı yerde dursun diye kapıdan bağımsız yerleştirilir.
            let mut f = Furniture::new(0, K::Stairs, pt(bb.min.x + pw.min(pd) / 2.0 + 60.0, bb.center().y), rot);
            if rot != 0.0 {
                f.pos = pt(bb.center().x, bb.min.y + pw / 2.0 + 60.0);
            }
            f.w = pw;
            f.d = pd;
            ctx.placed.push(f);
        }
        _ => {}
    }
}

/// Kattaki tüm odalara mobilya yerleştirir. Mevcut mobilyalar korunur ve engel sayılır.
pub fn furnish_floor(floor: &mut Floor, next_id: &mut dyn FnMut() -> u64) -> usize {
    let doors = door_clearances(floor);
    let windows = window_zones(floor);
    let mut added = Vec::new();
    let has_kitchen = floor.rooms.iter().any(|r| r.kind == RoomKind::Kitchen);
    for view in floor.room_views() {
        let Some(room) = view.room else { continue };
        let poly = &view.face.net;
        // İçinde zaten mobilya olan odaya dokunma.
        if floor.furniture.iter().any(|f| point_in_polygon(f.pos, poly)) {
            continue;
        }
        let mut ctx = Ctx { poly, doors: &doors, windows: &windows, placed: Vec::new() };
        let open_plan = !has_kitchen && room.name.contains("Mutfak");
        furnish_room(room.kind, open_plan, &mut ctx);
        added.extend(ctx.placed);
    }
    let count = added.len();
    for mut f in added {
        f.id = next_id();
        floor.furniture.push(f);
    }
    count
}
