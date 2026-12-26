//! 3B modelleme: temel cisimler, pah, boolean, bölme, dizi ve dışa aktarma.
//! Koordinat: x sağ, y plan aşağı yönü, z yukarı; birim mm.

pub mod csg;
pub mod edit;
pub mod house;
pub mod mesh;
pub mod modify;
pub mod multires;
pub mod slide;
pub mod tools;

pub use csg::{Op, Poly, P3};
pub use edit::MeshData;

use crate::geometry::Pt;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum BoolOp {
    Union,
    Difference,
    Intersection,
}

impl BoolOp {
    pub const ALL: [BoolOp; 3] = [Self::Union, Self::Difference, Self::Intersection];
    pub fn label(self) -> &'static str {
        match self {
            Self::Union => "Birleştir",
            Self::Difference => "Çıkar",
            Self::Intersection => "Kesiştir",
        }
    }
    fn csg(self) -> Op {
        match self {
            Self::Union => Op::Union,
            Self::Difference => Op::Difference,
            Self::Intersection => Op::Intersection,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Shape {
    Box { w: f64, d: f64, h: f64, bevel: f64, segments: u32 },
    Cylinder { r: f64, h: f64, sides: u32, bevel: f64, segments: u32 },
    Cone { r: f64, r_top: f64, h: f64, sides: u32, bevel: f64, segments: u32 },
    Sphere { r: f64, sides: u32 },
    Torus { r: f64, tube: f64, sides: u32 },
    /// Plandaki kapalı çizimden yükseltilmiş cisim.
    Extrude { points: Vec<Pt>, h: f64, bevel: f64, segments: u32 },
    /// Düzenlenebilir çokgen ağ (köşe, kenar, yüz).
    Mesh(MeshData),
    /// Parçalar saklanır; işlem geri ayrılabilir.
    Boolean { op: BoolOp, parts: Vec<Solid> },
}

impl Shape {
    pub fn label(&self) -> &'static str {
        match self {
            Shape::Box { .. } => "Kutu",
            Shape::Cylinder { .. } => "Silindir",
            Shape::Cone { .. } => "Koni",
            Shape::Sphere { .. } => "Küre",
            Shape::Torus { .. } => "Halka",
            Shape::Extrude { .. } => "Yükseltme",
            Shape::Mesh(_) => "Ağ",
            Shape::Boolean { op, .. } => op.label(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Solid {
    pub id: u64,
    pub name: String,
    pub color: [u8; 3],
    pub pos: P3,
    /// Derece; sırasıyla X, Y, Z eksenleri.
    pub rot: P3,
    /// Negatif değer aynalar.
    pub scale: P3,
    pub visible: bool,
    pub shape: Shape,
    /// Tüm cisim için malzeme/doku (yüzlerin kendi malzemesi yoksa kullanılır).
    #[serde(default)]
    pub finish: Option<crate::finish::Finish>,
}

pub const COLORS: [[u8; 3]; 6] = [[110, 160, 215], [220, 150, 80], [130, 185, 120], [200, 110, 120], [165, 135, 200], [190, 190, 185]];

impl Solid {
    pub fn new(id: u64, name: String, shape: Shape) -> Self {
        Self { id, name, color: COLORS[0], pos: [0.0; 3], rot: [0.0; 3], scale: [1.0; 3], visible: true, shape, finish: None }
    }

    /// Dönüşüm uygulanmamış ağ.
    pub fn local_mesh(&self) -> Vec<Poly> {
        let c = self.color;
        match &self.shape {
            Shape::Box { w, d, h, bevel, segments } => mesh::cuboid(*w, *d, *h, *bevel, *segments, c),
            Shape::Cylinder { r, h, sides, bevel, segments } => mesh::cone(*r, *r, *h, *sides, *bevel, *segments, c),
            Shape::Cone { r, r_top, h, sides, bevel, segments } => mesh::cone(*r, *r_top, *h, *sides, *bevel, *segments, c),
            Shape::Sphere { r, sides } => mesh::sphere(*r, *sides, c),
            Shape::Torus { r, tube, sides } => mesh::torus(*r, *tube, *sides, c),
            Shape::Extrude { points, h, bevel, segments } => mesh::extrude(points, *h, *bevel, *segments, c),
            Shape::Mesh(m) => m.to_polys(c),
            Shape::Boolean { op, parts } => {
                let mut it = parts.iter();
                let Some(first) = it.next() else { return Vec::new() };
                it.fold(first.mesh(), |acc, p| csg::combine(op.csg(), &acc, &p.mesh()))
            }
        }
    }

    pub fn apply(&self, p: P3) -> P3 {
        let mut v = [p[0] * self.scale[0], p[1] * self.scale[1], p[2] * self.scale[2]];
        for (axis, deg) in self.rot.into_iter().enumerate() {
            if deg != 0.0 {
                let (s, c) = deg.to_radians().sin_cos();
                let (i, j) = ((axis + 1) % 3, (axis + 2) % 3);
                (v[i], v[j]) = (c * v[i] - s * v[j], s * v[i] + c * v[j]);
            }
        }
        csg::add(v, self.pos)
    }

    /// Dünya noktasını cismin yerel koordinatına çevirir (`apply`ın tersi).
    pub fn unapply(&self, p: P3) -> P3 {
        let mut v = csg::sub(p, self.pos);
        for axis in (0..3).rev() {
            let deg = -self.rot[axis];
            if deg != 0.0 {
                let (s, c) = deg.to_radians().sin_cos();
                let (i, j) = ((axis + 1) % 3, (axis + 2) % 3);
                (v[i], v[j]) = (c * v[i] - s * v[j], s * v[i] + c * v[j]);
            }
        }
        [v[0] / nonzero(self.scale[0]), v[1] / nonzero(self.scale[1]), v[2] / nonzero(self.scale[2])]
    }

    /// Cismin yerel eksen yönleri (dünya koordinatında, birim).
    pub fn axes(&self) -> [P3; 3] {
        let rot = |mut v: P3| {
            for (axis, deg) in self.rot.into_iter().enumerate() {
                if deg != 0.0 {
                    let (s, c) = deg.to_radians().sin_cos();
                    let (i, j) = ((axis + 1) % 3, (axis + 2) % 3);
                    (v[i], v[j]) = (c * v[i] - s * v[j], s * v[i] + c * v[j]);
                }
            }
            v
        };
        [rot([1.0, 0.0, 0.0]), rot([0.0, 1.0, 0.0]), rot([0.0, 0.0, 1.0])]
    }

    /// Cismi düzenlenebilir ağa çevirir (yerel koordinat; dönüşüm cisimde kalır).
    pub fn to_mesh_data(&self) -> MeshData {
        match &self.shape {
            Shape::Mesh(m) => m.clone(),
            _ => MeshData::from_polys(&self.local_mesh()),
        }
    }

    pub fn transform(&self, mut polys: Vec<Poly>) -> Vec<Poly> {
        let mirrored = self.scale[0] * self.scale[1] * self.scale[2] < 0.0;
        for poly in &mut polys {
            for p in &mut poly.pts {
                *p = self.apply(*p);
            }
            if mirrored {
                poly.pts.reverse();
            }
        }
        polys
    }

    /// `local_mesh()` ile aynı sırada, her çokgenin malzemesi (yoksa `None`: düz renk).
    pub fn poly_finishes(&self) -> Vec<Option<crate::finish::Finish>> {
        match &self.shape {
            Shape::Mesh(m) => m.polys_indexed(self.color).into_iter().map(|(_, f)| m.finish_of(f).or(self.finish)).collect(),
            _ if self.finish.is_none() => Vec::new(),
            _ => vec![self.finish; self.local_mesh().len()],
        }
    }

    pub fn mesh(&self) -> Vec<Poly> {
        self.transform(self.local_mesh())
    }

    /// Eksen hizalı sınır kutusu (dünya koordinatı).
    pub fn bounds(&self) -> Option<(P3, P3)> {
        bounds_of(&self.mesh())
    }

    pub fn max_id(&self) -> u64 {
        match &self.shape {
            Shape::Boolean { parts, .. } => parts.iter().map(Solid::max_id).fold(self.id, u64::max),
            _ => self.id,
        }
    }
}

fn nonzero(v: f64) -> f64 {
    if v.abs() < 1e-9 {
        1e-9
    } else {
        v
    }
}

pub fn bounds_of(polys: &[Poly]) -> Option<(P3, P3)> {
    let mut it = polys.iter().flat_map(|p| p.pts.iter());
    let first = *it.next()?;
    Some(it.fold((first, first), |(mut lo, mut hi), p| {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
        (lo, hi)
    }))
}

/// Cisimleri tek bir boolean cisimde toplar. İlk cisim esas alınır; dönme merkezi sonucun ortasıdır.
pub fn boolean(id: u64, op: BoolOp, parts: Vec<Solid>) -> Result<Solid, String> {
    if parts.len() < 2 {
        return Err("Boolean için en az iki cisim seçin.".into());
    }
    let mut s = Solid::new(id, format!("{} {id}", op.label()), Shape::Boolean { op, parts });
    let Shape::Boolean { parts, .. } = &s.shape else { unreachable!() };
    s.color = parts[0].color;
    let Some((lo, hi)) = bounds_of(&s.local_mesh()) else {
        return Err(match op {
            BoolOp::Intersection => "Cisimler kesişmiyor; kesişim boş.".into(),
            _ => "İşlem sonucunda cisim kalmıyor.".to_string(),
        });
    };
    let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, lo[2]];
    if let Shape::Boolean { parts, .. } = &mut s.shape {
        for p in parts {
            p.pos = csg::sub(p.pos, c);
        }
    }
    s.pos = c;
    Ok(s)
}

/// Boolean cismi parçalarına ayırır; sonuca uygulanmış taşıma, dönme ve ölçek parçalara aktarılır.
pub fn separate(s: &Solid) -> Option<Vec<Solid>> {
    let Shape::Boolean { parts, .. } = &s.shape else { return None };
    let plain = s.rot == [0.0; 3] && s.scale == [1.0; 3];
    Some(
        parts
            .iter()
            .map(|p| {
                let mut p = p.clone();
                if plain {
                    p.pos = csg::add(p.pos, s.pos);
                } else {
                    // Parça merkezi birlikte döner; açı ve ölçek parçaya eklenir.
                    p.pos = s.apply(p.pos);
                    for k in 0..3 {
                        p.rot[k] += s.rot[k];
                        p.scale[k] *= s.scale[k];
                    }
                }
                p
            })
            .collect(),
    )
}

fn rot_matrix(axis: usize, deg: f64) -> [[f64; 3]; 3] {
    let (s, c) = deg.to_radians().sin_cos();
    let (i, j) = ((axis + 1) % 3, (axis + 2) % 3);
    let mut m = [[0.0; 3]; 3];
    m[0][0] = 1.0;
    m[1][1] = 1.0;
    m[2][2] = 1.0;
    m[i][i] = c;
    m[i][j] = -s;
    m[j][i] = s;
    m[j][j] = c;
    m
}

fn mat_mul(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut m = [[0.0; 3]; 3];
    for r in 0..3 {
        for c in 0..3 {
            m[r][c] = (0..3).map(|k| a[r][k] * b[k][c]).sum();
        }
    }
    m
}

/// Dünya ekseni (`axis`: 0=X,1=Y,2=Z) etrafında, `center` noktasından `deg` derece döndürülmüş kopya.
/// `rotate_self` açıksa kopyanın kendisi de döner (halka düzeni), kapalıysa yönü korunur.
pub fn rotated_copy(s: &Solid, center: P3, axis: usize, deg: f64, rotate_self: bool) -> Solid {
    let r = rot_matrix(axis, deg);
    let v = csg::sub(s.pos, center);
    let mut out = s.clone();
    out.pos = csg::add(center, [0, 1, 2].map(|i| r[i][0] * v[0] + r[i][1] * v[1] + r[i][2] * v[2]));
    if rotate_self {
        // Cismin yönelimi: önce X, sonra Y, sonra Z (M = Rz·Ry·Rx).
        let m = mat_mul(rot_matrix(2, s.rot[2]), mat_mul(rot_matrix(1, s.rot[1]), rot_matrix(0, s.rot[0])));
        let m = mat_mul(r, m);
        let ry = (-m[2][0]).clamp(-1.0, 1.0).asin();
        out.rot = if m[2][0].abs() > 0.999_999 {
            [0.0, ry.to_degrees(), (-m[0][1]).atan2(m[1][1]).to_degrees()]
        } else {
            [m[2][1].atan2(m[2][2]).to_degrees(), ry.to_degrees(), m[1][0].atan2(m[0][0]).to_degrees()]
        };
    }
    out
}

/// Cismi bir eksen boyunca `count` eşit parçaya böler; `gap` parçalar arasındaki boşluktur.
pub fn split(s: &Solid, axis: usize, count: u32, gap: f64, new_id: &mut dyn FnMut() -> u64) -> Result<Vec<Solid>, String> {
    let (lo, hi) = s.bounds().ok_or("Cisim boş.")?;
    let count = count.clamp(2, 20);
    let step = (hi[axis] - lo[axis]) / count as f64;
    if step - gap < 1.0 {
        return Err("Parçalar çok ince kalıyor; parça sayısını veya boşluğu azaltın.".into());
    }
    let mut out = Vec::new();
    for i in 0..count {
        let mut a = [lo[0] - 10.0, lo[1] - 10.0, lo[2] - 10.0];
        let mut b = [hi[0] + 10.0, hi[1] + 10.0, hi[2] + 10.0];
        a[axis] = lo[axis] + step * i as f64 + if i > 0 { gap / 2.0 } else { -10.0 };
        b[axis] = lo[axis] + step * (i + 1) as f64 - if i + 1 < count { gap / 2.0 } else { -10.0 };
        let mut cutter = Solid::new(new_id(), "Kesici".into(), Shape::Box { w: b[0] - a[0], d: b[1] - a[1], h: b[2] - a[2], bevel: 0.0, segments: 1 });
        cutter.pos = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, a[2]];
        cutter.color = s.color;
        let mut source = s.clone();
        source.id = new_id();
        // Boş dilimler (ör. halkanın ortası) atlanır.
        if let Ok(mut part) = boolean(new_id(), BoolOp::Intersection, vec![source, cutter]) {
            part.name = format!("{} · parça {}", s.name, i + 1);
            part.color = s.color;
            out.push(part);
        }
    }
    Ok(out)
}

/// Görünür cisimlerin üçgenleri: (ad, üçgenler). Sağ elli eksene (y yukarı plan yönü) çevrilmiştir.
fn export_meshes(solids: &[Solid]) -> Vec<(String, Vec<[P3; 3]>)> {
    solids
        .iter()
        .filter(|s| s.visible)
        .map(|s| {
            let tris = mesh::triangles(&s.mesh()).into_iter().map(|(t, _)| {
                let f = |p: P3| [p[0], -p[1], p[2]];
                [f(t[0]), f(t[2]), f(t[1])]
            });
            (s.name.clone(), tris.collect())
        })
        .collect()
}

/// Wavefront OBJ (mm).
pub fn to_obj(solids: &[Solid]) -> String {
    let mut out = String::from("# HomeCraft — Emrullah ALKAÇ (birim: mm, Z yukarı)\n");
    let mut n = 0;
    for (name, tris) in export_meshes(solids) {
        out.push_str(&format!("o {}\n", name.replace(char::is_whitespace, "_")));
        for t in tris {
            for p in t {
                out.push_str(&format!("v {:.3} {:.3} {:.3}\n", p[0], p[1], p[2]));
            }
            out.push_str(&format!("f {} {} {}\n", n + 1, n + 2, n + 3));
            n += 3;
        }
    }
    out
}

/// ASCII STL (mm), 3B baskı için.
pub fn to_stl(solids: &[Solid]) -> String {
    let mut out = String::from("solid evplani\n");
    for (_, tris) in export_meshes(solids) {
        for t in tris {
            let n = csg::cross(csg::sub(t[1], t[0]), csg::sub(t[2], t[0]));
            let l = csg::len(n).max(1e-12);
            out.push_str(&format!(" facet normal {:.6} {:.6} {:.6}\n  outer loop\n", n[0] / l, n[1] / l, n[2] / l));
            for p in t {
                out.push_str(&format!("   vertex {:.3} {:.3} {:.3}\n", p[0], p[1], p[2]));
            }
            out.push_str("  endloop\n endfacet\n");
        }
    }
    out.push_str("endsolid evplani\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::pt;

    fn solid(shape: Shape) -> Solid {
        Solid::new(1, "s".into(), shape)
    }
    fn cube(a: f64) -> Solid {
        solid(Shape::Box { w: a, d: a, h: a, bevel: 0.0, segments: 1 })
    }
    fn check(s: &Solid) -> f64 {
        let t = mesh::triangles(&s.mesh());
        assert!(!t.is_empty(), "{}", s.shape.label());
        assert!(mesh::is_closed(&t), "{} açık ağ", s.shape.label());
        mesh::volume(&t)
    }

    #[test]
    fn temel_cisimler_kapali_ve_dogru_yonlu() {
        assert!((check(&cube(1000.0)) - 1e9).abs() < 1.0);
        for segments in [1, 4] {
            let v = check(&solid(Shape::Box { w: 1000.0, d: 600.0, h: 400.0, bevel: 50.0, segments }));
            assert!(v > 2.3e8 && v < 2.4e8, "{v}");
            check(&solid(Shape::Cylinder { r: 300.0, h: 500.0, sides: 32, bevel: 40.0, segments }));
            check(&solid(Shape::Cone { r: 300.0, r_top: 0.0, h: 500.0, sides: 4, bevel: 20.0, segments }));
            let l = vec![pt(0.0, 0.0), pt(2000.0, 0.0), pt(2000.0, 800.0), pt(800.0, 800.0), pt(800.0, 2000.0), pt(0.0, 2000.0)];
            let v = check(&solid(Shape::Extrude { points: l, h: 300.0, bevel: 30.0, segments }));
            assert!(v > 0.7e9 && v <= 0.768e9, "{v}");
        }
        assert!(check(&solid(Shape::Sphere { r: 500.0, sides: 24 })) > 4.9e8);
        assert!(check(&solid(Shape::Torus { r: 500.0, tube: 100.0, sides: 24 })) > 0.8e8);
    }

    #[test]
    fn boolean_hacimleri_dogru() {
        let a = cube(1000.0);
        let mut b = cube(1000.0);
        b.pos = [500.0, 0.0, 0.0];
        for (op, expected) in [(BoolOp::Union, 1.5e9), (BoolOp::Difference, 0.5e9), (BoolOp::Intersection, 0.5e9)] {
            let r = boolean(9, op, vec![a.clone(), b.clone()]).unwrap();
            let v = check(&r);
            assert!((v - expected).abs() < 1e3, "{op:?} {v}");
        }
        // Delik açma.
        let mut hole = solid(Shape::Cylinder { r: 200.0, h: 1400.0, sides: 32, bevel: 0.0, segments: 1 });
        hole.pos = [0.0, 0.0, -200.0];
        let drilled = boolean(9, BoolOp::Difference, vec![a.clone(), hole]).unwrap();
        let v = check(&drilled);
        assert!((v - (1e9 - 0.1249e9)).abs() < 2e6, "{v}");
        let mut far = cube(100.0);
        far.pos = [5000.0, 0.0, 0.0];
        assert!(boolean(9, BoolOp::Intersection, vec![a.clone(), far]).is_err());
        // Yuvarlatılmış cisimlerle de ağ kapalı kalır.
        let mut s = solid(Shape::Sphere { r: 450.0, sides: 20 });
        s.pos = [400.0, 300.0, 300.0];
        let rounded = solid(Shape::Box { w: 1000.0, d: 1000.0, h: 1000.0, bevel: 80.0, segments: 3 });
        for op in BoolOp::ALL {
            check(&boolean(9, op, vec![rounded.clone(), s.clone()]).unwrap());
        }
    }

    #[test]
    fn dairesel_dizi_konum_ve_yonelim() {
        let mut s = cube(1000.0);
        s.pos = [3000.0, 0.0, 0.0];
        let c = rotated_copy(&s, [0.0; 3], 2, 90.0, true);
        assert!(csg::len(csg::sub(c.pos, [0.0, 3000.0, 0.0])) < 1e-6);
        assert!((c.rot[2] - 90.0).abs() < 1e-6 && c.rot[0].abs() < 1e-6);
        let keep = rotated_copy(&s, [0.0; 3], 2, 90.0, false);
        assert_eq!(keep.rot, [0.0; 3]);
        // Dönmüş bir cisimde X ekseni çevresi: dünya noktaları ayni dönüşle eşleşmeli.
        let mut t = cube(1000.0);
        t.pos = [0.0, 2000.0, 500.0];
        t.rot = [10.0, 20.0, 30.0];
        let r = rotated_copy(&t, [100.0, 200.0, 300.0], 0, 55.0, true);
        let m = rot_matrix(0, 55.0);
        for p in [[1.0, 2.0, 3.0], [-400.0, 250.0, 90.0]] {
            let w = t.apply(p);
            let v = csg::sub(w, [100.0, 200.0, 300.0]);
            let expect = csg::add([100.0, 200.0, 300.0], [0, 1, 2].map(|i| m[i][0] * v[0] + m[i][1] * v[1] + m[i][2] * v[2]));
            assert!(csg::len(csg::sub(r.apply(p), expect)) < 1e-6, "{:?} {:?}", r.apply(p), expect);
        }
    }

    #[test]
    fn bolme_ve_ayirma() {
        let mut id = 10;
        let mut next = || {
            id += 1;
            id
        };
        let parts = split(&cube(900.0), 0, 3, 30.0, &mut next).unwrap();
        assert_eq!(parts.len(), 3);
        let total: f64 = parts.iter().map(check).sum();
        assert!((total - (900.0 - 60.0) * 900.0 * 900.0).abs() < 1e3, "{total}");
        let mut b = cube(200.0);
        b.pos = [700.0, 0.0, 0.0];
        let u = boolean(20, BoolOp::Union, vec![cube(1000.0), b.clone()]).unwrap();
        let back = separate(&u).unwrap();
        assert!(csg::len(csg::sub(back[1].pos, b.pos)) < 1e-6);
    }

    #[test]
    fn rastgele_boolean_islemleri_kapali_ag_verir() {
        let mut seed = 7u64;
        let mut rnd = move |lo: f64, hi: f64| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            lo + (seed >> 40) as f64 / (1u64 << 24) as f64 * (hi - lo)
        };
        let mut bad = Vec::new();
        for i in 0..90 {
            let shape = |k: usize| match k % 5 {
                0 => Shape::Box { w: 900.0, d: 700.0, h: 800.0, bevel: if i % 2 == 0 { 0.0 } else { 60.0 }, segments: 2 },
                1 => Shape::Cylinder { r: 350.0, h: 900.0, sides: 24, bevel: 30.0, segments: 1 },
                2 => Shape::Sphere { r: 450.0, sides: 16 },
                3 => Shape::Cone { r: 450.0, r_top: 100.0, h: 900.0, sides: 20, bevel: 0.0, segments: 1 },
                _ => Shape::Torus { r: 450.0, tube: 120.0, sides: 20 },
            };
            let a = solid(shape(i));
            let mut b = solid(shape(i / 5 + 1));
            b.pos = [rnd(-500.0, 500.0), rnd(-500.0, 500.0), rnd(-300.0, 500.0)];
            b.rot = [rnd(0.0, 90.0), rnd(0.0, 90.0), rnd(0.0, 90.0)];
            for op in BoolOp::ALL {
                if let Ok(r) = boolean(9, op, vec![a.clone(), b.clone()]) {
                    let t = mesh::triangles(&r.mesh());
                    if !mesh::is_closed(&t) || mesh::volume(&t) <= 0.0 {
                        bad.push((i, op));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{} hatalı: {:?}", bad.len(), bad);
    }

    #[test]
    fn aynalama_ve_disa_aktarma() {
        let mut s = solid(Shape::Box { w: 100.0, d: 200.0, h: 300.0, bevel: 0.0, segments: 1 });
        s.scale = [-1.0, 1.0, 1.0];
        s.rot = [0.0, 0.0, 90.0];
        assert!((check(&s) - 6e6).abs() < 1.0);
        let (lo, hi) = s.bounds().unwrap();
        assert!((hi[0] - lo[0] - 200.0).abs() < 1e-6);
        assert_eq!(to_stl(std::slice::from_ref(&s)).matches("endfacet").count(), 12);
        assert_eq!(to_obj(&[s]).lines().filter(|l| l.starts_with("f ")).count(), 12);
    }
}
