//! 2B CAD düzenleme işlemleri: seçim, taşıma, döndürme, kopyalama, silme,
//! kırpma, uzatma, yakalama ve oda etiketlerinin güncel tutulması.

use crate::doors_windows::Opening;
use crate::geometry::*;
use crate::project::{Floor, Project, Room, RoomKind, Settings, ShapeKind, Shape};
use crate::walls::Wall;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Wall(u64),
    Opening(u64),
    Furniture(u64),
    Room(u64),
    Shape(u64),
    Dim(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapKind {
    None,
    Grid,
    Endpoint,
    Midpoint,
    Intersection,
    OnObject,
}

impl SnapKind {
    pub fn label(self) -> &'static str {
        match self {
            SnapKind::None => "",
            SnapKind::Grid => "Izgara",
            SnapKind::Endpoint => "Uç nokta",
            SnapKind::Midpoint => "Orta nokta",
            SnapKind::Intersection => "Kesişim",
            SnapKind::OnObject => "Nesne üzeri",
        }
    }
}

/// Kattaki tüm doğru parçaları (duvar eksenleri ve çizim nesneleri).
fn segments(floor: &Floor, skip: &[Item]) -> Vec<(Pt, Pt)> {
    let mut out: Vec<(Pt, Pt)> = floor.walls.iter().filter(|w| !skip.contains(&Item::Wall(w.id))).flat_map(|w| w.segments()).collect();
    for s in floor.shapes.iter().filter(|s| !skip.contains(&Item::Shape(s.id))) {
        match s.kind {
            ShapeKind::Line => out.push((s.points[0], s.points[1])),
            ShapeKind::Polygon => {
                for i in 0..s.points.len() {
                    out.push((s.points[i], s.points[(i + 1) % s.points.len()]));
                }
            }
            ShapeKind::Circle => {}
        }
    }
    out
}

/// İmleci uç/orta/kesişim noktalarına, nesne üzerine veya ızgaraya yakalar.
pub fn snap(floor: &Floor, p: Pt, settings: &Settings, tol: f64, skip: &[Item]) -> (Pt, SnapKind) {
    if settings.object_snap {
        let segs = segments(floor, skip);
        let mut best: Option<(f64, Pt, SnapKind)> = None;
        let mut offer = |q: Pt, k: SnapKind, bias: f64| {
            let d = p.dist(q);
            if d <= tol && best.is_none_or(|b| d * bias < b.0) {
                best = Some((d * bias, q, k));
            }
        };
        for w in floor.walls.iter().filter(|w| w.is_curved() && !skip.contains(&Item::Wall(w.id))) {
            offer(w.a, SnapKind::Endpoint, 0.6);
            offer(w.b, SnapKind::Endpoint, 0.6);
            offer(w.point_at(w.length() / 2.0), SnapKind::Midpoint, 0.9);
        }
        let curve_parts: Vec<(Pt, Pt)> = floor.walls.iter().filter(|w| w.is_curved()).flat_map(|w| w.segments()).collect();
        for (a, b) in segs.iter().filter(|s| !curve_parts.contains(s)) {
            offer(*a, SnapKind::Endpoint, 0.6);
            offer(*b, SnapKind::Endpoint, 0.6);
            offer(a.lerp(*b, 0.5), SnapKind::Midpoint, 0.9);
        }
        for s in floor.shapes.iter().filter(|s| s.kind == ShapeKind::Circle) {
            offer(s.points[0], SnapKind::Endpoint, 0.6);
        }
        let near: Vec<_> = segs.iter().filter(|(a, b)| dist_to_segment(p, *a, *b) <= tol).collect();
        for (i, (a, b)) in near.iter().enumerate() {
            for (c, d) in near.iter().skip(i + 1) {
                if let Some(q) = segment_intersection(*a, *b, *c, *d) {
                    offer(q, SnapKind::Intersection, 0.7);
                }
            }
        }
        if let Some((_, q, k)) = best {
            return (q, k);
        }
        // Nesne üzeri: ızgara açıksa doğru boyunca da ızgara adımı uygulanır.
        if let Some((a, b)) = near.iter().min_by(|x, y| dist_to_segment(p, x.0, x.1).total_cmp(&dist_to_segment(p, y.0, y.1))).map(|x| **x) {
            let mut q = closest_on_segment(p, a, b);
            if settings.grid_snap {
                let g = q.snap(settings.grid_step);
                q = closest_on_segment(g, a, b);
            }
            return (q, SnapKind::OnObject);
        }
    }
    if settings.grid_snap {
        (p.snap(settings.grid_step), SnapKind::Grid)
    } else {
        (p, SnapKind::None)
    }
}

fn shape_hit(s: &Shape, p: Pt, tol: f64) -> bool {
    match s.kind {
        ShapeKind::Circle => (p.dist(s.points[0]) - s.points[0].dist(s.points[1])).abs() <= tol,
        ShapeKind::Line => dist_to_segment(p, s.points[0], s.points[1]) <= tol,
        ShapeKind::Polygon => (0..s.points.len()).any(|i| dist_to_segment(p, s.points[i], s.points[(i + 1) % s.points.len()]) <= tol),
    }
}

fn dim_line(floor: &Floor, id: u64) -> Option<(Pt, Pt)> {
    floor.dims.iter().find(|d| d.id == id && d.c.is_none()).map(|d| {
        let n = (d.b - d.a).norm().perp() * d.offset;
        (d.a + n, d.b + n)
    })
}

/// Noktadaki en üstteki nesne.
pub fn hit_test(floor: &Floor, p: Pt, tol: f64) -> Option<Item> {
    for o in floor.openings.iter().rev() {
        if let Some(w) = floor.wall(o.wall) {
            let (at, distance) = w.project(p);
            if (at - o.offset).abs() <= o.width / 2.0 && distance <= w.thickness / 2.0 + tol {
                return Some(Item::Opening(o.id));
            }
        }
    }
    for d in &floor.dims {
        if let Some(c) = d.c {
            let r = d.offset;
            let (u, v) = ((d.a - c).norm(), (d.b - c).norm());
            let w = (p - c).norm();
            let in_sweep = u.cross(w) * u.cross(v) >= 0.0 && v.cross(w) * v.cross(u) >= 0.0;
            if (p.dist(c) - r).abs() <= tol && in_sweep || dist_to_segment(p, c, c + u * r) <= tol || dist_to_segment(p, c, c + v * r) <= tol {
                return Some(Item::Dim(d.id));
            }
            continue;
        }
        if let Some((a, b)) = dim_line(floor, d.id) {
            if dist_to_segment(p, a, b) <= tol {
                return Some(Item::Dim(d.id));
            }
        }
    }
    if let Some(s) = floor.shapes.iter().rev().find(|s| shape_hit(s, p, tol)) {
        return Some(Item::Shape(s.id));
    }
    // Küçük nesne öncelikli (masadaki sandalye gibi).
    if let Some(f) = floor
        .furniture
        .iter()
        .filter(|f| f.hit(p))
        .min_by(|a, b| (a.w * a.d).total_cmp(&(b.w * b.d)))
    {
        return Some(Item::Furniture(f.id));
    }
    if let Some(w) = floor.walls.iter().rev().find(|w| w.hit(p, tol)) {
        return Some(Item::Wall(w.id));
    }
    floor
        .room_views()
        .iter()
        .find(|v| point_in_polygon(p, &v.face.net))
        .and_then(|v| v.room.map(|r| Item::Room(r.id)))
}

/// Tüm nesneler (Ctrl+A).
pub fn all_items(floor: &Floor) -> Vec<Item> {
    floor
        .walls
        .iter()
        .map(|w| Item::Wall(w.id))
        .chain(floor.openings.iter().map(|o| Item::Opening(o.id)))
        .chain(floor.furniture.iter().map(|f| Item::Furniture(f.id)))
        .chain(floor.shapes.iter().map(|s| Item::Shape(s.id)))
        .chain(floor.dims.iter().map(|d| Item::Dim(d.id)))
        .collect()
}

/// Seçim kutusunun tamamen içinde kalan nesneler.
pub fn items_in_rect(floor: &Floor, a: Pt, b: Pt) -> Vec<Item> {
    let r = Bounds::of(&[a, b]);
    all_items(floor)
        .into_iter()
        .filter(|i| {
            let pts = item_points(floor, *i);
            !pts.is_empty() && pts.iter().all(|p| r.contains(*p))
        })
        .collect()
}

pub fn item_points(floor: &Floor, item: Item) -> Vec<Pt> {
    match item {
        Item::Wall(id) => floor.wall(id).map(|w| w.path()).unwrap_or_default(),
        Item::Opening(id) => floor
            .openings
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| floor.wall(o.wall).map(|w| {
                let (a, b) = o.endpoints(w);
                vec![a, b]
            }))
            .unwrap_or_default(),
        Item::Furniture(id) => floor.furniture.iter().find(|f| f.id == id).map(|f| f.corners().to_vec()).unwrap_or_default(),
        Item::Room(id) => floor
            .room_views()
            .iter()
            .find(|v| v.room.is_some_and(|r| r.id == id))
            .map(|v| v.face.net.clone())
            .unwrap_or_default(),
        Item::Shape(id) => floor.shapes.iter().find(|s| s.id == id).map(|s| {
            if s.kind == ShapeKind::Circle {
                let r = s.points[0].dist(s.points[1]);
                vec![s.points[0] - pt(r, r), s.points[0] + pt(r, r)]
            } else {
                s.points.clone()
            }
        }).unwrap_or_default(),
        Item::Dim(id) => dim_line(floor, id).map(|(a, b)| vec![a, b]).unwrap_or_default(),
    }
}

pub fn selection_center(floor: &Floor, items: &[Item]) -> Pt {
    let pts: Vec<Pt> = items.iter().flat_map(|i| item_points(floor, *i)).collect();
    if pts.is_empty() {
        Pt::default()
    } else {
        Bounds::of(&pts).center()
    }
}

/// Duvar boyu değiştiyse açıklıkların dünya konumunu korur.
pub(crate) fn keep_openings(before: &[Wall], floor: &mut Floor) {
    let walls = floor.walls.clone();
    for o in &mut floor.openings {
        let (Some(old), Some(new)) = (before.iter().find(|w| w.id == o.wall), walls.iter().find(|w| w.id == o.wall)) else { continue };
        if (old.length() - new.length()).abs() > 1.0 {
            let c = o.center(old);
            let t = new.project(c).0;
            let half = o.width / 2.0;
            o.offset = if new.length() > o.width { t.clamp(half, new.length() - half) } else { new.length() / 2.0 };
        }
    }
}

/// Seçili nesneleri taşır. Taşınan duvarlara bağlı duvar uçları birlikte uzar/kısalır;
/// tek duvar taşınırken hareket duvara dik tutulur.
pub fn translate(floor: &mut Floor, items: &[Item], delta: Pt, next_id: &mut dyn FnMut() -> u64) {
    let before = floor.walls.clone();
    let moved: Vec<u64> = items.iter().filter_map(|i| if let Item::Wall(id) = i { Some(*id) } else { None }).collect();
    let mut delta_walls = delta;
    if moved.len() == 1 && items.len() == 1 {
        if let Some(w) = floor.wall(moved[0]).filter(|w| !w.is_curved()) {
            let n = w.dir().perp();
            delta_walls = n * delta.dot(n);
        }
    }
    let mut connectors = Vec::new();
    for w in floor.walls.iter_mut().filter(|w| !moved.contains(&w.id)) {
        let tangents = [w.tangent_at(0.0), w.tangent_at(w.length())];
        for end in 0..2 {
            let p = if end == 0 { w.a } else { w.b };
            let Some(m) = before.iter().find(|m| moved.contains(&m.id) && m.project(p).1 <= if m.is_curved() { 5.0 } else { EPS }) else { continue };
            if tangents[end].cross(m.tangent_at(m.project(p).0)).abs() < 0.05 {
                // Aynı doğrultudaki komşu: odanın açılmaması için bağlantı duvarı ekle.
                if delta_walls.len() > 1.0 {
                    connectors.push((p, p + delta_walls, w.thickness, w.kind));
                }
            } else if end == 0 {
                w.a = w.a + delta_walls;
            } else {
                w.b = w.b + delta_walls;
            }
        }
    }
    for w in floor.walls.iter_mut().filter(|w| moved.contains(&w.id)) {
        w.a = w.a + delta_walls;
        w.b = w.b + delta_walls;
    }
    for (a, b, thickness, kind) in connectors {
        floor.walls.push(Wall::straight(next_id(), a, b, thickness, kind));
    }
    keep_openings(&before, floor);
    for item in items {
        match *item {
            Item::Opening(id) => {
                let target = floor.openings.iter().find(|o| o.id == id).cloned();
                if let Some(o) = target {
                    // Duvarı da seçiliyse zaten birlikte taşındı.
                    if moved.contains(&o.wall) {
                        continue;
                    }
                    if let Some(w) = floor.wall(o.wall) {
                        move_opening(floor, id, o.center(w) + delta);
                    }
                }
            }
            Item::Furniture(id) => {
                if let Some(f) = floor.furniture.iter_mut().find(|f| f.id == id) {
                    f.pos = f.pos + delta;
                }
            }
            Item::Shape(id) => {
                if let Some(s) = floor.shapes.iter_mut().find(|s| s.id == id) {
                    s.points.iter_mut().for_each(|p| *p = *p + delta);
                }
            }
            Item::Dim(id) => {
                if let Some(d) = floor.dims.iter_mut().find(|d| d.id == id) {
                    d.a = d.a + delta;
                    d.b = d.b + delta;
                    d.c = d.c.map(|c| c + delta);
                }
            }
            Item::Wall(_) | Item::Room(_) => {}
        }
    }
}

/// Kapı/pencereyi en yakın duvara sürükler.
pub fn move_opening(floor: &mut Floor, id: u64, target: Pt) -> bool {
    let Some(i) = floor.openings.iter().position(|o| o.id == id) else { return false };
    let width = floor.openings[i].width;
    let Some((wall, offset)) = nearest_wall_offset(floor, target, width, 1500.0) else { return false };
    floor.openings[i].wall = wall;
    floor.openings[i].offset = offset;
    true
}

pub fn nearest_wall_offset(floor: &Floor, p: Pt, width: f64, max_dist: f64) -> Option<(u64, f64)> {
    floor
        .walls
        .iter()
        .filter(|w| w.kind != crate::walls::WallKind::Railing && w.kind != crate::walls::WallKind::Garden && w.length() >= width)
        .map(|w| (w.project(p).1, w))
        .filter(|(d, _)| *d <= max_dist)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, w)| (w.id, crate::doors_windows::offset_for(w, p, width)))
}

/// Seçimi `center` etrafında döndürür.
pub fn rotate(floor: &mut Floor, items: &[Item], center: Pt, deg: f64) {
    let r = |p: Pt| {
        let q = p.rotate_about(center, deg);
        pt((q.x * 1000.0).round() / 1000.0, (q.y * 1000.0).round() / 1000.0)
    };
    for item in items {
        match *item {
            Item::Wall(id) => {
                if let Some(w) = floor.walls.iter_mut().find(|w| w.id == id) {
                    w.a = r(w.a);
                    w.b = r(w.b);
                }
            }
            Item::Furniture(id) => {
                if let Some(f) = floor.furniture.iter_mut().find(|f| f.id == id) {
                    f.pos = r(f.pos);
                    f.rot = (f.rot + deg).rem_euclid(360.0);
                }
            }
            Item::Shape(id) => {
                if let Some(s) = floor.shapes.iter_mut().find(|s| s.id == id) {
                    s.points.iter_mut().for_each(|p| *p = r(*p));
                }
            }
            Item::Dim(id) => {
                if let Some(d) = floor.dims.iter_mut().find(|d| d.id == id) {
                    d.a = r(d.a);
                    d.b = r(d.b);
                    d.c = d.c.map(&r);
                }
            }
            Item::Opening(_) | Item::Room(_) => {}
        }
    }
}

pub fn delete(floor: &mut Floor, items: &[Item]) {
    for item in items {
        match *item {
            Item::Wall(id) => floor.walls.retain(|w| w.id != id),
            Item::Opening(id) => floor.openings.retain(|o| o.id != id),
            Item::Furniture(id) => floor.furniture.retain(|f| f.id != id),
            Item::Room(id) => floor.rooms.retain(|r| r.id != id),
            Item::Shape(id) => floor.shapes.retain(|s| s.id != id),
            Item::Dim(id) => floor.dims.retain(|d| d.id != id),
        }
    }
    floor.prune();
}

/// Seçimin kopyasını `delta` kaydırarak ekler ve yeni seçimi döndürür.
pub fn duplicate(floor: &mut Floor, items: &[Item], delta: Pt, next_id: &mut dyn FnMut() -> u64) -> Vec<Item> {
    let mut out = Vec::new();
    let mut wall_map = std::collections::HashMap::new();
    for item in items {
        match *item {
            Item::Wall(id) => {
                if let Some(mut w) = floor.wall(id).cloned() {
                    w.id = next_id();
                    w.a = w.a + delta;
                    w.b = w.b + delta;
                    wall_map.insert(id, w.id);
                    out.push(Item::Wall(w.id));
                    floor.walls.push(w);
                }
            }
            Item::Furniture(id) => {
                if let Some(mut f) = floor.furniture.iter().find(|f| f.id == id).cloned() {
                    f.id = next_id();
                    f.pos = f.pos + delta;
                    out.push(Item::Furniture(f.id));
                    floor.furniture.push(f);
                }
            }
            Item::Shape(id) => {
                if let Some(mut s) = floor.shapes.iter().find(|s| s.id == id).cloned() {
                    s.id = next_id();
                    s.points.iter_mut().for_each(|p| *p = *p + delta);
                    out.push(Item::Shape(s.id));
                    floor.shapes.push(s);
                }
            }
            Item::Dim(id) => {
                if let Some(mut d) = floor.dims.iter().find(|d| d.id == id).cloned() {
                    d.id = next_id();
                    d.a = d.a + delta;
                    d.b = d.b + delta;
                    d.c = d.c.map(|c| c + delta);
                    out.push(Item::Dim(d.id));
                    floor.dims.push(d);
                }
            }
            Item::Opening(_) | Item::Room(_) => {}
        }
    }
    // Kopyalanan duvarların açıklıkları ve tek başına kopyalanan açıklıklar.
    let openings: Vec<Opening> = floor.openings.clone();
    for o in openings {
        let selected = items.contains(&Item::Opening(o.id));
        if let Some(new_wall) = wall_map.get(&o.wall) {
            let mut c = o.clone();
            c.id = next_id();
            c.wall = *new_wall;
            out.push(Item::Opening(c.id));
            floor.openings.push(c);
        } else if selected {
            let Some(w) = floor.wall(o.wall) else { continue };
            // Aynı duvarda yanına kopyala; sığmazsa sola dene.
            for off in [o.offset + o.width + 200.0, o.offset - o.width - 200.0] {
                let mut c = o.clone();
                c.offset = off;
                if crate::doors_windows::placement_error(&Opening { id: 0, ..c.clone() }, w, &floor.walls, &floor.openings).is_none() {
                    c.id = next_id();
                    out.push(Item::Opening(c.id));
                    floor.openings.push(c);
                    break;
                }
            }
        }
    }
    out
}

fn cut_params(floor: &Floor, a: Pt, b: Pt, skip: Item) -> Vec<f64> {
    let mut ts: Vec<f64> = segments(floor, &[skip])
        .iter()
        .filter_map(|(c, d)| segment_intersection(a, b, *c, *d))
        .map(|p| project_t(p, a, b))
        .filter(|t| *t > 1e-3 && *t < 1.0 - 1e-3)
        .collect();
    ts.sort_by(f64::total_cmp);
    ts.dedup_by(|x, y| (*x - *y).abs() < 1e-3);
    ts
}

fn split_range(floor: &Floor, a: Pt, b: Pt, click: Pt, skip: Item) -> Option<(f64, f64)> {
    let ts = cut_params(floor, a, b, skip);
    if ts.is_empty() {
        return None;
    }
    let t = project_t(click, a, b).clamp(0.0, 1.0);
    let lo = ts.iter().copied().filter(|x| *x <= t).fold(0.0, f64::max);
    let hi = ts.iter().copied().filter(|x| *x > t).fold(1.0, f64::min);
    Some((lo, hi))
}

/// Kesme: tıklanan parçayı en yakın kesişimler arasında siler.
pub fn trim(floor: &mut Floor, item: Item, click: Pt, next_id: &mut dyn FnMut() -> u64) -> Result<(), String> {
    const NO_CUT: &str = "Bu nesneyi kesen başka bir çizgi yok.";
    match item {
        Item::Wall(id) => {
            let w = floor.wall(id).cloned().ok_or("Duvar bulunamadı.")?;
            let len = w.length();
            let others = segments(floor, &[item]);
            let mut ts: Vec<f64> = w
                .segments()
                .iter()
                .flat_map(|(a, b)| others.iter().filter_map(|(c, d)| segment_intersection(*a, *b, *c, *d)))
                .map(|p| w.project(p).0 / len)
                .filter(|t| *t > 1e-3 && *t < 1.0 - 1e-3)
                .collect();
            if ts.is_empty() {
                return Err(NO_CUT.into());
            }
            ts.sort_by(f64::total_cmp);
            let t = w.project(click).0 / len;
            let lo = ts.iter().copied().filter(|x| *x <= t).fold(0.0, f64::max);
            let hi = ts.iter().copied().filter(|x| *x > t).fold(1.0, f64::min);
            let openings: Vec<Opening> = floor.openings.iter().filter(|o| o.wall == id).cloned().collect();
            floor.walls.retain(|x| x.id != id);
            floor.openings.retain(|o| o.wall != id);
            for (s, e) in [(0.0, lo), (hi, 1.0)] {
                if (e - s) * len < 50.0 {
                    continue;
                }
                let bulge = if w.is_curved() { (w.bulge.atan() * (e - s)).tan() } else { 0.0 };
                let piece = Wall { id: next_id(), a: w.point_at(s * len), b: w.point_at(e * len), bulge, ..w.clone() };
                for o in openings.iter().filter(|o| o.offset - o.width / 2.0 >= s * len - 1.0 && o.offset + o.width / 2.0 <= e * len + 1.0) {
                    let mut o = o.clone();
                    o.wall = piece.id;
                    o.offset -= s * len;
                    floor.openings.push(o);
                }
                floor.walls.push(piece);
            }
            Ok(())
        }
        Item::Shape(id) => {
            let s = floor.shapes.iter().find(|s| s.id == id && s.kind == ShapeKind::Line).cloned().ok_or("Yalnızca çizgiler ve duvarlar kesilebilir.")?;
            let (a, b) = (s.points[0], s.points[1]);
            let (lo, hi) = split_range(floor, a, b, click, item).ok_or(NO_CUT)?;
            floor.shapes.retain(|x| x.id != id);
            for (p, q) in [(0.0, lo), (hi, 1.0)] {
                if (q - p) * a.dist(b) >= 10.0 {
                    floor.shapes.push(Shape { id: next_id(), kind: ShapeKind::Line, points: vec![a.lerp(b, p), a.lerp(b, q)] });
                }
            }
            Ok(())
        }
        _ => Err("Yalnızca çizgiler ve duvarlar kesilebilir.".into()),
    }
}

/// Uzatma: tıklamaya yakın ucu, doğrultusundaki ilk nesneye kadar uzatır.
pub fn extend(floor: &mut Floor, item: Item, click: Pt) -> Result<(), String> {
    if matches!(item, Item::Wall(id) if floor.wall(id).is_some_and(|w| w.is_curved())) {
        return Err("Yay duvar uzatılamaz; seçip uç noktasını sürükleyin.".into());
    }
    let (a, b) = match item {
        Item::Wall(id) => floor.wall(id).map(|w| (w.a, w.b)),
        Item::Shape(id) => floor.shapes.iter().find(|s| s.id == id && s.kind == ShapeKind::Line).map(|s| (s.points[0], s.points[1])),
        _ => None,
    }
    .ok_or("Yalnızca çizgiler ve duvarlar uzatılabilir.")?;
    let end_b = click.dist(b) < click.dist(a);
    let (from, to) = if end_b { (a, b) } else { (b, a) };
    let len = from.dist(to).max(1.0);
    let best = segments(floor, &[item])
        .iter()
        .filter_map(|(c, d)| {
            let (p, t, u) = line_intersection(from, to, *c, *d)?;
            let tol = EPS / c.dist(*d).max(1.0);
            (t > 1.0 + EPS / len && u >= -tol && u <= 1.0 + tol).then_some((t, p))
        })
        .min_by(|x, y| x.0.total_cmp(&y.0))
        .ok_or("Uzatma doğrultusunda hedef nesne yok.")?;
    let before = floor.walls.clone();
    match item {
        Item::Wall(id) => {
            if let Some(w) = floor.walls.iter_mut().find(|w| w.id == id) {
                if end_b {
                    w.b = best.1
                } else {
                    w.a = best.1
                }
            }
        }
        Item::Shape(id) => {
            if let Some(s) = floor.shapes.iter_mut().find(|s| s.id == id) {
                s.points[usize::from(end_b)] = best.1;
            }
        }
        _ => {}
    }
    keep_openings(&before, floor);
    Ok(())
}

/// Duvar ucunu yeni konuma sürükler; aynı köşedeki diğer duvar uçları birlikte gelir.
pub fn move_endpoint(floor: &mut Floor, from: Pt, to: Pt) {
    let before = floor.walls.clone();
    for w in &mut floor.walls {
        if w.a.dist(from) <= EPS {
            w.a = to;
        }
        if w.b.dist(from) <= EPS {
            w.b = to;
        }
    }
    keep_openings(&before, floor);
}

/// Duvar boyunu, `a` ucu sabit kalacak şekilde ayarlar.
pub fn set_wall_length(floor: &mut Floor, id: u64, length: f64) {
    if let Some(w) = floor.wall(id).cloned() {
        if length >= 100.0 {
            // Yayda kavis oranı korunur; kiriş boyla orantılı değişir.
            let chord = w.a.dist(w.b) * length / w.length().max(1.0);
            move_endpoint(floor, w.b, w.a + w.dir() * chord);
        }
    }
}

/// Geometri değişikliğinden sonra oda etiketlerini yeni yüzlere oturtur:
/// taşınan odalar etiketini korur, yeni kapalı alanlara ad verilir, kaybolanlar silinir.
pub fn sync_rooms(project: &mut Project, floor_index: usize, before: &Floor) {
    let old: Vec<(u64, Vec<Pt>)> = before.room_views().iter().filter_map(|v| v.room.map(|r| (r.id, v.face.net.clone()))).collect();
    let Some(floor) = project.floors.get(floor_index) else { return };
    let faces: Vec<_> = crate::walls::detect_faces(&floor.walls);
    // (ortak örnek sayısı, etiket, yüz)
    let mut pairs = Vec::new();
    for (id, poly) in &old {
        let bb = Bounds::of(poly);
        let samples: Vec<Pt> = (0..400)
            .map(|i| pt(bb.min.x + bb.width() * ((i % 20) as f64 + 0.5) / 20.0, bb.min.y + bb.height() * ((i / 20) as f64 + 0.5) / 20.0))
            .filter(|p| point_in_polygon(*p, poly))
            .collect();
        for (f, face) in faces.iter().enumerate() {
            let n = samples.iter().filter(|p| point_in_polygon(**p, &face.net)).count();
            if n > 0 {
                pairs.push((n, *id, f));
            }
        }
    }
    pairs.sort_by(|a, b| b.0.cmp(&a.0));
    let mut face_taken = vec![false; faces.len()];
    let mut assigned = std::collections::HashMap::new();
    for (_, id, f) in &pairs {
        if !face_taken[*f] && !assigned.contains_key(id) {
            face_taken[*f] = true;
            assigned.insert(*id, *f);
        }
    }
    let mut new_rooms = Vec::new();
    let mut counter = floor.rooms.len();
    for (f, face) in faces.iter().enumerate() {
        if !face_taken[f] && area(&face.net) > 800_000.0 && !floor.rooms.iter().any(|r| point_in_polygon(r.seed, &face.axis) && !assigned.contains_key(&r.id)) {
            counter += 1;
            new_rooms.push((format!("Oda {counter}"), label_point(&face.net)));
        }
    }
    let ids: Vec<u64> = new_rooms.iter().map(|_| project.new_id()).collect();
    let floor = &mut project.floors[floor_index];
    floor.rooms.retain_mut(|r| {
        if let Some(f) = assigned.get(&r.id) {
            r.seed = label_point(&faces[*f].net);
            true
        } else if old.iter().any(|o| o.0 == r.id) {
            // Yüzü başka odayla birleşti.
            !faces.iter().enumerate().any(|(f, face)| face_taken[f] && point_in_polygon(r.seed, &face.axis))
        } else {
            true
        }
    });
    for ((name, seed), id) in new_rooms.into_iter().zip(ids) {
        floor.rooms.push(Room::new(id, name, RoomKind::Other, seed));
    }
}

/// Katı düşey eksende (x = `axis`) aynalar.
pub fn mirror_floor(floor: &mut Floor, axis: f64) {
    let m = |p: Pt| pt(2.0 * axis - p.x, p.y);
    for w in &mut floor.walls {
        w.a = m(w.a);
        w.b = m(w.b);
        w.bulge = -w.bulge;
        // Yansımada duvarın iki yüzü yer değiştirir.
        std::mem::swap(&mut w.look_a, &mut w.look_b);
    }
    for o in &mut floor.openings {
        // Ayna görüntüsünde duvar normali ters yüze bakar.
        o.flip_swing = !o.flip_swing;
    }
    floor.rooms.iter_mut().for_each(|r| r.seed = m(r.seed));
    for f in &mut floor.furniture {
        f.pos = m(f.pos);
        f.rot = (-f.rot).rem_euclid(360.0);
    }
    for s in &mut floor.shapes {
        s.points.iter_mut().for_each(|p| *p = m(*p));
    }
    for d in &mut floor.dims {
        d.a = m(d.a);
        d.b = m(d.b);
        d.c = d.c.map(&m);
        if d.c.is_none() {
            d.offset = -d.offset;
        }
    }
}

/// Koordinat girişi (CAD kuralı: y yukarı). Biçimler:
/// `x;y` mutlak, `@dx;dy` göreli, `@boy<açı` kutupsal, `boy` imleç yönünde uzunluk.
/// Ondalık ayırıcı nokta veya virgül olabilir.
pub fn parse_coord(text: &str, unit: crate::project::Unit, base: Option<Pt>, cursor: Pt) -> Result<Pt, String> {
    const HELP: &str = "Biçim: x;y  |  @dx;dy  |  @boy<açı  |  boy";
    let num = |s: &str| s.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite() && v.abs() < 1e7).ok_or_else(|| HELP.to_string());
    let t = text.trim();
    let relative = t.starts_with('@');
    let t = t.trim_start_matches('@');
    let origin = if relative { base.ok_or("Göreli giriş için önce bir başlangıç noktası seçin.")? } else { Pt::default() };
    if let Some((l, a)) = t.split_once('<') {
        let origin = base.unwrap_or(origin);
        let (s, c) = num(a)?.to_radians().sin_cos();
        let l = unit.to_mm(num(l)?);
        Ok(origin + pt(c * l, -s * l))
    } else if let Some((x, y)) = t.split_once(';') {
        Ok(origin + pt(unit.to_mm(num(x)?), -unit.to_mm(num(y)?)))
    } else {
        let base = base.ok_or("Uzunluk girişi için önce bir başlangıç noktası seçin.")?;
        let dir = if cursor.dist(base) < 1.0 { pt(1.0, 0.0) } else { (cursor - base).norm() };
        Ok(base + dir * unit.to_mm(num(t)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doors_windows::OpeningKind;
    use crate::walls::{WallKind, detect_faces};

    fn box_project() -> Project {
        let mut p = Project::default();
        let pts = [pt(0.0, 0.0), pt(6000.0, 0.0), pt(6000.0, 4000.0), pt(0.0, 4000.0)];
        for i in 0..4 {
            let id = p.new_id();
            p.floors[0].walls.push(Wall { id, a: pts[i], b: pts[(i + 1) % 4], thickness: 200.0, kind: WallKind::Exterior, bulge: 0.0, look_a: None, look_b: None });
        }
        p
    }

    #[test]
    fn duvar_tasinca_bagli_duvarlar_uzar_ve_oda_etiketi_korunur() {
        let mut p = box_project();
        let empty = p.floors[0].clone();
        let empty = Floor { walls: vec![], ..empty };
        sync_rooms(&mut p, 0, &empty);
        assert_eq!(p.floors[0].rooms.len(), 1);
        let right = p.floors[0].walls[1].id;
        let oid = p.new_id();
        let top = p.floors[0].walls[0].id;
        p.floors[0].openings.push(Opening::new(oid, top, 3000.0, OpeningKind::Window));
        let before = p.floors[0].clone();
        translate(&mut p.floors[0], &[Item::Wall(right)], pt(1000.0, 500.0), &mut || 999);
        sync_rooms(&mut p, 0, &before);
        let f = &p.floors[0];
        assert_eq!(f.walls[0].b, pt(7000.0, 0.0));
        assert_eq!(f.walls[2].a, pt(7000.0, 4000.0));
        assert_eq!(f.rooms.len(), 1);
        assert_eq!(f.openings[0].center(&f.walls[0]), pt(3000.0, 0.0));
        assert!((area(&detect_faces(&f.walls)[0].net) - 6800.0 * 3800.0).abs() < 1.0);
    }

    #[test]
    fn bolme_duvari_yeni_oda_olusturur_silince_birlesir() {
        let mut p = box_project();
        let start = Floor::default();
        sync_rooms(&mut p, 0, &start);
        let before = p.floors[0].clone();
        let id = p.new_id();
        p.floors[0].walls.push(Wall { id, a: pt(2000.0, 0.0), b: pt(2000.0, 4000.0), thickness: 100.0, kind: WallKind::Interior, bulge: 0.0, look_a: None, look_b: None });
        sync_rooms(&mut p, 0, &before);
        assert_eq!(p.floors[0].rooms.len(), 2);
        let before = p.floors[0].clone();
        delete(&mut p.floors[0], &[Item::Wall(id)]);
        sync_rooms(&mut p, 0, &before);
        assert_eq!(p.floors[0].rooms.len(), 1);
        assert_eq!(p.floors[0].room_views().len(), 1);
    }

    #[test]
    fn kesme_uzatma_kopyalama() {
        let mut p = box_project();
        let mut n = 100;
        let mut id = || {
            n += 1;
            n
        };
        let f = &mut p.floors[0];
        f.shapes.push(Shape { id: 50, kind: ShapeKind::Line, points: vec![pt(1000.0, 1000.0), pt(2000.0, 1000.0)] });
        extend(f, Item::Shape(50), pt(1900.0, 1000.0)).unwrap();
        assert_eq!(f.shapes[0].points[1], pt(6000.0, 1000.0));
        f.shapes.push(Shape { id: 51, kind: ShapeKind::Line, points: vec![pt(3000.0, 500.0), pt(3000.0, 1500.0)] });
        trim(f, Item::Shape(50), pt(5000.0, 1000.0), &mut id).unwrap();
        assert!(f.shapes.iter().any(|s| s.points == vec![pt(1000.0, 1000.0), pt(3000.0, 1000.0)]));
        let copies = duplicate(f, &[Item::Shape(51)], pt(100.0, 0.0), &mut id);
        assert_eq!(copies.len(), 1);
        rotate(f, &copies, pt(3100.0, 1000.0), 90.0);
        let s = f.shapes.last().unwrap();
        assert!((s.points[0].y - 1000.0).abs() < 1.0);
    }

    #[test]
    fn koordinat_girisi_ve_birimler() {
        use crate::project::Unit;
        let base = Some(pt(1000.0, 1000.0));
        assert_eq!(parse_coord("2;3", Unit::M, None, pt(0.0, 0.0)).unwrap(), pt(2000.0, -3000.0));
        assert_eq!(parse_coord("@50;0", Unit::Cm, base, pt(0.0, 0.0)).unwrap(), pt(1500.0, 1000.0));
        assert_eq!(parse_coord("2,5", Unit::M, base, pt(9000.0, 1000.0)).unwrap(), pt(3500.0, 1000.0));
        let p = parse_coord("@1000<90", Unit::Mm, base, pt(0.0, 0.0)).unwrap();
        assert!(p.dist(pt(1000.0, 0.0)) < 1e-6);
        assert!(parse_coord("abc", Unit::M, base, pt(0.0, 0.0)).is_err());
    }

    #[test]
    fn aynalama_alanlari_korur() {
        let mut p = box_project();
        let oid = p.new_id();
        let top = p.floors[0].walls[0].id;
        p.floors[0].openings.push(Opening::new(oid, top, 1000.0, OpeningKind::SingleDoor));
        let leaf = |f: &Floor| f.openings[0].leaves(&f.walls[0])[0];
        let before = leaf(&p.floors[0]);
        mirror_floor(&mut p.floors[0], 3000.0);
        let after = leaf(&p.floors[0]);
        assert!(after.0.dist(pt(6000.0 - before.0.x, before.0.y)) < 1e-6);
        assert!(after.2.dist(pt(6000.0 - before.2.x, before.2.y)) < 1e-6);
        assert_eq!(area(&detect_faces(&p.floors[0].walls)[0].net), 5800.0 * 3800.0);
    }

    #[test]
    fn yakalama_uc_nokta_ve_izgara() {
        let p = box_project();
        let s = Settings::default();
        assert_eq!(snap(&p.floors[0], pt(40.0, 30.0), &s, 100.0, &[]), (pt(0.0, 0.0), SnapKind::Endpoint));
        assert_eq!(snap(&p.floors[0], pt(1234.0, 1767.0), &s, 100.0, &[]), (pt(1200.0, 1800.0), SnapKind::Grid));
    }
}
