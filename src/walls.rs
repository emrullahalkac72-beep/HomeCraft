//! Duvar sistemi ve duvar ağından oda (kapalı yüzey) algılama.

use crate::geometry::*;
use serde::{Deserialize, Serialize};

pub const EXTERIOR_T: f64 = 250.0;
pub const INTERIOR_T: f64 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WallKind {
    Exterior,
    Interior,
    /// Balkon/teras korkuluğu (alçak duvar).
    Railing,
    /// Site (bahçe) duvarı: oda oluşturmaz, yalnız dış çevre elemanıdır.
    Garden,
}

impl WallKind {
    pub const ALL: [WallKind; 4] = [WallKind::Exterior, WallKind::Interior, WallKind::Railing, WallKind::Garden];
    /// Kat yüksekliğinden bağımsız sabit yükseklik (mm).
    pub fn fixed_height(self) -> Option<f64> {
        match self {
            WallKind::Railing => Some(1100.0),
            WallKind::Garden => Some(1800.0),
            _ => None,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            WallKind::Exterior => "Dış duvar",
            WallKind::Interior => "İç duvar",
            WallKind::Railing => "Korkuluk",
            WallKind::Garden => "Site duvarı",
        }
    }
    pub fn default_thickness(self) -> f64 {
        match self {
            WallKind::Exterior => EXTERIOR_T,
            WallKind::Interior => INTERIOR_T,
            WallKind::Railing => 80.0,
            WallKind::Garden => 200.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Wall {
    pub id: u64,
    pub a: Pt,
    pub b: Pt,
    pub thickness: f64,
    pub kind: WallKind,
    /// Yay miktarı: 0 düz duvar, ±1 yarım daire (yay açısının çeyreğinin tanjantı).
    /// Pozitif değerde yay, `a→b` yönünün `perp` tarafına kavislenir.
    #[serde(default)]
    pub bulge: f64,
    /// Duvar yüzlerine özel görünüm: `a` yüzü +perp tarafındadır.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look_a: Option<crate::finish::Finish>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look_b: Option<crate::finish::Finish>,
}

/// Yay duvarlar bu açıdan büyük olmayan düz parçalarla yaklaşık çizilir.
const ARC_STEP_DEG: f64 = 5.0;

/// Başlangıç, bitiş ve yay üzerindeki üçüncü noktadan yay miktarı.
pub fn bulge_through(a: Pt, b: Pt, p: Pt) -> f64 {
    let (pa, pb) = (a - p, b - p);
    if pa.len() < 1.0 || pb.len() < 1.0 || a.dist(b) < 1.0 {
        return 0.0;
    }
    let angle = (pa.dot(pb) / (pa.len() * pb.len())).clamp(-1.0, 1.0).acos();
    let value = ((std::f64::consts::PI - angle) / 2.0).tan().min(MAX_BULGE);
    let side = (p - a).dot((b - a).norm().perp());
    if side < 0.0 {
        -value
    } else {
        value
    }
}

/// En fazla yaklaşık 304 derecelik yay.
pub const MAX_BULGE: f64 = 4.0;

impl Wall {
    pub fn straight(id: u64, a: Pt, b: Pt, thickness: f64, kind: WallKind) -> Self {
        Self { id, a, b, thickness, kind, bulge: 0.0, look_a: None, look_b: None }
    }
    pub fn is_curved(&self) -> bool {
        self.bulge.abs() > 1e-4
    }
    fn chord(&self) -> f64 {
        self.a.dist(self.b)
    }
    /// İşaretli yay açısı (radyan).
    fn sweep(&self) -> f64 {
        4.0 * self.bulge.atan()
    }
    pub fn radius(&self) -> Option<f64> {
        self.is_curved().then(|| self.chord() * (1.0 + self.bulge * self.bulge) / (4.0 * self.bulge.abs()))
    }
    /// İşaretli ok yüksekliği (kirişten yayın ortasına).
    pub fn sagitta(&self) -> f64 {
        self.bulge * self.chord() / 2.0
    }
    fn arc_center(&self) -> Pt {
        let n = self.dir().perp();
        self.a.lerp(self.b, 0.5) + n * (self.chord() * (self.bulge * self.bulge - 1.0) / (4.0 * self.bulge))
    }
    /// Duvar ekseni boyu (yayda yay uzunluğu).
    pub fn length(&self) -> f64 {
        match self.radius() {
            Some(r) => r * self.sweep().abs(),
            None => self.chord(),
        }
    }
    /// Kiriş doğrultusu (`a`dan `b`ye).
    pub fn dir(&self) -> Pt {
        (self.b - self.a).norm()
    }
    /// Verilen boydaki teğet yönü.
    pub fn tangent_at(&self, offset: f64) -> Pt {
        if !self.is_curved() {
            return self.dir();
        }
        let len = self.length().max(1.0);
        let c = self.arc_center();
        let start = (self.a - c).y.atan2((self.a - c).x);
        let angle = start - self.sweep() * (offset / len).clamp(0.0, 1.0);
        let (s, co) = angle.sin_cos();
        pt(s, -co) * self.sweep().signum()
    }
    /// Eksen üzerinde `offset` uzaklığındaki nokta; uçların ötesinde teğet boyunca sürer.
    pub fn point_at(&self, offset: f64) -> Pt {
        if !self.is_curved() {
            return self.a + self.dir() * offset;
        }
        let len = self.length().max(1.0);
        if offset <= 0.0 {
            return self.a + self.tangent_at(0.0) * offset;
        }
        if offset >= len {
            return self.b + self.tangent_at(len) * (offset - len);
        }
        let c = self.arc_center();
        let start = (self.a - c).y.atan2((self.a - c).x);
        let (s, co) = (start - self.sweep() * offset / len).sin_cos();
        c + pt(co, s) * self.a.dist(c)
    }
    /// Noktanın eksen üzerindeki en yakın boyu ve uzaklığı.
    pub fn project(&self, p: Pt) -> (f64, f64) {
        let len = self.length();
        let offset = if self.is_curved() {
            let c = self.arc_center();
            let start = (self.a - c).y.atan2((self.a - c).x);
            let angle = (p - c).y.atan2((p - c).x);
            let diff = ((start - angle) * self.sweep().signum()).rem_euclid(std::f64::consts::TAU);
            if diff <= self.sweep().abs() {
                diff / self.sweep().abs() * len
            } else if p.dist(self.a) < p.dist(self.b) {
                0.0
            } else {
                len
            }
        } else {
            project_t(p, self.a, self.b).clamp(0.0, 1.0) * len
        };
        (offset, p.dist(self.point_at(offset)))
    }
    /// `from`–`to` arasındaki örnekleme noktalarının boyları. Aynı duvarda hep aynı
    /// köşeler kullanılır; böylece parçalar ve oda sınırları birbirine oturur.
    pub fn stations(&self, from: f64, to: f64) -> Vec<f64> {
        let mut out = vec![from];
        if self.is_curved() {
            let len = self.length();
            let n = (self.sweep().abs().to_degrees() / ARC_STEP_DEG).ceil().max(2.0) as usize;
            out.extend((0..=n).map(|i| len * i as f64 / n as f64).filter(|s| *s > from + 0.5 && *s < to - 0.5));
        }
        out.push(to);
        out
    }
    /// Eksenden `off` kadar yana kaydırılmış yol.
    pub fn offset_path(&self, from: f64, to: f64, off: f64) -> Vec<Pt> {
        self.stations(from, to).into_iter().map(|s| self.point_at(s) + self.tangent_at(s).perp() * off).collect()
    }
    /// Tüm eksen yolu.
    pub fn path(&self) -> Vec<Pt> {
        let mut p = self.offset_path(0.0, self.length(), 0.0);
        // Uçlar tam olarak kayıtlı noktalardır.
        p[0] = self.a;
        let last = p.len() - 1;
        p[last] = self.b;
        p
    }
    /// Ekseni oluşturan düz parçalar.
    pub fn segments(&self) -> Vec<(Pt, Pt)> {
        self.path().windows(2).map(|w| (w[0], w[1])).collect()
    }
    /// `from`–`to` arası duvar gövdesi (çokgen).
    pub fn band(&self, from: f64, to: f64, half: f64) -> Vec<Pt> {
        let mut out = self.offset_path(from, to, half);
        out.extend(self.offset_path(from, to, -half).into_iter().rev());
        out
    }
    /// Gövdenin dışbükey dörtgen parçaları (çakışma ve 3B için).
    pub fn quads(&self, from: f64, to: f64, half: f64) -> Vec<[Pt; 4]> {
        let left = self.offset_path(from, to, half);
        let right = self.offset_path(from, to, -half);
        (0..left.len() - 1).map(|i| [left[i], left[i + 1], right[i + 1], right[i]]).collect()
    }
    /// Duvar gövdesi; `extend` uçları köşelerin dolması için uzatır.
    pub fn polygon(&self, extend: f64) -> Vec<Pt> {
        self.band(-extend, self.length() + extend, self.thickness / 2.0)
    }
    pub fn hit(&self, p: Pt, tol: f64) -> bool {
        self.project(p).1 <= self.thickness / 2.0 + tol
    }
    fn end_tangent(&self, p: Pt) -> Pt {
        self.tangent_at(if p.dist(self.a) <= p.dist(self.b) { 0.0 } else { self.length() })
    }
}

/// Uçtaki uzatma miktarı: köşede (iki duvarın ucu buluşuyorsa) diğerinin yarı kalınlığı.
/// T birleşimlerinde uzatılmaz.
pub fn end_extension(walls: &[Wall], w: &Wall, p: Pt) -> f64 {
    let own = w.end_tangent(p);
    walls
        .iter()
        .filter(|o| o.id != w.id && (o.kind == WallKind::Garden) == (w.kind == WallKind::Garden) && (p.dist(o.a) <= EPS || p.dist(o.b) <= EPS))
        .filter(|o| o.end_tangent(p).cross(own).abs() > 0.2)
        .map(|o| o.thickness / 2.0)
        .fold(0.0, f64::max)
}

/// Köşeleri birleştirilmiş duvar çokgeni (çizim ve 3B için).
pub fn joined_polygon(walls: &[Wall], w: &Wall) -> Vec<Pt> {
    let from = -end_extension(walls, w, w.a);
    let to = w.length() + end_extension(walls, w, w.b);
    w.band(from, to, w.thickness / 2.0)
}

/// Algılanan kapalı bölge.
#[derive(Clone, Debug)]
pub struct Face {
    /// Duvar eksenlerinden geçen brüt çokgen.
    pub axis: Vec<Pt>,
    /// Duvar iç yüzeylerinden geçen net çokgen.
    pub net: Vec<Pt>,
}

/// Duvar eksenlerini kesişimlerde böler ve düzlemsel grafın iç yüzlerini bulur.
pub fn detect_faces(walls: &[Wall]) -> Vec<Face> {
    let mut nodes: Vec<Pt> = Vec::new();
    let node_of = |p: Pt, nodes: &mut Vec<Pt>| -> usize {
        match nodes.iter().position(|n| n.dist(p) <= 5.0) {
            Some(i) => i,
            None => {
                nodes.push(p);
                nodes.len() - 1
            }
        }
    };
    // (düğüm, düğüm, yarı kalınlık)
    let segs: Vec<(Pt, Pt, f64)> = walls.iter().filter(|w| w.kind != WallKind::Garden).flat_map(|w| w.segments().into_iter().map(move |(a, b)| (a, b, w.thickness / 2.0))).collect();
    let mut edges: Vec<(usize, usize, f64)> = Vec::new();
    for (i, &(a, b, half)) in segs.iter().enumerate() {
        if a.dist(b) < 10.0 {
            continue;
        }
        let mut cuts = vec![0.0, 1.0];
        for (j, &(c, d, _)) in segs.iter().enumerate() {
            if i == j {
                continue;
            }
            if let Some(p) = segment_intersection(a, b, c, d) {
                cuts.push(project_t(p, a, b).clamp(0.0, 1.0));
            }
            for p in [c, d] {
                if dist_to_segment(p, a, b) <= 5.0 {
                    cuts.push(project_t(p, a, b).clamp(0.0, 1.0));
                }
            }
        }
        cuts.sort_by(f64::total_cmp);
        let mut prev = node_of(a, &mut nodes);
        for t in cuts.into_iter().skip(1) {
            let cur = node_of(a.lerp(b, t), &mut nodes);
            if cur != prev {
                let exists = edges.iter().any(|e| (e.0 == prev && e.1 == cur) || (e.0 == cur && e.1 == prev));
                if !exists {
                    edges.push((prev, cur, half));
                }
                prev = cur;
            }
        }
    }
    // Boşta kalan uçları (derece 1) ayıkla: oda sınırı oluşturmazlar.
    loop {
        let mut degree = vec![0usize; nodes.len()];
        for e in &edges {
            degree[e.0] += 1;
            degree[e.1] += 1;
        }
        let before = edges.len();
        edges.retain(|e| degree[e.0] > 1 && degree[e.1] > 1);
        if edges.len() == before {
            break;
        }
    }
    let mut adj: Vec<Vec<(usize, f64)>> = vec![Vec::new(); nodes.len()];
    for &(a, b, h) in &edges {
        adj[a].push((b, h));
        adj[b].push((a, h));
    }
    for (i, list) in adj.iter_mut().enumerate() {
        list.sort_by(|x, y| {
            let ax = nodes[x.0] - nodes[i];
            let ay = nodes[y.0] - nodes[i];
            ax.y.atan2(ax.x).total_cmp(&ay.y.atan2(ay.x))
        });
    }
    let mut used = std::collections::HashSet::new();
    let mut faces = Vec::new();
    for start in 0..nodes.len() {
        for k in 0..adj[start].len() {
            let (mut u, mut v) = (start, adj[start][k].0);
            let mut half = adj[start][k].1;
            if used.contains(&(u, v)) {
                continue;
            }
            let mut ring = Vec::new();
            let mut halves = Vec::new();
            while used.insert((u, v)) {
                ring.push(nodes[u]);
                halves.push(half);
                let list = &adj[v];
                let i = list.iter().position(|x| x.0 == u).unwrap_or(0);
                let next = list[(i + list.len() - 1) % list.len()];
                u = v;
                v = next.0;
                half = next.1;
            }
            // Pozitif alan = iç yüz (dış yüz ters yönde dolaşılır).
            if ring.len() >= 3 && signed_area(&ring) > 200_000.0 {
                let net = inset(&ring, &halves);
                let (axis, _) = simplify(&ring);
                faces.push(Face { net: simplify(&net).0, axis });
            }
        }
    }
    faces
}

/// Her kenarı kendi yarı kalınlığı kadar içeri öteler.
fn inset(ring: &[Pt], halves: &[f64]) -> Vec<Pt> {
    let n = ring.len();
    let offset_edge = |i: usize| {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        let inward = (b - a).norm().perp() * halves[i];
        (a + inward, b + inward)
    };
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let (p0, p1) = offset_edge((i + n - 1) % n);
        let (q0, q1) = offset_edge(i);
        match line_intersection(p0, p1, q0, q1) {
            Some((p, _, _)) if p.dist(ring[i]) < 2000.0 => out.push(p),
            _ => {
                // Doğrusal devam: kalınlık değişiyorsa iki noktayı da koru.
                out.push(p1);
                out.push(q0);
            }
        }
    }
    out
}

/// Doğrusal ve yinelenen noktaları temizler.
fn simplify(p: &[Pt]) -> (Vec<Pt>, usize) {
    let mut v: Vec<Pt> = p.to_vec();
    let mut removed = 0;
    let mut i = 0;
    while v.len() > 3 && i < v.len() {
        let n = v.len();
        let (a, b, c) = (v[(i + n - 1) % n], v[i], v[(i + 1) % n]);
        if b.dist(a) < 0.5 || ((b - a).cross(c - b)).abs() < 1e-3 * b.dist(a) * c.dist(b) {
            v.remove(i);
            removed += 1;
        } else {
            i += 1;
        }
    }
    (v, removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(id: u64, ax: f64, ay: f64, bx: f64, by: f64) -> Wall {
        Wall::straight(id, pt(ax, ay), pt(bx, by), 200.0, WallKind::Exterior)
    }

    #[test]
    fn iki_oda_algilanir_ve_net_alan_dogrudur() {
        let walls = vec![
            w(1, 0.0, 0.0, 8000.0, 0.0),
            w(2, 8000.0, 0.0, 8000.0, 4000.0),
            w(3, 8000.0, 4000.0, 0.0, 4000.0),
            w(4, 0.0, 4000.0, 0.0, 0.0),
            w(5, 3000.0, 0.0, 3000.0, 4000.0),
        ];
        let mut a: Vec<f64> = detect_faces(&walls).iter().map(|f| area(&f.net)).collect();
        a.sort_by(f64::total_cmp);
        assert_eq!(a.len(), 2);
        assert!((a[0] - 2800.0 * 3800.0).abs() < 10.0, "{a:?}");
        assert!((a[1] - 4800.0 * 3800.0).abs() < 10.0, "{a:?}");
    }

    #[test]
    fn acik_duvar_oda_olusturmaz() {
        let walls = vec![w(1, 0.0, 0.0, 3000.0, 0.0), w(2, 3000.0, 0.0, 3000.0, 3000.0)];
        assert!(detect_faces(&walls).is_empty());
    }

    #[test]
    fn yay_duvar_geometrisi() {
        let mut half = w(1, 0.0, 0.0, 4000.0, 0.0);
        half.bulge = 1.0;
        assert!((half.length() - std::f64::consts::PI * 2000.0).abs() < 0.01);
        assert!(half.point_at(half.length() / 2.0).dist(pt(2000.0, 2000.0)) < 0.01);
        assert!(half.point_at(half.length()).dist(half.b) < 0.01);
        let (offset, d) = half.project(pt(2000.0, 2100.0));
        assert!((offset - half.length() / 2.0).abs() < 0.01 && (d - 100.0).abs() < 0.01);
        assert!((bulge_through(half.a, half.b, pt(2000.0, 2000.0)) - 1.0).abs() < 1e-9);
        assert!((bulge_through(half.a, half.b, pt(2000.0, -2000.0)) + 1.0).abs() < 1e-9);
    }

    #[test]
    fn daire_duvar_oda_olusturur() {
        let mut a = w(1, -3000.0, 0.0, 3000.0, 0.0);
        let mut b = w(2, 3000.0, 0.0, -3000.0, 0.0);
        a.bulge = 1.0;
        b.bulge = 1.0;
        let faces = detect_faces(&[a, b]);
        assert_eq!(faces.len(), 1);
        let expected = std::f64::consts::PI * 2900.0 * 2900.0;
        assert!((area(&faces[0].net) - expected).abs() / expected < 0.01, "{}", area(&faces[0].net));
    }
}
