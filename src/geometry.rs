//! Arayüzden bağımsız, test edilebilir geometri çekirdeği.
//! Tüm uzunluklar **milimetre** cinsindendir; birim yalnızca gösterimde dönüştürülür.

use serde::{Deserialize, Serialize};
use std::ops::{Add, Mul, Sub};

pub const EPS: f64 = 1.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pt {
    pub x: f64,
    pub y: f64,
}

pub fn pt(x: f64, y: f64) -> Pt {
    Pt { x, y }
}

impl Add for Pt {
    type Output = Pt;
    fn add(self, o: Pt) -> Pt {
        pt(self.x + o.x, self.y + o.y)
    }
}
impl Sub for Pt {
    type Output = Pt;
    fn sub(self, o: Pt) -> Pt {
        pt(self.x - o.x, self.y - o.y)
    }
}
impl Mul<f64> for Pt {
    type Output = Pt;
    fn mul(self, k: f64) -> Pt {
        pt(self.x * k, self.y * k)
    }
}

impl Pt {
    pub fn len(self) -> f64 {
        self.x.hypot(self.y)
    }
    pub fn dist(self, o: Pt) -> f64 {
        (self - o).len()
    }
    pub fn dot(self, o: Pt) -> f64 {
        self.x * o.x + self.y * o.y
    }
    pub fn cross(self, o: Pt) -> f64 {
        self.x * o.y - self.y * o.x
    }
    pub fn norm(self) -> Pt {
        let l = self.len();
        if l < 1e-9 {
            pt(1.0, 0.0)
        } else {
            self * (1.0 / l)
        }
    }
    /// Saat yönünün tersine (ekran koordinatında y aşağı) dik vektör.
    pub fn perp(self) -> Pt {
        pt(-self.y, self.x)
    }
    pub fn rotate_about(self, c: Pt, deg: f64) -> Pt {
        let (s, co) = deg.to_radians().sin_cos();
        let d = self - c;
        c + pt(d.x * co - d.y * s, d.x * s + d.y * co)
    }
    pub fn lerp(self, o: Pt, t: f64) -> Pt {
        self + (o - self) * t
    }
    pub fn snap(self, step: f64) -> Pt {
        if step <= 0.0 {
            return self;
        }
        pt((self.x / step).round() * step, (self.y / step).round() * step)
    }
}

/// Noktanın doğru parçasına izdüşüm parametresi (0..1 aralığına kırpılmaz).
pub fn project_t(p: Pt, a: Pt, b: Pt) -> f64 {
    let d = b - a;
    let l2 = d.dot(d);
    if l2 < 1e-9 {
        0.0
    } else {
        (p - a).dot(d) / l2
    }
}

pub fn closest_on_segment(p: Pt, a: Pt, b: Pt) -> Pt {
    a.lerp(b, project_t(p, a, b).clamp(0.0, 1.0))
}

pub fn dist_to_segment(p: Pt, a: Pt, b: Pt) -> f64 {
    p.dist(closest_on_segment(p, a, b))
}

/// Sonsuz doğruların kesişimi: (nokta, ab üzerindeki t, cd üzerindeki u).
pub fn line_intersection(a: Pt, b: Pt, c: Pt, d: Pt) -> Option<(Pt, f64, f64)> {
    let r = b - a;
    let s = d - c;
    let den = r.cross(s);
    if den.abs() < 1e-6 * r.len().max(1.0) * s.len().max(1.0) {
        return None;
    }
    let t = (c - a).cross(s) / den;
    let u = (c - a).cross(r) / den;
    Some((a + r * t, t, u))
}

pub fn segment_intersection(a: Pt, b: Pt, c: Pt, d: Pt) -> Option<Pt> {
    let (p, t, u) = line_intersection(a, b, c, d)?;
    let et = EPS / a.dist(b).max(1.0);
    let eu = EPS / c.dist(d).max(1.0);
    (t >= -et && t <= 1.0 + et && u >= -eu && u <= 1.0 + eu).then_some(p)
}

/// İşaretli alan (mm²). Ekran koordinatında saat yönü pozitiftir.
pub fn signed_area(poly: &[Pt]) -> f64 {
    let n = poly.len();
    (0..n).map(|i| poly[i].cross(poly[(i + 1) % n])).sum::<f64>() / 2.0
}

pub fn area(poly: &[Pt]) -> f64 {
    signed_area(poly).abs()
}

pub fn perimeter(poly: &[Pt]) -> f64 {
    let n = poly.len();
    (0..n).map(|i| poly[i].dist(poly[(i + 1) % n])).sum()
}

pub fn centroid(poly: &[Pt]) -> Pt {
    let a = signed_area(poly);
    if a.abs() < 1.0 {
        let n = poly.len().max(1) as f64;
        return poly.iter().fold(Pt::default(), |s, p| s + *p) * (1.0 / n);
    }
    let n = poly.len();
    let mut c = Pt::default();
    for i in 0..n {
        let (p, q) = (poly[i], poly[(i + 1) % n]);
        c = c + (p + q) * p.cross(q);
    }
    c * (1.0 / (6.0 * a))
}

pub fn point_in_polygon(p: Pt, poly: &[Pt]) -> bool {
    let n = poly.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
    }
    inside
}

/// Etiket için çokgenin içinde, kenarlardan olabildiğince uzak bir nokta.
pub fn label_point(poly: &[Pt]) -> Pt {
    let c = centroid(poly);
    let clearance = |p: Pt| {
        let n = poly.len();
        (0..n)
            .map(|i| dist_to_segment(p, poly[i], poly[(i + 1) % n]))
            .fold(f64::MAX, f64::min)
    };
    let bb = Bounds::of(poly);
    let mut best = c;
    let mut best_d = if point_in_polygon(c, poly) { clearance(c) * 1.2 } else { -1.0 };
    for i in 1..10 {
        for j in 1..10 {
            let p = pt(
                bb.min.x + bb.width() * i as f64 / 10.0,
                bb.min.y + bb.height() * j as f64 / 10.0,
            );
            if point_in_polygon(p, poly) && clearance(p) > best_d {
                best = p;
                best_d = clearance(p);
            }
        }
    }
    best
}

#[derive(Clone, Copy, Debug)]
pub struct Bounds {
    pub min: Pt,
    pub max: Pt,
}

impl Bounds {
    pub fn empty() -> Self {
        Self { min: pt(f64::MAX, f64::MAX), max: pt(f64::MIN, f64::MIN) }
    }
    pub fn of(points: &[Pt]) -> Self {
        let mut b = Self::empty();
        points.iter().for_each(|p| b.add(*p));
        b
    }
    pub fn add(&mut self, p: Pt) {
        self.min = pt(self.min.x.min(p.x), self.min.y.min(p.y));
        self.max = pt(self.max.x.max(p.x), self.max.y.max(p.y));
    }
    pub fn is_valid(&self) -> bool {
        self.min.x <= self.max.x && self.min.y <= self.max.y
    }
    pub fn width(&self) -> f64 {
        (self.max.x - self.min.x).max(0.0)
    }
    pub fn height(&self) -> f64 {
        (self.max.y - self.min.y).max(0.0)
    }
    pub fn center(&self) -> Pt {
        (self.min + self.max) * 0.5
    }
    pub fn contains(&self, p: Pt) -> bool {
        p.x >= self.min.x && p.x <= self.max.x && p.y >= self.min.y && p.y <= self.max.y
    }
}

/// Merkez, genişlik, derinlik ve açıyla tanımlı dikdörtgenin köşeleri.
pub fn oriented_rect(c: Pt, w: f64, d: f64, deg: f64) -> [Pt; 4] {
    let (hw, hd) = (w / 2.0, d / 2.0);
    [pt(-hw, -hd), pt(hw, -hd), pt(hw, hd), pt(-hw, hd)].map(|p| (c + p).rotate_about(c, deg))
}

/// Ayırıcı eksen teoremi ile iki dışbükey çokgenin `tol` mm'den fazla örtüşüp örtüşmediği.
pub fn convex_overlap(a: &[Pt], b: &[Pt], tol: f64) -> bool {
    for poly in [a, b] {
        for i in 0..poly.len() {
            let axis = (poly[(i + 1) % poly.len()] - poly[i]).perp().norm();
            let range = |p: &[Pt]| {
                p.iter().fold((f64::MAX, f64::MIN), |r, v| (r.0.min(v.dot(axis)), r.1.max(v.dot(axis))))
            };
            let (ra, rb) = (range(a), range(b));
            if ra.1.min(rb.1) - ra.0.max(rb.0) <= tol {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alan_ve_merkez() {
        let r = [pt(0.0, 0.0), pt(4000.0, 0.0), pt(4000.0, 3000.0), pt(0.0, 3000.0)];
        assert_eq!(area(&r), 12_000_000.0);
        assert_eq!(centroid(&r), pt(2000.0, 1500.0));
        assert!(point_in_polygon(pt(1.0, 1.0), &r));
        assert!(!point_in_polygon(pt(-1.0, 1.0), &r));
    }

    #[test]
    fn kesisim_ve_cakisma() {
        let p = segment_intersection(pt(0.0, 0.0), pt(10.0, 10.0), pt(0.0, 10.0), pt(10.0, 0.0)).unwrap();
        assert!(p.dist(pt(5.0, 5.0)) < 1e-9);
        let a = oriented_rect(pt(0.0, 0.0), 100.0, 100.0, 0.0);
        let b = oriented_rect(pt(90.0, 0.0), 100.0, 100.0, 45.0);
        let c = oriented_rect(pt(100.0, 0.0), 100.0, 100.0, 0.0);
        assert!(convex_overlap(&a, &b, 1.0));
        assert!(!convex_overlap(&a, &c, 1.0));
    }
}
