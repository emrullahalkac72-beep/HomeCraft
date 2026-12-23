//! 2B çizim şekillerini (çizgi, dikdörtgen/kare, çokgen, çember) oluşturulduktan sonra düzenleme:
//! köşe/kenar/yarıçap tutamakları, sayısal ölçüler ve seçimi ölçekleme.

use crate::edit::Item;
use crate::geometry::{pt, Pt};
use crate::project::{Floor, Shape, ShapeKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    /// Köşe / uç nokta (çemberde 0 = merkez).
    Vertex(usize),
    /// Kenar ortası: kenarı taşır/genişletir (çizgide tüm çizgiyi taşır).
    Edge(usize),
    /// Çemberin yarıçap noktası.
    Radius,
}

/// Dik açılı dikdörtgen mi (kare dahil)?
pub fn is_rect(points: &[Pt]) -> bool {
    if points.len() != 4 {
        return false;
    }
    (0..4).all(|i| {
        let a = points[(i + 1) % 4] - points[i];
        let b = points[(i + 2) % 4] - points[(i + 1) % 4];
        let (la, lb) = (a.len(), b.len());
        la > 1e-6 && lb > 1e-6 && (a.dot(b) / (la * lb)).abs() < 1e-3
    })
}

/// Şeklin tutamakları ve konumları.
pub fn handles(s: &Shape) -> Vec<(Handle, Pt)> {
    let p = &s.points;
    match s.kind {
        ShapeKind::Line => vec![(Handle::Vertex(0), p[0]), (Handle::Vertex(1), p[1]), (Handle::Edge(0), p[0].lerp(p[1], 0.5))],
        ShapeKind::Circle => vec![(Handle::Vertex(0), p[0]), (Handle::Radius, p[1])],
        ShapeKind::Polygon => {
            let n = p.len();
            let mut v: Vec<(Handle, Pt)> = (0..n).map(|i| (Handle::Vertex(i), p[i])).collect();
            v.extend((0..n).map(|i| (Handle::Edge(i), p[i].lerp(p[(i + 1) % n], 0.5))));
            v
        }
    }
}

/// Tutamağı `target` noktasına sürükler; `orig` sürüklemenin başındaki şekildir.
pub fn drag(orig: &Shape, h: Handle, target: Pt) -> Shape {
    let mut s = orig.clone();
    let p = &orig.points;
    match (orig.kind, h) {
        (ShapeKind::Line, Handle::Vertex(i)) if i < 2 => s.points[i] = target,
        (ShapeKind::Line, Handle::Edge(_)) => {
            let d = target - p[0].lerp(p[1], 0.5);
            s.points = vec![p[0] + d, p[1] + d];
        }
        (ShapeKind::Circle, Handle::Vertex(0)) => {
            let d = target - p[0];
            s.points = vec![p[0] + d, p[1] + d];
        }
        (ShapeKind::Circle, Handle::Radius) => {
            if target.dist(p[0]) > 1.0 {
                s.points[1] = target;
            }
        }
        (ShapeKind::Polygon, Handle::Vertex(i)) if i < p.len() => {
            if is_rect(p) {
                let opp = p[(i + 2) % 4];
                let (n1, n2) = ((i + 1) % 4, (i + 3) % 4);
                let (u1, u2) = ((p[n1] - opp).norm(), (p[n2] - opp).norm());
                let d = target - opp;
                let (a, b) = (opp + u1 * d.dot(u1), opp + u2 * d.dot(u2));
                s.points[n1] = a;
                s.points[n2] = b;
                s.points[i] = a + b - opp;
            } else {
                s.points[i] = target;
            }
        }
        (ShapeKind::Polygon, Handle::Edge(e)) if e < p.len() => {
            let n = p.len();
            let (a, b) = (e, (e + 1) % n);
            let mid = p[a].lerp(p[b], 0.5);
            let delta = if is_rect(p) {
                let nrm = (p[b] - p[a]).norm().perp();
                nrm * (target - mid).dot(nrm)
            } else {
                target - mid
            };
            s.points[a] = p[a] + delta;
            s.points[b] = p[b] + delta;
        }
        _ => {}
    }
    s
}

/// Seçili öğeleri `center` çevresinde `k` katsayısıyla ölçekler. Mobilya konumu ölçeklenir, boyutu değişmez.
pub fn scale(floor: &mut Floor, items: &[Item], center: Pt, k: f64) {
    if !(0.01..=100.0).contains(&k) {
        return;
    }
    let f = |p: Pt| {
        let q = center + (p - center) * k;
        pt((q.x * 1000.0).round() / 1000.0, (q.y * 1000.0).round() / 1000.0)
    };
    let mut wall_ids = Vec::new();
    for item in items {
        match *item {
            Item::Wall(id) => {
                if let Some(w) = floor.walls.iter_mut().find(|w| w.id == id) {
                    w.a = f(w.a);
                    w.b = f(w.b);
                    wall_ids.push(id);
                }
            }
            Item::Furniture(id) => {
                if let Some(x) = floor.furniture.iter_mut().find(|x| x.id == id) {
                    x.pos = f(x.pos);
                }
            }
            Item::Shape(id) => {
                if let Some(s) = floor.shapes.iter_mut().find(|s| s.id == id) {
                    s.points.iter_mut().for_each(|p| *p = f(*p));
                }
            }
            Item::Dim(id) => {
                if let Some(d) = floor.dims.iter_mut().find(|d| d.id == id) {
                    d.a = f(d.a);
                    d.b = f(d.b);
                    d.c = d.c.map(&f);
                    d.offset *= k;
                }
            }
            Item::Opening(_) | Item::Room(_) => {}
        }
    }
    for o in &mut floor.openings {
        if wall_ids.contains(&o.wall) {
            o.offset *= k;
        }
    }
}

/// Çizgi boyunu, ilk nokta sabit kalacak şekilde ayarlar.
pub fn set_line_length(s: &mut Shape, length: f64) {
    if s.kind == ShapeKind::Line && length > 1.0 {
        let dir = (s.points[1] - s.points[0]).norm();
        s.points[1] = s.points[0] + dir * length;
    }
}

/// Çizgi açısı (derece, +x'ten saat yönünün tersine; plan koordinatı).
pub fn line_angle(s: &Shape) -> f64 {
    let d = s.points[1] - s.points[0];
    d.y.atan2(d.x).to_degrees()
}

pub fn set_line_angle(s: &mut Shape, deg: f64) {
    if s.kind == ShapeKind::Line {
        let len = s.points[0].dist(s.points[1]);
        let r = deg.to_radians();
        s.points[1] = s.points[0] + pt(r.cos(), r.sin()) * len;
    }
}

pub fn set_circle_radius(s: &mut Shape, r: f64) {
    if s.kind == ShapeKind::Circle && r > 1.0 {
        let dir = (s.points[1] - s.points[0]).norm();
        let dir = if dir.len() < 1e-9 { pt(1.0, 0.0) } else { dir };
        s.points[1] = s.points[0] + dir * r;
    }
}

/// Dikdörtgenin (kenar uzunlukları) boyutu: ilk köşeden `p0→p1` ve `p1→p2` yönlerinde.
pub fn rect_size(s: &Shape) -> Option<(f64, f64)> {
    (s.kind == ShapeKind::Polygon && is_rect(&s.points)).then(|| (s.points[0].dist(s.points[1]), s.points[1].dist(s.points[2])))
}

/// Dikdörtgen boyutunu ayarlar; ilk köşe sabit kalır.
pub fn set_rect_size(s: &mut Shape, w: f64, h: f64) {
    if rect_size(s).is_some() && w > 1.0 && h > 1.0 {
        let p = s.points.clone();
        let (u, v) = ((p[1] - p[0]).norm(), (p[2] - p[1]).norm());
        s.points = vec![p[0], p[0] + u * w, p[0] + u * w + v * h, p[0] + v * h];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect() -> Shape {
        Shape { id: 1, kind: ShapeKind::Polygon, points: vec![pt(0.0, 0.0), pt(2000.0, 0.0), pt(2000.0, 1000.0), pt(0.0, 1000.0)] }
    }

    #[test]
    fn dikdortgen_kose_ve_kenar_sürükleme_dikdortgen_kalir() {
        let r = rect();
        assert!(is_rect(&r.points));
        let c = drag(&r, Handle::Vertex(2), pt(3000.0, 1500.0));
        assert!(is_rect(&c.points));
        assert_eq!(c.points[0], pt(0.0, 0.0));
        assert_eq!(c.points[2], pt(3000.0, 1500.0));
        // Sağ kenarı (1→2) sağa çek: genişlik artar, yükseklik aynı.
        let e = drag(&r, Handle::Edge(1), pt(2600.0, 777.0));
        assert!(is_rect(&e.points));
        assert_eq!(rect_size(&e).unwrap(), (2600.0, 1000.0));
        // Eğik dikdörtgende de köşe tutamağı kendi eksenlerinde çalışır.
        let mut t = rect();
        t.points = t.points.iter().map(|p| p.rotate_about(pt(0.0, 0.0), 30.0)).collect();
        let c = drag(&t, Handle::Vertex(2), t.points[2] + pt(100.0, 50.0));
        assert!(is_rect(&c.points));
    }

    #[test]
    fn cokgen_cizgi_ve_cember_tutamaklari() {
        let tri = Shape { id: 2, kind: ShapeKind::Polygon, points: vec![pt(0.0, 0.0), pt(1000.0, 0.0), pt(500.0, 800.0)] };
        assert_eq!(handles(&tri).len(), 6);
        let m = drag(&tri, Handle::Vertex(2), pt(500.0, 2000.0));
        assert_eq!(m.points[2], pt(500.0, 2000.0));
        let e = drag(&tri, Handle::Edge(0), pt(500.0, -300.0));
        assert_eq!(e.points[0], pt(0.0, -300.0));
        assert_eq!(e.points[1], pt(1000.0, -300.0));
        let line = Shape { id: 3, kind: ShapeKind::Line, points: vec![pt(0.0, 0.0), pt(1000.0, 0.0)] };
        let l = drag(&line, Handle::Vertex(1), pt(2500.0, 0.0));
        assert_eq!(l.points[1].x, 2500.0);
        let moved = drag(&line, Handle::Edge(0), pt(1500.0, 200.0));
        assert_eq!(moved.points[0], pt(1000.0, 200.0));
        let circ = Shape { id: 4, kind: ShapeKind::Circle, points: vec![pt(0.0, 0.0), pt(500.0, 0.0)] };
        let c = drag(&circ, Handle::Radius, pt(0.0, 900.0));
        assert!((c.points[0].dist(c.points[1]) - 900.0).abs() < 1e-9);
    }

    #[test]
    fn sayisal_olculer_ve_olcekleme() {
        let mut l = Shape { id: 3, kind: ShapeKind::Line, points: vec![pt(0.0, 0.0), pt(1000.0, 0.0)] };
        set_line_length(&mut l, 3000.0);
        assert_eq!(l.points[1].x, 3000.0);
        set_line_angle(&mut l, 90.0);
        assert!((l.points[1].y - 3000.0).abs() < 1e-6);
        let mut r = rect();
        set_rect_size(&mut r, 4000.0, 500.0);
        assert_eq!(rect_size(&r).unwrap(), (4000.0, 500.0));
        let mut floor = Floor::default();
        floor.shapes.push(rect());
        scale(&mut floor, &[Item::Shape(1)], pt(0.0, 0.0), 2.0);
        assert_eq!(floor.shapes[0].points[2], pt(4000.0, 2000.0));
    }
}
