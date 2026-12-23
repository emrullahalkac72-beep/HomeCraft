//! Plan çizimi şekil işlemleri: birleştir/çıkar/kesiştir, yuvarlat, pah, köşe tamamla,
//! parçala ve kapat (Yayıncı: Emrullah ALKAÇ).

use crate::edit::{keep_openings, Item};
use crate::geometry::*;
use crate::project::{Floor, Shape, ShapeKind};
use crate::walls::{bulge_through, Wall};
use std::f64::consts::PI;

/// Çemberin çokgene çevrilmesinde kullanılan kenar sayısı.
const CIRCLE_SEGS: usize = 72;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoolKind {
    Union,
    Subtract,
    Intersect,
}

impl BoolKind {
    pub fn label(self) -> &'static str {
        match self {
            BoolKind::Union => "Birleştir",
            BoolKind::Subtract => "Çıkar",
            BoolKind::Intersect => "Kesiştir",
        }
    }
}

/// Köşe biçimi.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Corner {
    /// İki çizgiyi kesişimde tamamlar.
    Sharp,
    /// Yarıçaplı yuvarlak köşe.
    Fillet(f64),
    /// Köşeden verilen uzaklıkta pah.
    Chamfer(f64),
}

/// Kapalı şeklin (çokgen veya çember) çokgen karşılığı.
pub fn shape_polygon(s: &Shape) -> Option<Vec<Pt>> {
    match s.kind {
        ShapeKind::Polygon if s.points.len() >= 3 => Some(s.points.clone()),
        ShapeKind::Circle if s.points.len() >= 2 => {
            let (c, r) = (s.points[0], s.points[0].dist(s.points[1]));
            if r < EPS {
                return None;
            }
            let a0 = (s.points[1] - c).y.atan2((s.points[1] - c).x);
            Some((0..CIRCLE_SEGS).map(|i| {
                let a = a0 + 2.0 * PI * i as f64 / CIRCLE_SEGS as f64;
                pt(c.x + r * a.cos(), c.y + r * a.sin())
            }).collect())
        }
        _ => None,
    }
}

// ------------------------------------------------------------------ Boolean

#[derive(Clone, Copy, PartialEq)]
enum Place {
    Out,
    In,
    OnSame,
    OnOpposite,
}

fn place(mid: Pt, dir: Pt, other: &[Pt]) -> Place {
    let n = other.len();
    for i in 0..n {
        let (c, d) = (other[i], other[(i + 1) % n]);
        if dist_to_segment(mid, c, d) < 0.05 {
            return if dir.dot(d - c) >= 0.0 { Place::OnSame } else { Place::OnOpposite };
        }
    }
    if point_in_polygon(mid, other) {
        Place::In
    } else {
        Place::Out
    }
}

/// `poly` kenarlarını `other` ile kesiştikleri yerlerden böler.
fn pieces(poly: &[Pt], other: &[Pt]) -> Vec<(Pt, Pt)> {
    let n = poly.len();
    let m = other.len();
    let mut out = Vec::new();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let len = a.dist(b);
        if len < 1e-6 {
            continue;
        }
        let mut ts = vec![0.0, 1.0];
        for j in 0..m {
            let (c, d) = (other[j], other[(j + 1) % m]);
            if let Some((_, t, u)) = line_intersection(a, b, c, d) {
                let eu = 0.01 / c.dist(d).max(1.0);
                if t > 0.0 && t < 1.0 && u >= -eu && u <= 1.0 + eu {
                    ts.push(t);
                }
            }
            // Üst üste binen doğrusal kenarlar: diğer çokgenin köşeleri.
            if dist_to_segment(c, a, b) < 0.05 {
                ts.push(project_t(c, a, b));
            }
        }
        ts.retain(|t| *t >= 0.0 && *t <= 1.0);
        ts.sort_by(f64::total_cmp);
        ts.dedup_by(|x, y| (*x - *y).abs() * len < 0.05);
        for w in ts.windows(2) {
            let (p, q) = (a.lerp(b, w[0]), a.lerp(b, w[1]));
            if p.dist(q) > 0.05 {
                out.push((p, q));
            }
        }
    }
    out
}

fn ccw(mut poly: Vec<Pt>) -> Vec<Pt> {
    if signed_area(&poly) < 0.0 {
        poly.reverse();
    }
    poly
}

fn simplify(poly: Vec<Pt>) -> Vec<Pt> {
    let mut v = poly;
    loop {
        let n = v.len();
        if n < 4 {
            return v;
        }
        let mut removed = false;
        for i in 0..n {
            let (p, c, q) = (v[(i + n - 1) % n], v[i], v[(i + 1) % n]);
            if c.dist(p) < 0.05 || (c - p).cross(q - c).abs() < 0.05 * (q - p).len().max(1.0) {
                v.remove(i);
                removed = true;
                break;
            }
        }
        if !removed {
            return v;
        }
    }
}

/// İki kapalı çokgenin boolean işlemi: sonuç, dış sınır çokgenleri.
pub fn polygon_boolean(a: &[Pt], b: &[Pt], op: BoolKind) -> Result<Vec<Vec<Pt>>, String> {
    let (a, b) = (ccw(a.to_vec()), ccw(b.to_vec()));
    let mut edges: Vec<(Pt, Pt)> = Vec::new();
    for (p, q) in pieces(&a, &b) {
        let (mid, dir) = (p.lerp(q, 0.5), q - p);
        let keep = match (op, place(mid, dir, &b)) {
            (BoolKind::Union, Place::Out) | (BoolKind::Union, Place::OnSame) => true,
            (BoolKind::Intersect, Place::In) | (BoolKind::Intersect, Place::OnSame) => true,
            (BoolKind::Subtract, Place::Out) | (BoolKind::Subtract, Place::OnOpposite) => true,
            _ => false,
        };
        if keep {
            edges.push((p, q));
        }
    }
    for (p, q) in pieces(&b, &a) {
        let (mid, dir) = (p.lerp(q, 0.5), q - p);
        match (op, place(mid, dir, &a)) {
            (BoolKind::Union, Place::Out) | (BoolKind::Intersect, Place::In) => edges.push((p, q)),
            (BoolKind::Subtract, Place::In) => edges.push((q, p)),
            _ => {}
        }
    }
    // Kenarları halkalara bağla.
    let mut used = vec![false; edges.len()];
    let mut loops: Vec<Vec<Pt>> = Vec::new();
    for s in 0..edges.len() {
        if used[s] {
            continue;
        }
        used[s] = true;
        let start = edges[s].0;
        let mut ring = vec![start];
        let mut end = edges[s].1;
        let mut guard = 0;
        while end.dist(start) > 0.1 {
            guard += 1;
            let next = (0..edges.len()).find(|&k| !used[k] && edges[k].0.dist(end) < 0.1);
            let Some(k) = next.filter(|_| guard < 10_000) else {
                return Err("Şekil sınırı birleştirilemedi; şekilleri biraz kaydırarak deneyin.".into());
            };
            used[k] = true;
            ring.push(edges[k].0);
            end = edges[k].1;
        }
        let ring = simplify(ring);
        if ring.len() >= 3 && area(&ring) > 1.0 {
            loops.push(ring);
        }
    }
    if loops.iter().any(|l| signed_area(l) < 0.0) {
        return Err("Sonuçta delik oluşuyor; delikli şekiller desteklenmez.".into());
    }
    Ok(loops)
}

/// Seçili kapalı şekillerde boolean. İlk seçilen asıl şekildir.
/// Döndürdüğü sayı: oluşan şekil adedi.
pub fn boolean(floor: &mut Floor, ids: &[u64], op: BoolKind, next_id: &mut dyn FnMut() -> u64) -> Result<usize, String> {
    let polys: Vec<Vec<Pt>> = ids.iter().filter_map(|id| floor.shapes.iter().find(|s| s.id == *id).and_then(shape_polygon)).collect();
    if polys.len() < 2 || polys.len() != ids.len() {
        return Err("En az iki kapalı şekil (dikdörtgen, çokgen veya çember) seçin.".into());
    }
    let mut acc: Vec<Vec<Pt>> = vec![polys[0].clone()];
    for p in &polys[1..] {
        let mut next = Vec::new();
        for a in &acc {
            let r = polygon_boolean(a, p, op)?;
            next.extend(r);
        }
        if matches!(op, BoolKind::Union | BoolKind::Intersect) && next.len() > 1 {
            return Err(if op == BoolKind::Union { "Şekiller birbirine değmiyor; birleştirilemez.".into() } else { "Şekillerin ortak alanı tek parça değil.".into() });
        }
        acc = next;
        if acc.is_empty() {
            return Err(if op == BoolKind::Subtract { "Çıkarma sonucu şekil kalmadı.".into() } else { "Şekiller kesişmiyor.".into() });
        }
    }
    floor.shapes.retain(|s| !ids.contains(&s.id));
    let n = acc.len();
    for poly in acc {
        floor.shapes.push(Shape { id: next_id(), kind: ShapeKind::Polygon, points: poly });
    }
    Ok(n)
}

// ----------------------------------------------------------- Parçala / kapat

/// Çokgenleri çizgilerine ayırır (çemberler değişmez). Oluşan çizgi sayısını döndürür.
pub fn explode(floor: &mut Floor, ids: &[u64], next_id: &mut dyn FnMut() -> u64) -> Result<usize, String> {
    let polys: Vec<(u64, Vec<Pt>)> = floor.shapes.iter().filter(|s| ids.contains(&s.id) && s.kind == ShapeKind::Polygon).map(|s| (s.id, s.points.clone())).collect();
    if polys.is_empty() {
        return Err("Parçalamak için bir dikdörtgen veya çokgen seçin.".into());
    }
    let mut count = 0;
    for (id, pts) in polys {
        floor.shapes.retain(|s| s.id != id);
        for i in 0..pts.len() {
            floor.shapes.push(Shape { id: next_id(), kind: ShapeKind::Line, points: vec![pts[i], pts[(i + 1) % pts.len()]] });
            count += 1;
        }
    }
    Ok(count)
}

/// Uç uca gelen seçili çizgileri kapalı bir çokgene çevirir.
pub fn close_lines(floor: &mut Floor, ids: &[u64], next_id: &mut dyn FnMut() -> u64) -> Result<(), String> {
    let lines: Vec<(u64, Pt, Pt)> = floor.shapes.iter().filter(|s| ids.contains(&s.id) && s.kind == ShapeKind::Line).map(|s| (s.id, s.points[0], s.points[1])).collect();
    if lines.len() < 3 {
        return Err("Kapatmak için uç uca gelen en az üç çizgi seçin.".into());
    }
    let mut used = vec![false; lines.len()];
    used[0] = true;
    let mut ring = vec![lines[0].1];
    let mut end = lines[0].2;
    let tol = 2.0;
    loop {
        if end.dist(ring[0]) < tol && ring.len() >= 3 {
            break;
        }
        let mut found = None;
        for (k, (_, a, b)) in lines.iter().enumerate() {
            if used[k] {
                continue;
            }
            if a.dist(end) < tol {
                found = Some((k, *b));
                break;
            }
            if b.dist(end) < tol {
                found = Some((k, *a));
                break;
            }
        }
        let Some((k, next)) = found else {
            return Err("Seçili çizgiler kapalı bir şekil oluşturmuyor.".into());
        };
        used[k] = true;
        ring.push(end);
        end = next;
    }
    if used.iter().any(|u| !u) {
        return Err("Seçili çizgilerin hepsi aynı kapalı şekle ait değil.".into());
    }
    floor.shapes.retain(|s| !ids.contains(&s.id));
    floor.shapes.push(Shape { id: next_id(), kind: ShapeKind::Polygon, points: simplify(ring) });
    Ok(())
}

// ------------------------------------------------------------- Köşe işlemleri

/// Köşe geometrisi: V köşesinde `ua`, `ub` birim yönleri (köşeden kenarlara).
struct Fillet {
    ta: Pt,
    tb: Pt,
    center: Pt,
    radius: f64,
    theta: f64,
}

fn corner_geometry(v: Pt, ua: Pt, ub: Pt, mode: Corner, limit: f64) -> Result<Option<Fillet>, String> {
    let theta = ua.dot(ub).clamp(-1.0, 1.0).acos();
    if theta < 0.02 || theta > PI - 0.02 {
        return Ok(None);
    }
    let mut t = match mode {
        Corner::Sharp => 0.0,
        Corner::Chamfer(d) => d,
        Corner::Fillet(r) => r / (theta / 2.0).tan(),
    };
    if t > limit {
        return Err("Köşe ölçüsü, kenar boyuna göre çok büyük.".into());
    }
    t = t.max(0.0);
    let bis = (ua + ub).norm();
    let radius = t * (theta / 2.0).tan();
    Ok(Some(Fillet { ta: v + ua * t, tb: v + ub * t, center: v + bis * (t / (theta / 2.0).cos()), radius, theta }))
}

fn arc_points(f: &Fillet) -> Vec<Pt> {
    let a0 = (f.ta - f.center).y.atan2((f.ta - f.center).x);
    let a1 = (f.tb - f.center).y.atan2((f.tb - f.center).x);
    let mut sweep = a1 - a0;
    while sweep > PI {
        sweep -= 2.0 * PI;
    }
    while sweep < -PI {
        sweep += 2.0 * PI;
    }
    let n = ((sweep.abs() / 7.5_f64.to_radians()).ceil() as usize).max(2);
    (1..n).map(|k| {
        let a = a0 + sweep * k as f64 / n as f64;
        pt(f.center.x + f.radius * a.cos(), f.center.y + f.radius * a.sin())
    }).collect()
}

/// Çokgenin seçili köşelerini yuvarlar ya da pah kırar.
/// `clamp`: ölçü kenara sığmazsa küçültür (yoksa hata verir).
pub fn round_polygon(pts: &[Pt], verts: &[usize], mode: Corner, clamp: bool) -> Result<Vec<Pt>, String> {
    let n = pts.len();
    let mut out = Vec::new();
    for i in 0..n {
        let v = pts[i];
        if !verts.contains(&i) {
            out.push(v);
            continue;
        }
        let (prev, next) = (pts[(i + n - 1) % n], pts[(i + 1) % n]);
        let (la, lb) = (v.dist(prev), v.dist(next));
        let (ua, ub) = ((prev - v).norm(), (next - v).norm());
        let limit = if clamp { 0.5 * la.min(lb) } else { la.min(lb) - 1.0 };
        let mode_i = match mode {
            Corner::Fillet(r) => {
                let theta = ua.dot(ub).clamp(-1.0, 1.0).acos();
                let t = r / (theta / 2.0).tan().max(1e-6);
                if clamp && t > limit { Corner::Fillet(limit * (theta / 2.0).tan()) } else { Corner::Fillet(r) }
            }
            Corner::Chamfer(d) => Corner::Chamfer(if clamp { d.min(limit) } else { d }),
            Corner::Sharp => Corner::Sharp,
        };
        match corner_geometry(v, ua, ub, mode_i, limit)? {
            None => out.push(v),
            Some(f) => {
                out.push(f.ta);
                if matches!(mode_i, Corner::Fillet(_)) {
                    out.extend(arc_points(&f));
                }
                out.push(f.tb);
            }
        }
    }
    Ok(out)
}

/// Tıklamaya en yakın köşenin sırası (uzaklık `tol` içinde olmalı).
pub fn nearest_vertex(pts: &[Pt], click: Pt, tol: f64) -> Option<usize> {
    pts.iter().enumerate().map(|(i, p)| (i, p.dist(click))).filter(|(_, d)| *d <= tol).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
}

/// Çokgen şeklinin tıklanan köşesine (veya `all` ise hepsine) köşe işlemi uygular.
pub fn polygon_corner(floor: &mut Floor, id: u64, click: Option<Pt>, tol: f64, mode: Corner) -> Result<(), String> {
    let s = floor.shapes.iter().find(|s| s.id == id && s.kind == ShapeKind::Polygon).ok_or("Köşe işlemi için dikdörtgen veya çokgen seçin.")?;
    let (verts, clamp): (Vec<usize>, bool) = match click {
        Some(c) => (vec![nearest_vertex(&s.points, c, tol).ok_or("Bir köşenin yakınına tıklayın.")?], false),
        None => ((0..s.points.len()).collect(), true),
    };
    let pts = round_polygon(&s.points, &verts, mode, clamp)?;
    if let Some(s) = floor.shapes.iter_mut().find(|s| s.id == id) {
        s.points = pts;
    }
    Ok(())
}

/// Doğrusal nesne: düz duvar ya da çizgi.
fn linear(floor: &Floor, item: Item) -> Result<(Pt, Pt), String> {
    match item {
        Item::Wall(id) => {
            let w = floor.wall(id).ok_or("Duvar bulunamadı.")?;
            if w.is_curved() {
                return Err("Yay duvarlarda köşe işlemi yapılamaz.".into());
            }
            Ok((w.a, w.b))
        }
        Item::Shape(id) => floor.shapes.iter().find(|s| s.id == id && s.kind == ShapeKind::Line).map(|s| (s.points[0], s.points[1])).ok_or_else(|| "Yalnızca duvar ve çizgilerde köşe işlemi yapılır.".to_string()),
        _ => Err("Yalnızca duvar ve çizgilerde köşe işlemi yapılır.".into()),
    }
}

/// Doğrunun P'ye yakın ucunu `new_end` yapar.
fn move_near_end(floor: &mut Floor, item: Item, p: Pt, new_end: Pt) {
    match item {
        Item::Wall(id) => {
            if let Some(w) = floor.walls.iter_mut().find(|w| w.id == id) {
                if w.a.dist(p) <= w.b.dist(p) { w.a = new_end } else { w.b = new_end }
            }
        }
        Item::Shape(id) => {
            if let Some(s) = floor.shapes.iter_mut().find(|s| s.id == id) {
                let i = usize::from(s.points[0].dist(p) > s.points[1].dist(p));
                s.points[i] = new_end;
            }
        }
        _ => {}
    }
}

/// İki doğrusal nesne arasında köşe: tamamla, yuvarlat veya pah.
/// Tıklamalar, doğrunun korunacak tarafını belirler.
pub fn corner(floor: &mut Floor, a: (Item, Pt), b: (Item, Pt), mode: Corner, next_id: &mut dyn FnMut() -> u64) -> Result<(), String> {
    if a.0 == b.0 {
        return Err("İki farklı çizgi seçin.".into());
    }
    let (a0, a1) = linear(floor, a.0)?;
    let (b0, b1) = linear(floor, b.0)?;
    let (p, _, _) = line_intersection(a0, a1, b0, b1).ok_or("Çizgiler paralel; köşe oluşturulamaz.")?;
    let side = |(s, e): (Pt, Pt), click: Pt| {
        let d = (e - s).norm();
        if (click - p).dot(d) >= 0.0 { d } else { d * -1.0 }
    };
    let (ua, ub) = (side((a0, a1), a.1), side((b0, b1), b.1));
    // Korunan kısmın uzunluğu: P'den en uzak uç.
    let keep = |(s, e): (Pt, Pt), u: Pt| (s - p).dot(u).max((e - p).dot(u));
    let limit = keep((a0, a1), ua).min(keep((b0, b1), ub)) - 1.0;
    if limit <= 0.0 {
        return Err("Tıklanan taraf köşenin dışında kalıyor.".into());
    }
    let f = corner_geometry(p, ua, ub, mode, limit)?.ok_or("Çizgiler paralel; köşe oluşturulamaz.")?;
    let before = floor.walls.clone();
    let template = |item: Item| match item {
        Item::Wall(id) => floor.wall(id).cloned(),
        _ => None,
    };
    let tmpl = template(a.0).or_else(|| template(b.0));
    move_near_end(floor, a.0, p, f.ta);
    move_near_end(floor, b.0, p, f.tb);
    keep_openings(&before, floor);
    let joiner = |floor: &mut Floor, from: Pt, to: Pt, bulge: f64, id: u64| match &tmpl {
        Some(w) => {
            let mut nw = Wall { id, a: from, b: to, bulge, look_a: None, look_b: None, ..w.clone() };
            nw.bulge = bulge;
            floor.walls.push(nw);
        }
        None => floor.shapes.push(Shape { id, kind: ShapeKind::Line, points: vec![from, to] }),
    };
    match mode {
        Corner::Sharp => {}
        Corner::Chamfer(_) => joiner(floor, f.ta, f.tb, 0.0, next_id()),
        Corner::Fillet(_) => {
            if tmpl.is_some() {
                let mid = f.center + ((p - f.center).norm()) * f.radius;
                let bulge = bulge_through(f.ta, f.tb, mid);
                joiner(floor, f.ta, f.tb, bulge, next_id());
            } else {
                let mut chain = vec![f.ta];
                chain.extend(arc_points(&f));
                chain.push(f.tb);
                for w in chain.windows(2) {
                    joiner(floor, w[0], w[1], 0.0, next_id());
                }
            }
        }
    }
    let _ = f.theta;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Pt> {
        vec![pt(x0, y0), pt(x1, y0), pt(x1, y1), pt(x0, y1)]
    }
    fn ids() -> impl FnMut() -> u64 {
        let mut n = 100;
        move || {
            n += 1;
            n
        }
    }
    fn floor_with(shapes: Vec<(ShapeKind, Vec<Pt>)>) -> Floor {
        let mut f = Floor::default();
        for (i, (kind, points)) in shapes.into_iter().enumerate() {
            f.shapes.push(Shape { id: i as u64 + 1, kind, points });
        }
        f
    }

    #[test]
    fn birlestir_cikar_kesistir_alanlari() {
        let a = rect(0.0, 0.0, 2000.0, 2000.0);
        let b = rect(1000.0, 1000.0, 3000.0, 3000.0);
        let u = polygon_boolean(&a, &b, BoolKind::Union).unwrap();
        assert_eq!(u.len(), 1);
        assert!((area(&u[0]) - 7e6).abs() < 10.0, "{}", area(&u[0]));
        let i = polygon_boolean(&a, &b, BoolKind::Intersect).unwrap();
        assert!((area(&i[0]) - 1e6).abs() < 10.0);
        let d = polygon_boolean(&a, &b, BoolKind::Subtract).unwrap();
        assert!((area(&d[0]) - 3e6).abs() < 10.0);
    }

    #[test]
    fn bitisik_ve_ayri_sekiller() {
        let a = rect(0.0, 0.0, 1000.0, 1000.0);
        let touching = rect(1000.0, 0.0, 2000.0, 1000.0);
        let u = polygon_boolean(&a, &touching, BoolKind::Union).unwrap();
        assert_eq!(u.len(), 1);
        assert!((area(&u[0]) - 2e6).abs() < 10.0);
        let far = rect(5000.0, 0.0, 6000.0, 1000.0);
        let mut f = floor_with(vec![(ShapeKind::Polygon, a), (ShapeKind::Polygon, far)]);
        assert!(boolean(&mut f, &[1, 2], BoolKind::Union, &mut ids()).is_err());
        assert!(boolean(&mut f, &[1, 2], BoolKind::Intersect, &mut ids()).is_err());
    }

    #[test]
    fn ic_ice_cikarma_delik_hatasi_ve_cember() {
        let a = rect(0.0, 0.0, 4000.0, 4000.0);
        let hole = rect(1000.0, 1000.0, 2000.0, 2000.0);
        assert!(polygon_boolean(&a, &hole, BoolKind::Subtract).is_err());
        // Çember ile dikdörtgenin birleşimi.
        let mut f = floor_with(vec![(ShapeKind::Polygon, rect(0.0, 0.0, 2000.0, 2000.0)), (ShapeKind::Circle, vec![pt(2000.0, 1000.0), pt(3000.0, 1000.0)])]);
        let n = boolean(&mut f, &[1, 2], BoolKind::Union, &mut ids()).unwrap();
        assert_eq!(n, 1);
        assert_eq!(f.shapes.len(), 1);
        let ar = area(&f.shapes[0].points);
        assert!(ar > 4e6 && ar < 4e6 + 3.14159e6 * 0.99, "{ar}");
    }

    #[test]
    fn dikdortgen_koseleri_yuvarlanir_ve_pah_kirilir() {
        let r = rect(0.0, 0.0, 4000.0, 3000.0);
        let all: Vec<usize> = (0..4).collect();
        let round = round_polygon(&r, &all, Corner::Fillet(500.0), false).unwrap();
        let expected = 12e6 - (4.0 - PI) * 500.0 * 500.0;
        assert!((area(&round) - expected).abs() < expected * 0.005, "{} {}", area(&round), expected);
        let ch = round_polygon(&r, &all, Corner::Chamfer(500.0), false).unwrap();
        assert_eq!(ch.len(), 8);
        assert!((area(&ch) - (12e6 - 4.0 * 125_000.0)).abs() < 10.0);
        // Tek köşe.
        let mut f = floor_with(vec![(ShapeKind::Polygon, r)]);
        polygon_corner(&mut f, 1, Some(pt(4000.0, 3000.0)), 300.0, Corner::Fillet(400.0)).unwrap();
        assert!(f.shapes[0].points.len() > 4);
        assert!(polygon_corner(&mut f, 1, Some(pt(2000.0, 1500.0)), 300.0, Corner::Chamfer(100.0)).is_err());
        assert!(round_polygon(&rect(0.0, 0.0, 1000.0, 1000.0), &[0], Corner::Chamfer(5000.0), false).is_err());
        assert!(round_polygon(&rect(0.0, 0.0, 1000.0, 1000.0), &[0, 1, 2, 3], Corner::Chamfer(5000.0), true).is_ok());
    }

    #[test]
    fn cizgilerde_kose_tamamla_pah_ve_yuvarlat() {
        let mk = || floor_with(vec![(ShapeKind::Line, vec![pt(0.0, 0.0), pt(1000.0, 0.0)]), (ShapeKind::Line, vec![pt(3000.0, 500.0), pt(3000.0, 3000.0)])]);
        let (a, b) = ((Item::Shape(1), pt(200.0, 0.0)), (Item::Shape(2), pt(3000.0, 2000.0)));
        let mut f = mk();
        corner(&mut f, a, b, Corner::Sharp, &mut ids()).unwrap();
        assert!(f.shapes[0].points[1].dist(pt(3000.0, 0.0)) < 0.5);
        assert!(f.shapes[1].points[0].dist(pt(3000.0, 0.0)) < 0.5);
        let mut f = mk();
        corner(&mut f, a, b, Corner::Chamfer(500.0), &mut ids()).unwrap();
        assert_eq!(f.shapes.len(), 3);
        assert!(f.shapes[2].points[0].dist(pt(2500.0, 0.0)) < 0.5 && f.shapes[2].points[1].dist(pt(3000.0, 500.0)) < 0.5);
        let mut f = mk();
        corner(&mut f, a, b, Corner::Fillet(500.0), &mut ids()).unwrap();
        assert!(f.shapes.len() > 4);
        assert!(f.shapes[0].points[1].dist(pt(2500.0, 0.0)) < 0.5);
        // Paralel çizgiler.
        let mut p = floor_with(vec![(ShapeKind::Line, vec![pt(0.0, 0.0), pt(1000.0, 0.0)]), (ShapeKind::Line, vec![pt(0.0, 500.0), pt(1000.0, 500.0)])]);
        assert!(corner(&mut p, (Item::Shape(1), pt(1.0, 0.0)), (Item::Shape(2), pt(1.0, 500.0)), Corner::Sharp, &mut ids()).is_err());
    }

    #[test]
    fn duvar_yuvarlatma_yay_duvar_uretir() {
        use crate::walls::WallKind;
        let mut f = Floor::default();
        f.walls.push(Wall::straight(1, pt(0.0, 0.0), pt(4000.0, 0.0), 200.0, WallKind::Exterior));
        f.walls.push(Wall::straight(2, pt(4000.0, 0.0), pt(4000.0, 3000.0), 200.0, WallKind::Exterior));
        corner(&mut f, (Item::Wall(1), pt(1000.0, 0.0)), (Item::Wall(2), pt(4000.0, 2000.0)), Corner::Fillet(600.0), &mut ids()).unwrap();
        assert_eq!(f.walls.len(), 3);
        let arc = f.walls.iter().find(|w| w.is_curved()).expect("yay duvar");
        assert!((arc.radius().unwrap() - 600.0).abs() < 5.0, "{:?}", arc.radius());
        assert!(arc.a.dist(pt(3400.0, 0.0)) < 1.0 || arc.b.dist(pt(3400.0, 0.0)) < 1.0);
        // Yay duvarla köşe yapılamaz.
        assert!(corner(&mut f, (Item::Wall(1), pt(0.0, 0.0)), (Item::Wall(3), pt(0.0, 0.0)), Corner::Sharp, &mut ids()).is_err());
    }

    #[test]
    fn parcala_ve_kapat() {
        let mut f = floor_with(vec![(ShapeKind::Polygon, rect(0.0, 0.0, 1000.0, 1000.0))]);
        assert_eq!(explode(&mut f, &[1], &mut ids()).unwrap(), 4);
        assert!(f.shapes.iter().all(|s| s.kind == ShapeKind::Line));
        let ids_: Vec<u64> = f.shapes.iter().map(|s| s.id).collect();
        close_lines(&mut f, &ids_, &mut ids()).unwrap();
        assert_eq!(f.shapes.len(), 1);
        assert!((area(&f.shapes[0].points) - 1e6).abs() < 1.0);
        let mut open = floor_with(vec![(ShapeKind::Line, vec![pt(0.0, 0.0), pt(1000.0, 0.0)]), (ShapeKind::Line, vec![pt(1000.0, 0.0), pt(1000.0, 1000.0)]), (ShapeKind::Line, vec![pt(1000.0, 1000.0), pt(0.0, 900.0)])]);
        assert!(close_lines(&mut open, &[1, 2, 3], &mut ids()).is_err());
    }
}
