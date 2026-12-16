//! Düzenlenebilir çokgen ağ: köşe, kenar ve yüz işlemleri.
//! Yüzler dışarıdan bakınca saat yönünün tersine dizilir (kapalı ağda hacim pozitif).

use super::csg::{self, Poly, P3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MeshData {
    pub verts: Vec<P3>,
    pub faces: Vec<Vec<u32>>,
}

pub type Edge = (u32, u32);

pub fn edge(a: u32, b: u32) -> Edge {
    (a.min(b), a.max(b))
}

fn key(p: P3) -> (i64, i64, i64) {
    let q = |v: f64| (v * 100.0).round() as i64;
    (q(p[0]), q(p[1]), q(p[2]))
}

fn unit(v: P3) -> P3 {
    let l = csg::len(v);
    if l < 1e-12 {
        [0.0, 0.0, 1.0]
    } else {
        csg::mul(v, 1.0 / l)
    }
}

impl MeshData {
    /// Çokgen listesinden köşeleri birleştirerek ağ kurar.
    pub fn from_polys(polys: &[Poly]) -> MeshData {
        let mut m = MeshData::default();
        let mut index: HashMap<(i64, i64, i64), u32> = HashMap::new();
        for poly in polys {
            let mut f: Vec<u32> = Vec::new();
            for p in &poly.pts {
                let id = *index.entry(key(*p)).or_insert_with(|| {
                    m.verts.push(*p);
                    m.verts.len() as u32 - 1
                });
                if f.last() != Some(&id) {
                    f.push(id);
                }
            }
            while f.len() > 1 && f.first() == f.last() {
                f.pop();
            }
            if f.len() >= 3 {
                m.faces.push(f);
            }
        }
        m.cleanup();
        m
    }

    /// Her yüz yelpaze üçgenlerine bölünür (düzlemsel olmayan yüzler de güvenle çizilir).
    pub fn to_polys(&self, color: [u8; 3]) -> Vec<Poly> {
        let mut out = Vec::new();
        for f in &self.faces {
            let p = |i: usize| self.verts[f[i] as usize];
            for i in 1..f.len().saturating_sub(1) {
                let t = [p(0), p(i), p(i + 1)];
                if csg::len(csg::cross(csg::sub(t[1], t[0]), csg::sub(t[2], t[0]))) > 1e-6 {
                    out.push(Poly { pts: t.to_vec(), color });
                }
            }
        }
        out
    }

    pub fn face_normal(&self, f: usize) -> P3 {
        let face = &self.faces[f];
        let mut n = [0.0; 3];
        for i in 0..face.len() {
            let (a, b) = (self.verts[face[i] as usize], self.verts[face[(i + 1) % face.len()] as usize]);
            n[0] += (a[1] - b[1]) * (a[2] + b[2]);
            n[1] += (a[2] - b[2]) * (a[0] + b[0]);
            n[2] += (a[0] - b[0]) * (a[1] + b[1]);
        }
        unit(n)
    }

    pub fn face_center(&self, f: usize) -> P3 {
        let face = &self.faces[f];
        let sum = face.iter().fold([0.0; 3], |s, v| csg::add(s, self.verts[*v as usize]));
        csg::mul(sum, 1.0 / face.len().max(1) as f64)
    }

    /// Tekil kenarlar (ilk görülme sırasıyla).
    pub fn edges(&self) -> Vec<Edge> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for f in &self.faces {
            for i in 0..f.len() {
                let e = edge(f[i], f[(i + 1) % f.len()]);
                if seen.insert(e) {
                    out.push(e);
                }
            }
        }
        out
    }

    pub fn edge_faces(&self) -> HashMap<Edge, Vec<usize>> {
        let mut map: HashMap<Edge, Vec<usize>> = HashMap::new();
        for (fi, f) in self.faces.iter().enumerate() {
            for i in 0..f.len() {
                map.entry(edge(f[i], f[(i + 1) % f.len()])).or_default().push(fi);
            }
        }
        map
    }

    /// Bozuk yüzleri atar, kullanılmayan köşeleri siler. Dönen liste eski köşe -> yeni köşe eşlemesidir.
    pub fn cleanup(&mut self) -> Vec<Option<u32>> {
        for f in &mut self.faces {
            let mut v: Vec<u32> = Vec::with_capacity(f.len());
            for id in f.iter() {
                if v.last() != Some(id) {
                    v.push(*id);
                }
            }
            while v.len() > 1 && v.first() == v.last() {
                v.pop();
            }
            *f = v;
        }
        self.faces.retain(|f| f.len() >= 3 && f.iter().collect::<HashSet<_>>().len() == f.len());
        let mut used = vec![false; self.verts.len()];
        for f in &self.faces {
            for v in f {
                used[*v as usize] = true;
            }
        }
        let mut map = vec![None; self.verts.len()];
        let mut verts = Vec::new();
        for (i, u) in used.iter().enumerate() {
            if *u {
                map[i] = Some(verts.len() as u32);
                verts.push(self.verts[i]);
            }
        }
        for f in &mut self.faces {
            for v in f.iter_mut() {
                *v = map[*v as usize].unwrap();
            }
        }
        self.verts = verts;
        map
    }

    fn prune_unused(&mut self) {
        let mut used = vec![false; self.verts.len()];
        for f in &self.faces {
            for v in f {
                used[*v as usize] = true;
            }
        }
        let mut map = vec![0u32; self.verts.len()];
        let mut verts = Vec::new();
        for (i, u) in used.iter().enumerate() {
            if *u {
                map[i] = verts.len() as u32;
                verts.push(self.verts[i]);
            }
        }
        for f in &mut self.faces {
            for v in f.iter_mut() {
                *v = map[*v as usize];
            }
        }
        self.verts = verts;
    }

    /// Seçili yüzleri normali boyunca `dist` kadar çıkarır; yan duvarlar eklenir. Yüz sıraları korunur.
    pub fn extrude_faces(&mut self, sel: &[usize], dist: f64) -> Vec<usize> {
        let sel: Vec<usize> = sel.iter().copied().filter(|f| *f < self.faces.len()).collect();
        if sel.is_empty() || dist == 0.0 {
            return sel;
        }
        let mut normals: BTreeMap<u32, P3> = BTreeMap::new();
        for f in &sel {
            let n = self.face_normal(*f);
            for v in &self.faces[*f] {
                let e = normals.entry(*v).or_insert([0.0; 3]);
                *e = csg::add(*e, n);
            }
        }
        let mut new_id: HashMap<u32, u32> = HashMap::new();
        for (v, n) in &normals {
            let p = csg::add(self.verts[*v as usize], csg::mul(unit(*n), dist));
            self.verts.push(p);
            new_id.insert(*v, self.verts.len() as u32 - 1);
        }
        let mut directed: HashSet<(u32, u32)> = HashSet::new();
        for f in &sel {
            let face = &self.faces[*f];
            for i in 0..face.len() {
                directed.insert((face[i], face[(i + 1) % face.len()]));
            }
        }
        let mut sides = Vec::new();
        for f in &sel {
            let face = self.faces[*f].clone();
            for i in 0..face.len() {
                let (a, b) = (face[i], face[(i + 1) % face.len()]);
                if !directed.contains(&(b, a)) {
                    sides.push(vec![a, b, new_id[&b], new_id[&a]]);
                }
            }
        }
        for f in &sel {
            for v in &mut self.faces[*f] {
                *v = new_id[v];
            }
        }
        self.faces.extend(sides);
        self.prune_unused();
        sel
    }

    /// Her seçili yüzün içine, kenarlardan `amount` kadar küçük bir yüz açar.
    pub fn inset_faces(&mut self, sel: &[usize], amount: f64) -> Vec<usize> {
        let sel: Vec<usize> = sel.iter().copied().filter(|f| *f < self.faces.len()).collect();
        let mut extra = Vec::new();
        for f in &sel {
            let c = self.face_center(*f);
            let face = self.faces[*f].clone();
            let mut ring = Vec::new();
            for v in &face {
                let p = self.verts[*v as usize];
                let d = csg::sub(c, p);
                let l = csg::len(d).max(1e-9);
                let t = (amount / l).clamp(0.0, 0.9);
                self.verts.push(csg::add(p, csg::mul(d, t)));
                ring.push(self.verts.len() as u32 - 1);
            }
            for i in 0..face.len() {
                let j = (i + 1) % face.len();
                extra.push(vec![face[i], face[j], ring[j], ring[i]]);
            }
            self.faces[*f] = ring;
        }
        self.faces.extend(extra);
        sel
    }

    pub fn delete_faces(&mut self, sel: &[usize]) {
        let set: HashSet<usize> = sel.iter().copied().collect();
        let mut i = 0;
        self.faces.retain(|_| {
            i += 1;
            !set.contains(&(i - 1))
        });
        self.prune_unused();
    }

    pub fn flip_faces(&mut self, sel: &[usize]) {
        for f in sel {
            if let Some(face) = self.faces.get_mut(*f) {
                face.reverse();
            }
        }
    }

    /// Seçili yüzleri merkez ve kenar ortalarından dörde (n köşeliyse n parçaya) böler.
    pub fn subdivide_faces(&mut self, sel: &[usize]) -> Vec<usize> {
        let set: HashSet<usize> = sel.iter().copied().collect();
        let mut mids: HashMap<Edge, u32> = HashMap::new();
        for f in &set {
            if let Some(face) = self.faces.get(*f).cloned() {
                for i in 0..face.len() {
                    let (a, b) = (face[i], face[(i + 1) % face.len()]);
                    mids.entry(edge(a, b)).or_insert_with(|| {
                        let p = csg::mul(csg::add(self.verts[a as usize], self.verts[b as usize]), 0.5);
                        self.verts.push(p);
                        self.verts.len() as u32 - 1
                    });
                }
            }
        }
        let old = std::mem::take(&mut self.faces);
        let mut chosen = Vec::new();
        for (fi, face) in old.iter().enumerate() {
            if set.contains(&fi) {
                let sum = face.iter().fold([0.0; 3], |s, v| csg::add(s, self.verts[*v as usize]));
                self.verts.push(csg::mul(sum, 1.0 / face.len() as f64));
                let c = self.verts.len() as u32 - 1;
                let n = face.len();
                for i in 0..n {
                    let prev = mids[&edge(face[(i + n - 1) % n], face[i])];
                    let next = mids[&edge(face[i], face[(i + 1) % n])];
                    chosen.push(self.faces.len());
                    self.faces.push(vec![face[i], next, c, prev]);
                }
            } else {
                let mut v = Vec::with_capacity(face.len() * 2);
                for i in 0..face.len() {
                    v.push(face[i]);
                    if let Some(m) = mids.get(&edge(face[i], face[(i + 1) % face.len()])) {
                        v.push(*m);
                    }
                }
                self.faces.push(v);
            }
        }
        chosen
    }

    /// Kenarları ortadan böler; yeni köşelerin numaralarını verir.
    pub fn split_edges(&mut self, edges: &[Edge]) -> Vec<u32> {
        let mut mids: HashMap<Edge, u32> = HashMap::new();
        let mut order = Vec::new();
        for e in edges {
            if mids.contains_key(e) || e.0 as usize >= self.verts.len() || e.1 as usize >= self.verts.len() {
                continue;
            }
            let p = csg::mul(csg::add(self.verts[e.0 as usize], self.verts[e.1 as usize]), 0.5);
            self.verts.push(p);
            let id = self.verts.len() as u32 - 1;
            mids.insert(*e, id);
            order.push(id);
        }
        for face in &mut self.faces {
            let mut v = Vec::with_capacity(face.len() + 2);
            for i in 0..face.len() {
                v.push(face[i]);
                if let Some(m) = mids.get(&edge(face[i], face[(i + 1) % face.len()])) {
                    v.push(*m);
                }
            }
            *face = v;
        }
        order
    }

    /// Kenara komşu yüzleri siler.
    pub fn delete_edges(&mut self, edges: &[Edge]) {
        let set: HashSet<Edge> = edges.iter().copied().collect();
        let mut keep = Vec::new();
        for f in &self.faces {
            let touches = (0..f.len()).any(|i| set.contains(&edge(f[i], f[(i + 1) % f.len()])));
            if !touches {
                keep.push(f.clone());
            }
        }
        self.faces = keep;
        self.prune_unused();
    }

    pub fn delete_vertices(&mut self, verts: &[u32]) {
        let set: HashSet<u32> = verts.iter().copied().collect();
        self.faces.retain(|f| !f.iter().any(|v| set.contains(v)));
        self.prune_unused();
    }

    /// Köşeleri ağırlık merkezinde birleştirir (kenar büzme dahil). Yeni köşenin numarasını verir.
    pub fn merge_vertices(&mut self, verts: &[u32]) -> Option<u32> {
        self.merge_vertices_map(verts).0
    }

    /// `merge_vertices` ve eski köşe -> yeni köşe eşlemesi.
    pub fn merge_vertices_map(&mut self, verts: &[u32]) -> (Option<u32>, Vec<Option<u32>>) {
        let identity = |n: usize| (0..n as u32).map(Some).collect::<Vec<_>>();
        let list: Vec<u32> = verts.iter().copied().filter(|v| (*v as usize) < self.verts.len()).collect();
        let Some(&first) = list.first() else { return (None, identity(self.verts.len())) };
        let sum = list.iter().fold([0.0; 3], |s, v| csg::add(s, self.verts[*v as usize]));
        self.verts[first as usize] = csg::mul(sum, 1.0 / list.len() as f64);
        let set: HashSet<u32> = list.iter().copied().collect();
        for f in &mut self.faces {
            for v in f.iter_mut() {
                if set.contains(v) {
                    *v = first;
                }
            }
        }
        let map = self.cleanup();
        (map[first as usize], map)
    }

    /// Köşeleri keser (pah): her köşe yerine, komşu kenarlar üzerinde `d` uzaklıkta yeni bir yüz oluşur.
    pub fn chamfer_vertices(&mut self, verts: &[u32], d: f64) -> usize {
        let mut done = 0;
        for v in verts {
            if self.chamfer_one(*v, d) {
                done += 1;
            }
        }
        self.prune_unused();
        done
    }

    fn chamfer_one(&mut self, v: u32, d: f64) -> bool {
        let users: Vec<usize> = (0..self.faces.len()).filter(|i| self.faces[*i].contains(&v)).collect();
        if users.len() < 3 {
            return false;
        }
        let mut pts: HashMap<u32, u32> = HashMap::new(); // komşu köşe -> yeni köşe
        let origin = self.verts[v as usize];
        let mut newface: Vec<(u32, u32, u32)> = Vec::new(); // (yüz, q_prev, q_next)
        let mut cut = |this: &mut MeshData, other: u32| -> u32 {
            *pts.entry(other).or_insert_with(|| {
                let o = this.verts[other as usize];
                let dir = csg::sub(o, origin);
                let l = csg::len(dir).max(1e-9);
                this.verts.push(csg::add(origin, csg::mul(dir, (d / l).min(0.45))));
                this.verts.len() as u32 - 1
            })
        };
        for fi in &users {
            let face = self.faces[*fi].clone();
            let i = face.iter().position(|x| *x == v).unwrap();
            let (p, n) = (face[(i + face.len() - 1) % face.len()], face[(i + 1) % face.len()]);
            let (qp, qn) = (cut(self, p), cut(self, n));
            let mut out = Vec::with_capacity(face.len() + 1);
            for (k, id) in face.iter().enumerate() {
                if k == i {
                    out.push(qp);
                    out.push(qn);
                } else {
                    out.push(*id);
                }
            }
            self.faces[*fi] = out;
            newface.push((*fi as u32, qp, qn));
        }
        // Kapak: q_next -> q_prev zinciri.
        let next: HashMap<u32, u32> = newface.iter().map(|(_, qp, qn)| (*qn, *qp)).collect();
        let Some(&start) = next.keys().next() else { return true };
        let mut loop_pts = vec![start];
        let mut cur = next[&start];
        while cur != start && loop_pts.len() <= next.len() {
            loop_pts.push(cur);
            match next.get(&cur) {
                Some(n) => cur = *n,
                None => return true,
            }
        }
        if loop_pts.len() >= 3 && cur == start {
            self.faces.push(loop_pts);
        }
        true
    }

    /// Tüm yüzleri böler.
    pub fn subdivide_all(&mut self) {
        let all: Vec<usize> = (0..self.faces.len()).collect();
        self.subdivide_faces(&all);
    }
}

/// Seçimdeki köşelerin sınır kutusu merkezi / ağırlık merkezi.
pub fn centroid(points: &[P3]) -> P3 {
    if points.is_empty() {
        return [0.0; 3];
    }
    csg::mul(points.iter().fold([0.0; 3], |s, p| csg::add(s, *p)), 1.0 / points.len() as f64)
}

pub fn sorted<T: Ord + Clone>(set: &BTreeSet<T>) -> Vec<T> {
    set.iter().cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solid::mesh;

    fn cube() -> MeshData {
        MeshData::from_polys(&mesh::cuboid(1000.0, 1000.0, 1000.0, 0.0, 1, [1, 2, 3]))
    }
    fn vol(m: &MeshData) -> f64 {
        let t = mesh::triangles(&m.to_polys([0; 3]));
        assert!(mesh::is_closed(&t), "açık ağ");
        mesh::volume(&t)
    }
    fn top(m: &MeshData) -> usize {
        (0..m.faces.len()).find(|f| m.face_normal(*f)[2] > 0.9).unwrap()
    }

    #[test]
    fn kutu_agi() {
        let m = cube();
        assert_eq!((m.verts.len(), m.faces.len(), m.edges().len()), (8, 6, 12));
        assert!((vol(&m) - 1e9).abs() < 1.0);
    }

    #[test]
    fn yuz_cikar_ve_iceri_ekle() {
        let mut m = cube();
        let t = top(&m);
        let sel = m.extrude_faces(&[t], 500.0);
        assert_eq!((m.verts.len(), m.faces.len()), (12, 10));
        assert!((vol(&m) - 1.5e9).abs() < 1.0);
        m.extrude_faces(&sel, -1200.0);
        assert!((vol(&m) - 0.3e9).abs() < 1.0, "{}", vol(&m));
        let mut m = cube();
        let t = top(&m);
        let sel = m.inset_faces(&[t], 200.0);
        assert_eq!(m.faces.len(), 10);
        let n = m.extrude_faces(&sel, -300.0);
        assert!(vol(&m) < 1e9 && !n.is_empty());
    }

    #[test]
    fn bolme_silme_birlestirme() {
        let mut m = cube();
        let t = top(&m);
        let new = m.subdivide_faces(&[t]);
        assert_eq!(new.len(), 4);
        assert!((vol(&m) - 1e9).abs() < 1.0);
        let mut m = cube();
        let e = m.edges()[0];
        assert_eq!(m.split_edges(&[e]).len(), 1);
        assert_eq!(m.verts.len(), 9);
        assert!((vol(&m) - 1e9).abs() < 1.0);
        let mut m = cube();
        let t = top(&m);
        m.delete_faces(&[t]);
        assert_eq!(m.faces.len(), 5);
        let mut m = cube();
        let e = m.edges()[0];
        let v = m.merge_vertices(&[e.0, e.1]);
        assert!(v.is_some() && m.verts.len() == 7);
        let mut m = cube();
        m.subdivide_all();
        assert_eq!(m.faces.len(), 24);
        assert!((vol(&m) - 1e9).abs() < 1.0);
    }

    #[test]
    fn kose_pahi() {
        let mut m = cube();
        let n = m.chamfer_vertices(&[0], 200.0);
        assert_eq!(n, 1);
        assert_eq!(m.faces.len(), 7);
        let expected = 1e9 - 200.0f64.powi(3) / 6.0;
        assert!((vol(&m) - expected).abs() < 1.0, "{}", vol(&m));
    }
}
