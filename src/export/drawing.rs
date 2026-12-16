//! Ortak çizim listesi. Koordinatlar mm; çizgi kalınlığı ve yazı boyu **kâğıt mm**'sidir.
//! Ekran, SVG, DXF, PNG/JPG ve PDF aynı listeyi kullanır.

use crate::doors_windows::{Opening, OpeningKind};
use crate::furniture::{FurnitureKind, Glyph};
use crate::geometry::*;
use crate::project::{fmt_m2, Floor, ShapeKind, Unit};
use crate::walls::{joined_polygon, Wall, WallKind};

pub type Rgb = [u8; 3];
pub const INK: Rgb = [33, 41, 52];
pub const WALL: Rgb = [52, 61, 74];
pub const FURN: Rgb = [112, 122, 134];
pub const DIM: Rgb = [36, 99, 160];
pub const WHITE: Rgb = [255, 255, 255];
pub const GLASS: Rgb = [40, 130, 190];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Room,
    Wall,
    Door,
    Window,
    Furniture,
    Shape,
    Dimension,
    Text,
    Frame,
}

impl Layer {
    pub const ALL: [Layer; 9] = [Self::Room, Self::Wall, Self::Door, Self::Window, Self::Furniture, Self::Shape, Self::Dimension, Self::Text, Self::Frame];
    pub fn name(self) -> &'static str {
        match self {
            Self::Room => "ODA",
            Self::Wall => "DUVAR",
            Self::Door => "KAPI",
            Self::Window => "PENCERE",
            Self::Furniture => "MOBILYA",
            Self::Shape => "CIZIM",
            Self::Dimension => "OLCU",
            Self::Text => "YAZI",
            Self::Frame => "PAFTA",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug)]
pub enum Prim {
    Poly { pts: Vec<Pt>, closed: bool, fill: Option<Rgb>, stroke: Option<(Rgb, f64)>, layer: Layer },
    Circle { c: Pt, r: f64, fill: Option<Rgb>, stroke: Option<(Rgb, f64)>, layer: Layer },
    /// `pos` metnin dikey ortası; `angle` derece (saat yönü).
    Text { pos: Pt, text: String, size: f64, color: Rgb, align: Align, angle: f64, layer: Layer },
}

impl Prim {
    pub fn line(a: Pt, b: Pt, color: Rgb, width: f64, layer: Layer) -> Prim {
        Prim::Poly { pts: vec![a, b], closed: false, fill: None, stroke: Some((color, width)), layer }
    }
    pub fn text(pos: Pt, text: impl Into<String>, size: f64, color: Rgb, align: Align, layer: Layer) -> Prim {
        Prim::Text { pos, text: text.into(), size, color, align, angle: 0.0, layer }
    }
    /// Koordinatları ölçekleyip öteler (dünya → kâğıt).
    pub fn map(&self, scale: f64, offset: Pt) -> Prim {
        let f = |p: Pt| p * scale + offset;
        match self.clone() {
            Prim::Poly { pts, closed, fill, stroke, layer } => Prim::Poly { pts: pts.into_iter().map(f).collect(), closed, fill, stroke, layer },
            Prim::Circle { c, r, fill, stroke, layer } => Prim::Circle { c: f(c), r: r * scale, fill, stroke, layer },
            Prim::Text { pos, text, size, color, align, angle, layer } => Prim::Text { pos: f(pos), text, size, color, align, angle, layer },
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DrawOptions {
    pub furniture: bool,
    pub labels: bool,
    pub room_fill: bool,
    /// Dış ölçü zinciri.
    pub auto_dims: bool,
    pub user_dims: bool,
    pub opening_codes: bool,
    pub unit: Unit,
}

impl Default for DrawOptions {
    fn default() -> Self {
        Self { furniture: true, labels: true, room_fill: true, auto_dims: true, user_dims: true, opening_codes: false, unit: Unit::M }
    }
}

fn light(c: Rgb) -> Rgb {
    c.map(|v| (v as f32 * 0.35 + 255.0 * 0.65) as u8)
}

fn dim_text(unit: Unit, mm: f64) -> String {
    match unit {
        Unit::Mm => format!("{mm:.0}"),
        Unit::Cm => format!("{:.0}", mm / 10.0),
        Unit::M => format!("{:.2}", mm / 1000.0),
    }
}

/// Ölçü çizgisi: uzatma çizgileri, eğik çentikler ve değer.
pub fn dimension(a: Pt, b: Pt, offset: f64, unit: Unit, out: &mut Vec<Prim>) {
    let dir = (b - a).norm();
    let n = dir.perp();
    let (p, q) = (a + n * offset, b + n * offset);
    let over = n * if offset >= 0.0 { 120.0 } else { -120.0 };
    out.push(Prim::line(a + over * 0.8, p + over, DIM, 0.13, Layer::Dimension));
    out.push(Prim::line(b + over * 0.8, q + over, DIM, 0.13, Layer::Dimension));
    out.push(Prim::line(p, q, DIM, 0.18, Layer::Dimension));
    let tick = (dir + n).norm() * 90.0;
    for c in [p, q] {
        out.push(Prim::line(c - tick, c + tick, DIM, 0.35, Layer::Dimension));
    }
    let mut angle = dir.y.atan2(dir.x).to_degrees();
    if angle > 90.0 + 1e-6 {
        angle -= 180.0;
    } else if angle <= -90.0 + 1e-6 {
        angle += 180.0;
    }
    // Yazı çizginin "üstünde" dursun.
    let up = pt(angle.to_radians().sin(), -angle.to_radians().cos());
    out.push(Prim::Text { pos: p.lerp(q, 0.5) + up * 190.0, text: dim_text(unit, a.dist(b)), size: 2.4, color: DIM, align: Align::Center, angle, layer: Layer::Dimension });
}

fn path(pts: Vec<Pt>, color: Rgb, width: f64, layer: Layer) -> Prim {
    Prim::Poly { pts, closed: false, fill: None, stroke: Some((color, width)), layer }
}

fn opening_prims(o: &Opening, w: &Wall, out: &mut Vec<Prim>) {
    let (from, to, mid) = (o.offset - o.width / 2.0, o.offset + o.width / 2.0, o.offset);
    let (a, b) = o.endpoints(w);
    let half = w.thickness / 2.0;
    let layer = if o.kind.is_window() { Layer::Window } else { Layer::Door };
    // Duvarda boşluk (yay duvarda kavisi izler).
    out.push(Prim::Poly { pts: w.band(from, to, half * 1.04), closed: true, fill: Some(WHITE), stroke: None, layer });
    for s in [from, to] {
        let n = w.tangent_at(s).perp() * half;
        let p = w.point_at(s);
        out.push(Prim::line(p + n, p - n, INK, 0.35, layer));
    }
    if o.kind.is_window() {
        for k in [1.0, -1.0] {
            out.push(path(w.offset_path(from, to, half * k), INK, 0.18, layer));
        }
        match o.kind {
            OpeningKind::SlidingWindow => {
                out.push(path(w.offset_path(from, mid + 100.0, half * 0.25), GLASS, 0.35, layer));
                out.push(path(w.offset_path(mid - 100.0, to, -half * 0.25), GLASS, 0.35, layer));
            }
            _ => out.push(path(w.offset_path(from, to, 0.0), GLASS, 0.35, layer)),
        }
        return;
    }
    let d = w.tangent_at(mid);
    let n = d.perp() * half;
    match o.kind {
        OpeningKind::SlidingDoor => {
            let m = a.lerp(b, 0.5);
            let side = if o.flip_swing { -0.45 } else { 0.45 };
            out.push(Prim::line(a + n * side, m + d * 80.0 + n * side, INK, 0.5, layer));
            out.push(Prim::line(m - d * 80.0 - n * side, b - n * side, INK, 0.5, layer));
        }
        OpeningKind::Passage => {
            for k in [1.0, -1.0] {
                out.push(path(w.offset_path(from, to, half * k), FURN, 0.13, layer));
            }
        }
        _ => {
            for (hinge, closed, open) in o.leaves(w) {
                out.push(Prim::line(hinge, open, INK, 0.45, layer));
                let r = hinge.dist(closed);
                let va = (closed - hinge).norm();
                let vb = (open - hinge).norm();
                let arc: Vec<Pt> = (0..=12)
                    .map(|i| {
                        let t = i as f64 / 12.0 * std::f64::consts::FRAC_PI_2;
                        hinge + va * (r * t.cos()) + vb * (r * t.sin())
                    })
                    .collect();
                out.push(Prim::Poly { pts: arc, closed: false, fill: None, stroke: Some((FURN, 0.13)), layer });
            }
        }
    }
}

/// Kat planının tamamı (dünya koordinatında).
pub fn plan(floor: &Floor, textures: &[crate::finish::CustomTexture], opt: &DrawOptions) -> Vec<Prim> {
    let mut out = Vec::new();
    let views = floor.room_views();
    if opt.room_fill {
        for v in &views {
            let color = v.room.map_or([236, 236, 236], |r| light(crate::finish::flat_color(&r.floor_finish(), textures)));
            out.push(Prim::Poly { pts: v.face.net.clone(), closed: true, fill: Some(color), stroke: None, layer: Layer::Room });
        }
    }
    if opt.furniture {
        for f in &floor.furniture {
            for g in f.glyphs() {
                out.push(match g {
                    Glyph::Poly(p, fill) => Prim::Poly {
                        pts: p.into_iter().map(|p| f.world(p)).collect(),
                        closed: true,
                        fill: fill.then_some(if f.kind == FurnitureKind::Column { [120, 120, 126] } else { [252, 252, 252] }),
                        stroke: Some((FURN, 0.18)),
                        layer: Layer::Furniture,
                    },
                    Glyph::Line(a, b) => Prim::line(f.world(a), f.world(b), FURN, 0.13, Layer::Furniture),
                    Glyph::Circle(c, r) => Prim::Circle { c: f.world(c), r, fill: None, stroke: Some((FURN, 0.13)), layer: Layer::Furniture },
                });
            }
        }
    }
    let mut ordered: Vec<&Wall> = floor.walls.iter().collect();
    ordered.sort_by_key(|w| match w.kind {
        WallKind::Railing => 0,
        WallKind::Interior => 1,
        WallKind::Exterior => 2,
    });
    for w in ordered {
        let poly = joined_polygon(&floor.walls, w);
        if w.kind == WallKind::Railing {
            out.push(Prim::Poly { pts: poly, closed: true, fill: Some(WHITE), stroke: Some((WALL, 0.25)), layer: Layer::Wall });
        } else {
            let fill = if w.kind == WallKind::Exterior { WALL } else { [92, 101, 114] };
            out.push(Prim::Poly { pts: poly, closed: true, fill: Some(fill), stroke: None, layer: Layer::Wall });
        }
    }
    for o in &floor.openings {
        if let Some(w) = floor.wall(o.wall) {
            opening_prims(o, w, &mut out);
        }
    }
    for s in &floor.shapes {
        out.push(match s.kind {
            ShapeKind::Circle => Prim::Circle { c: s.points[0], r: s.points[0].dist(s.points[1]), fill: None, stroke: Some((INK, 0.25)), layer: Layer::Shape },
            _ => Prim::Poly { pts: s.points.clone(), closed: s.kind == ShapeKind::Polygon, fill: None, stroke: Some((INK, 0.25)), layer: Layer::Shape },
        });
    }
    if opt.labels {
        for v in &views {
            let Some(room) = v.room else { continue };
            let p = label_point(&v.face.net);
            let bb = Bounds::of(&v.face.net);
            let narrow = bb.width().min(bb.height()) < 1500.0;
            let angle = if narrow && bb.height() > bb.width() * 1.4 { -90.0 } else { 0.0 };
            let size = if narrow { 2.0 } else { 2.8 };
            let step = if angle == 0.0 { pt(0.0, 1.0) } else { pt(1.0, 0.0) };
            out.push(Prim::Text { pos: p - step * (size * 62.0), text: room.name.clone(), size, color: INK, align: Align::Center, angle, layer: Layer::Text });
            out.push(Prim::Text { pos: p + step * (size * 75.0), text: fmt_m2(v.area()), size: size * 0.82, color: FURN, align: Align::Center, angle, layer: Layer::Text });
        }
    }
    if opt.opening_codes {
        let (mut k, mut p) = (0, 0);
        for o in floor.openings.iter().filter(|o| o.kind != OpeningKind::Passage) {
            let code = if o.kind.is_window() {
                p += 1;
                format!("P{p:02}")
            } else {
                k += 1;
                format!("K{k:02}")
            };
            if let Some(w) = floor.wall(o.wall) {
                out.push(Prim::text(o.center(w) + w.tangent_at(o.offset).perp() * (w.thickness / 2.0 + 180.0), code, 2.0, DIM, Align::Center, Layer::Text));
            }
        }
    }
    if opt.user_dims {
        for d in &floor.dims {
            dimension(d.a, d.b, d.offset, opt.unit, &mut out);
        }
    }
    if opt.auto_dims {
        auto_dimensions(floor, opt.unit, &mut out);
    }
    out
}

/// Üst ve sol cephede zincir ölçü ile toplam ölçü.
/// Çok bloklu planda her blok ayrı ölçülendirilir.
fn auto_dimensions(floor: &Floor, unit: Unit, out: &mut Vec<Prim>) {
    let mut boxes = std::collections::BTreeMap::<u32, Bounds>::new();
    for v in floor.room_views() {
        if let Some(r) = v.room.filter(|r| r.block > 0) {
            let b = boxes.entry(r.block).or_insert_with(Bounds::empty);
            v.face.axis.iter().for_each(|p| b.add(*p));
        }
    }
    if boxes.is_empty() {
        return dimension_building(floor, unit, out);
    }
    for b in boxes.values() {
        let mut part = floor.clone();
        part.walls.retain(|w| {
            let m = (w.a + w.b) * 0.5;
            m.x >= b.min.x - 10.0 && m.x <= b.max.x + 10.0 && m.y >= b.min.y - 10.0 && m.y <= b.max.y + 10.0
        });
        dimension_building(&part, unit, out);
    }
}

fn dimension_building(floor: &Floor, unit: Unit, out: &mut Vec<Prim>) {
    let mut bb = Bounds::empty();
    let walls: Vec<&Wall> = floor.walls.iter().filter(|w| w.kind == WallKind::Exterior).collect();
    let points: Vec<Pt> = walls.iter().flat_map(|w| w.path()).collect();
    points.iter().for_each(|p| bb.add(*p));
    if !bb.is_valid() {
        return;
    }
    let mut all = Bounds::empty();
    floor.walls.iter().for_each(|w| w.path().into_iter().for_each(|p| all.add(p)));
    for horizontal in [true, false] {
        let key = |p: Pt| if horizontal { p.x } else { p.y };
        let across = |p: Pt| if horizontal { p.y } else { p.x };
        let edge = points.iter().map(|p| across(*p)).fold(f64::MAX, f64::min);
        let (lo, hi) = if horizontal { (bb.min.x, bb.max.x) } else { (bb.min.y, bb.max.y) };
        // Bu cepheye değen tüm duvar uçları (bölme duvarları dahil).
        let mut marks: Vec<f64> = floor
            .walls
            .iter()
            .filter(|w| w.kind != WallKind::Railing)
            .flat_map(|w| [w.a, w.b])
            .filter(|p| across(*p) - edge < 5.0)
            .map(key)
            .chain([lo, hi])
            .collect();
        marks.sort_by(f64::total_cmp);
        marks.dedup_by(|a, b| (*a - *b).abs() < 300.0);
        if marks.len() < 2 {
            continue;
        }
        let at = |v: f64| if horizontal { pt(v, all.min.y) } else { pt(all.min.x, v) };
        // perp(+x) = +y olduğundan üste taşımak negatif, sola taşımak pozitif ofset ister.
        let sign = if horizontal { -1.0 } else { 1.0 };
        if marks.len() > 2 {
            for m in marks.windows(2) {
                dimension(at(m[0]), at(m[1]), sign * 700.0, unit, out);
            }
        }
        dimension(at(marks[0]), at(marks[marks.len() - 1]), sign * 1300.0, unit, out);
    }
}

/// Çizimin sınırları (yazılar için küçük pay ile).
pub fn bounds(prims: &[Prim]) -> Bounds {
    let mut b = Bounds::empty();
    for p in prims {
        match p {
            Prim::Poly { pts, .. } => pts.iter().for_each(|p| b.add(*p)),
            Prim::Circle { c, r, .. } => {
                b.add(*c - pt(*r, *r));
                b.add(*c + pt(*r, *r));
            }
            Prim::Text { pos, .. } => b.add(*pos),
        }
    }
    b
}
