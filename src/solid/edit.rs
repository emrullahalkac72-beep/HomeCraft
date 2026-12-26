//! Düzenlenebilir çokgen ağ: köşe, kenar ve yüz işlemleri.
//! Yüzler dışarıdan bakınca saat yönünün tersine dizilir (kapalı ağda hacim pozitif).

use super::csg::{self, Poly, P3};
use crate::finish::Finish;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MeshData {
    pub verts: Vec<P3>,
    pub faces: Vec<Vec<u32>>,
    /// Yüz başına malzeme (boş veya kısa ise kalanlar cismin malzemesini kullanır).
    #[serde(default)]
    pub face_finish: Vec<Option<Finish>>,
    /// Çok çözünürlüklü (Multires) veri; yoksa `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub multires: Option<Box<super::multires::Multires>>,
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

/// Kulak kesme: basit (içbükey olabilen) çokgeni üçgenlere böler; köşe sıralarını verir.
/// Çokgenin yönü (saat yönü/tersi) fark etmez; üçgenler çokgenle aynı yönde döner.
pub fn ear_clip(p2: &[(f64, f64)]) -> Vec<[usize; 3]> {
    let n = p2.len();
    if n < 3 {
        return Vec::new();
    }
    let area: f64 = (0..n).map(|i| p2[i].0 * p2[(i + 1) % n].1 - p2[(i + 1) % n].0 * p2[i].1).sum();
    let s = if area >= 0.0 { 1.0 } else { -1.0 };
    let cr = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| s * ((b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0));
    let mut idx: Vec<usize> = (0..n).collect();
    let mut out = Vec::new();
    while idx.len() > 3 {
        let m = idx.len();
        let mut pick = None;
        for i in 0..m {
            let (a, b, c) = (idx[(i + m - 1) % m], idx[i], idx[(i + 1) % m]);
            let cross = cr(p2[a], p2[b], p2[c]);
            let scale = ((p2[b].0 - p2[a].0).hypot(p2[b].1 - p2[a].1) * (p2[c].0 - p2[b].0).hypot(p2[c].1 - p2[b].1)).max(1e-12);
            if cross.abs() < 1e-9 * scale {
                pick = Some((i, false)); // doğrusal köşe: üçgen üretmeden at
                break;
            }
            if cross < 0.0 {
                continue;
            }
            let inside = idx.iter().any(|&k| {
                let same = |q: usize| (p2[q].0 - p2[k].0).abs() < 1e-9 && (p2[q].1 - p2[k].1).abs() < 1e-9;
                k != a && k != b && k != c && !same(a) && !same(b) && !same(c) && cr(p2[a], p2[b], p2[k]) > -1e-9 && cr(p2[b], p2[c], p2[k]) > -1e-9 && cr(p2[c], p2[a], p2[k]) > -1e-9
            });
            if !inside {
                pick = Some((i, true));
                break;
            }
        }
        let (i, emit) = pick.unwrap_or((0, true));
        let (a, b, c) = (idx[(i + m - 1) % m], idx[i], idx[(i + 1) % m]);
        if emit {
            out.push([a, b, c]);
        }
        idx.remove(i);
    }
    out.push([idx[0], idx[1], idx[2]]);
    out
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
        m.merge_coplanar();
        m
    }

    /// Her yüz yelpaze üçgenlerine bölünür (düzlemsel olmayan yüzler de güvenle çizilir).
    pub fn to_polys(&self, color: [u8; 3]) -> Vec<Poly> {
        self.polys_indexed(color).into_iter().map(|(p, _)| p).collect()
    }

    /// `to_polys` ile aynı sırada; her üçgenin ait olduğu yüzü de verir.
    pub fn polys_indexed(&self, color: [u8; 3]) -> Vec<(Poly, usize)> {
        let mut out = Vec::new();
        for fi in 0..self.faces.len() {
            for tri in self.face_triangles(fi) {
                let t = tri.map(|v| self.verts[v as usize]);
                if csg::len(csg::cross(csg::sub(t[1], t[0]), csg::sub(t[2], t[0]))) > 1e-6 {
                    out.push((Poly { pts: t.to_vec(), color }, fi));
                }
            }
        }
        out
    }

    pub fn finish_of(&self, f: usize) -> Option<Finish> {
        self.face_finish.get(f).copied().flatten()
    }

    /// Seçili yüzlere malzeme atar (`None`: cismin malzemesine döner).
    pub fn set_finish(&mut self, faces: &[usize], finish: Option<Finish>) {
        self.face_finish.resize(self.faces.len(), None);
        for f in faces {
            if *f < self.faces.len() {
                self.face_finish[*f] = finish;
            }
        }
        if self.face_finish.iter().all(|x| x.is_none()) {
            self.face_finish.clear();
        }
    }

    /// Yüz yapısı değiştikten sonra eski ağın yüz malzemelerini yeni yüzlere aktarır.
    pub fn inherit_finish(&mut self, old: &MeshData) {
        if old.face_finish.iter().all(|f| f.is_none()) {
            self.face_finish.clear();
            return;
        }
        let n = self.faces.len();
        if n == old.faces.len() {
            self.face_finish = (0..n).map(|f| old.finish_of(f)).collect();
            return;
        }
        let mut out = vec![None; n];
        for (i, slot) in out.iter_mut().enumerate() {
            let (nn, c) = (self.face_normal(i), self.face_center(i));
            let mut best: Option<(f64, usize)> = None;
            for j in 0..old.faces.len() {
                let nj = old.face_normal(j);
                if csg::dot(nn, nj) < 0.99 {
                    continue;
                }
                let cj = old.face_center(j);
                let off = csg::dot(csg::sub(c, cj), nj);
                let p = csg::sub(c, csg::mul(nj, off));
                if old.inside_face(j, p, nj) && best.is_none_or(|(d, _)| off.abs() < d) {
                    best = Some((off.abs(), j));
                }
            }
            *slot = best.and_then(|(_, j)| old.finish_of(j));
        }
        self.face_finish = out;
    }

    /// Yüz düzlemindeki `p` noktası yüzün içinde mi?
    fn inside_face(&self, f: usize, p: P3, n: P3) -> bool {
        let drop = (0..3).max_by(|a, b| n[*a].abs().total_cmp(&n[*b].abs())).unwrap_or(2);
        let (i, j) = ((drop + 1) % 3, (drop + 2) % 3);
        let face = &self.faces[f];
        let mut inside = false;
        for k in 0..face.len() {
            let (a, b) = (self.verts[face[k] as usize], self.verts[face[(k + 1) % face.len()] as usize]);
            if (a[j] > p[j]) != (b[j] > p[j]) && p[i] < (b[i] - a[i]) * (p[j] - a[j]) / (b[j] - a[j]) + a[i] {
                inside = !inside;
            }
        }
        inside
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

    pub(super) fn prune_unused(&mut self) -> Vec<u32> {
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
        map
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

    /// Seçili kenarları komşu yüzlerin ortalama normali boyunca `dist` kadar çıkarır; araya kanat (yan yüz) eklenir.
    /// Dönüş: yeni kenarlar.
    pub fn extrude_edges(&mut self, sel: &[Edge], dist: f64) -> Vec<Edge> {
        let ef = self.edge_faces();
        let sel: Vec<Edge> = sel.iter().copied().filter(|e| ef.contains_key(e) && dist != 0.0).collect();
        if sel.is_empty() {
            return sel;
        }
        let mut normals: BTreeMap<u32, P3> = BTreeMap::new();
        for e in &sel {
            let mut n = [0.0; 3];
            for f in &ef[e] {
                n = csg::add(n, self.face_normal(*f));
            }
            for v in [e.0, e.1] {
                let acc = normals.entry(v).or_insert([0.0; 3]);
                *acc = csg::add(*acc, unit(n));
            }
        }
        let mut new_id: HashMap<u32, u32> = HashMap::new();
        for (v, n) in &normals {
            let p = csg::add(self.verts[*v as usize], csg::mul(unit(*n), dist));
            self.verts.push(p);
            new_id.insert(*v, self.verts.len() as u32 - 1);
        }
        let mut out = Vec::new();
        for e in &sel {
            // Kenarın ilk yüzündeki yönü, kanadın dışa bakan yönünü verir.
            let first = ef[e][0];
            let face = &self.faces[first];
            let mut dir = (e.0, e.1);
            for i in 0..face.len() {
                let (a, b) = (face[i], face[(i + 1) % face.len()]);
                if edge(a, b) == *e {
                    dir = (a, b);
                }
            }
            let (a, b) = dir;
            self.faces.push(vec![a, b, new_id[&b], new_id[&a]]);
            out.push(edge(new_id[&a], new_id[&b]));
        }
        out
    }

    /// Seçili köşeleri normal boyunca `dist` kadar çıkarılmış bir sivri uca çevirir (negatifse çukur).
    /// Yalnız kapalı (her yönden yüzle çevrili) köşeler işlenir. Dönüş: yeni uç köşeler.
    pub fn extrude_verts(&mut self, sel: &[u32], dist: f64) -> Vec<u32> {
        let mut tips = Vec::new();
        if dist == 0.0 {
            return tips;
        }
        for v in sel {
            let Some(around) = self.vertex_fan(*v) else { continue };
            let mut n = [0.0; 3];
            for (f, _, _) in &around {
                n = csg::add(n, self.face_normal(*f));
            }
            let tip = csg::add(self.verts[*v as usize], csg::mul(unit(n), dist));
            let origin = self.verts[*v as usize];
            // Komşu köşelerin yönünde kenar üzerinde halka noktaları.
            let mut ring: HashMap<u32, u32> = HashMap::new();
            for (_, p, q) in &around {
                for w in [*p, *q] {
                    ring.entry(w).or_insert_with(|| {
                        let d = csg::sub(self.verts[w as usize], origin);
                        self.verts.push(csg::add(origin, csg::mul(d, 0.3)));
                        self.verts.len() as u32 - 1
                    });
                }
            }
            self.verts.push(tip);
            let t = self.verts.len() as u32 - 1;
            let mut extra = Vec::new();
            for (f, p, q) in &around {
                let face = self.faces[*f].clone();
                let mut next = Vec::new();
                for id in face {
                    if id == *v {
                        next.push(ring[p]);
                        next.push(ring[q]);
                    } else {
                        next.push(id);
                    }
                }
                self.faces[*f] = next;
                extra.push(vec![ring[q], ring[p], t]);
            }
            self.faces.extend(extra);
            tips.push(t);
        }
        let map = self.prune_unused();
        tips.into_iter().map(|t| map[t as usize]).collect()
    }

    /// Köşeyi çevreleyen yüzler: (yüz, önceki köşe, sonraki köşe). Halka kapalı değilse `None`.
    fn vertex_fan(&self, v: u32) -> Option<Vec<(usize, u32, u32)>> {
        let mut all = Vec::new();
        for (fi, f) in self.faces.iter().enumerate() {
            if let Some(k) = f.iter().position(|x| *x == v) {
                all.push((fi, f[(k + f.len() - 1) % f.len()], f[(k + 1) % f.len()]));
            }
        }
        if all.len() < 3 {
            return None;
        }
        let mut ordered = vec![all[0]];
        while ordered.len() < all.len() {
            let q = ordered.last()?.2;
            let next = all.iter().find(|(_, p, _)| *p == q)?;
            if ordered.iter().any(|o| o.0 == next.0) {
                return None;
            }
            ordered.push(*next);
        }
        (ordered.last()?.2 == ordered[0].1).then_some(ordered)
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

    /// Bitişik yüzlerin dış sınırını tek halka olarak verir (yüz yönü korunur).
    pub(crate) fn boundary_ring(&self, set: &BTreeSet<usize>) -> Result<Vec<u32>, String> {
        let mut directed: HashSet<(u32, u32)> = HashSet::new();
        for f in set {
            let face = &self.faces[*f];
            for i in 0..face.len() {
                directed.insert((face[i], face[(i + 1) % face.len()]));
            }
        }
        let boundary: Vec<(u32, u32)> = directed.iter().copied().filter(|(a, b)| !directed.contains(&(*b, *a))).collect();
        if boundary.is_empty() {
            return Err("Seçili yüzler kapalı bir yüzey oluşturuyor; birleştirilemez.".into());
        }
        let mut next: HashMap<u32, u32> = HashMap::new();
        for (a, b) in &boundary {
            if next.insert(*a, *b).is_some() {
                return Err("Seçili yüzler yalnızca bir köşede değiyor; kenar boyunca bitişik olmalı.".into());
            }
        }
        let start = boundary.iter().map(|e| e.0).min().unwrap();
        let mut ring = vec![start];
        let mut cur = next[&start];
        while cur != start {
            ring.push(cur);
            cur = *next.get(&cur).ok_or("Seçili yüzlerin sınırı kapalı bir halka oluşturmuyor.")?;
            if ring.len() > boundary.len() {
                return Err("Seçili yüzlerin sınırı kapalı bir halka oluşturmuyor.".into());
            }
        }
        if ring.len() != boundary.len() {
            return Err("Seçili yüzler birbirine bitişik değil ya da ortada delik kalıyor.".into());
        }
        Ok(ring)
    }

    /// Bir yüzün üçgenleri (içbükey çokgenler için kulak kesme); köşe numaraları verilir.
    pub fn face_triangles(&self, f: usize) -> Vec<[u32; 3]> {
        let face = &self.faces[f];
        let n = face.len();
        if n < 3 {
            return Vec::new();
        }
        if n == 3 {
            return vec![[face[0], face[1], face[2]]];
        }
        let pts: Vec<P3> = face.iter().map(|v| self.verts[*v as usize]).collect();
        let nrm = self.face_normal(f);
        let mut u = csg::sub(pts[1], pts[0]);
        u = unit(csg::sub(u, csg::mul(nrm, csg::dot(u, nrm))));
        let v = csg::cross(nrm, u);
        let p2: Vec<(f64, f64)> = pts.iter().map(|p| (csg::dot(csg::sub(*p, pts[0]), u), csg::dot(csg::sub(*p, pts[0]), v))).collect();
        ear_clip(&p2).into_iter().map(|t| [face[t[0]], face[t[1]], face[t[2]]]).collect()
    }

    /// Kenar komşu ve aynı düzlemdeki yüzleri tek çokgen yüzde birleştirir
    /// (üçgenlenmiş kapak/duvarları sadeleştirir). Birleştirilen yüz sayısını döndürür.
    pub fn merge_coplanar(&mut self) -> usize {
        let n = self.faces.len();
        let normals: Vec<P3> = (0..n).map(|f| self.face_normal(f)).collect();
        let origin: Vec<P3> = (0..n).map(|f| self.verts[self.faces[f][0] as usize]).collect();
        let mut directed: HashMap<(u32, u32), usize> = HashMap::new();
        for (fi, face) in self.faces.iter().enumerate() {
            for i in 0..face.len() {
                directed.insert((face[i], face[(i + 1) % face.len()]), fi);
            }
        }
        let mut parent: Vec<usize> = (0..n).collect();
        fn find(p: &mut Vec<usize>, x: usize) -> usize {
            let mut r = x;
            while p[r] != r {
                r = p[r];
            }
            let mut c = x;
            while p[c] != r {
                let nx = p[c];
                p[c] = r;
                c = nx;
            }
            r
        }
        for (fi, face) in self.faces.iter().enumerate() {
            for i in 0..face.len() {
                if let Some(&g) = directed.get(&(face[(i + 1) % face.len()], face[i])) {
                    if g != fi && csg::dot(normals[fi], normals[g]) > 1.0 - 1e-9 && csg::dot(normals[fi], csg::sub(origin[g], origin[fi])).abs() < 0.01 {
                        let (a, b) = (find(&mut parent, fi), find(&mut parent, g));
                        parent[a] = b;
                    }
                }
            }
        }
        let mut groups: HashMap<usize, BTreeSet<usize>> = HashMap::new();
        for f in 0..n {
            let r = find(&mut parent, f);
            groups.entry(r).or_default().insert(f);
        }
        let mut removed: HashSet<usize> = HashSet::new();
        let mut rings: Vec<Vec<u32>> = Vec::new();
        let mut keys: Vec<usize> = groups.keys().copied().collect();
        keys.sort();
        for k in keys {
            let set = &groups[&k];
            if set.len() < 2 {
                continue;
            }
            if let Ok(ring) = self.boundary_ring(set) {
                removed.extend(set.iter().copied());
                rings.push(ring);
            }
        }
        if rings.is_empty() {
            return 0;
        }
        let merged = removed.len();
        let mut faces: Vec<Vec<u32>> = self.faces.iter().enumerate().filter(|(i, _)| !removed.contains(i)).map(|(_, f)| f.clone()).collect();
        faces.extend(rings);
        self.faces = faces;
        self.cleanup();
        merged
    }

    /// Bitişik, aynı düzlemdeki yüzleri tek yüzde birleştirir (`subdivide_faces`ın tersi).
    /// Yeni yüzün sırasını döndürür; köşe numaraları değişebilir (kullanılmayanlar silinir).
    pub fn merge_faces(&mut self, sel: &[usize]) -> Result<usize, String> {
        let set: BTreeSet<usize> = sel.iter().copied().filter(|f| *f < self.faces.len()).collect();
        if set.len() < 2 {
            return Err("Birleştirmek için en az iki bitişik yüz seçin.".into());
        }
        let ring = self.boundary_ring(&set)?;
        // Düzlemsellik: Newell normaline uzaklık.
        let pts: Vec<P3> = ring.iter().map(|v| self.verts[*v as usize]).collect();
        let mut n = [0.0; 3];
        for i in 0..pts.len() {
            let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
            n[0] += (a[1] - b[1]) * (a[2] + b[2]);
            n[1] += (a[2] - b[2]) * (a[0] + b[0]);
            n[2] += (a[0] - b[0]) * (a[1] + b[1]);
        }
        let n = unit(n);
        let c = centroid(&pts);
        let extent = pts.iter().map(|p| csg::len(csg::sub(*p, c))).fold(0.0, f64::max);
        if pts.iter().any(|p| csg::dot(csg::sub(*p, c), n).abs() > 0.5 + extent * 0.002) {
            return Err("Seçili yüzler aynı düzlemde değil; birleştirilemez.".into());
        }
        let mut faces: Vec<Vec<u32>> = self.faces.iter().enumerate().filter(|(i, _)| !set.contains(i)).map(|(_, f)| f.clone()).collect();
        faces.push(ring);
        self.faces = faces;
        let new_index = self.faces.len() - 1;
        // Kullanılmayan (içte kalan) köşeleri sil; yüz sırası korunur.
        self.cleanup();
        Ok(new_index.min(self.faces.len().saturating_sub(1)))
    }

    /// Yüzü, (p0, p1) noktalarından geçen doğrunun yüz içinde kalan parçası boyunca ikiye böler.
    /// Noktalar yüz düzlemine izdüşürülür. Yeni iki yüzün sırasını döndürür.
    pub fn split_face_by_line(&mut self, f: usize, p0: P3, p1: P3) -> Result<(usize, usize), String> {
        let face = self.faces.get(f).cloned().ok_or("Yüz bulunamadı.")?;
        let n = face.len();
        let pts: Vec<P3> = face.iter().map(|v| self.verts[*v as usize]).collect();
        let mut nrm = [0.0; 3];
        for i in 0..n {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            nrm[0] += (a[1] - b[1]) * (a[2] + b[2]);
            nrm[1] += (a[2] - b[2]) * (a[0] + b[0]);
            nrm[2] += (a[0] - b[0]) * (a[1] + b[1]);
        }
        let nrm = unit(nrm);
        let o = pts[0];
        let mut u = csg::sub(pts[1], pts[0]);
        u = unit(csg::sub(u, csg::mul(nrm, csg::dot(u, nrm))));
        let v = csg::cross(nrm, u);
        let to2 = |p: P3| {
            let d = csg::sub(p, o);
            (csg::dot(d, u), csg::dot(d, v))
        };
        let poly2: Vec<(f64, f64)> = pts.iter().map(|p| to2(*p)).collect();
        let (q0, q1) = (to2(p0), to2(p1));
        let d = (q1.0 - q0.0, q1.1 - q0.1);
        let dl = (d.0 * d.0 + d.1 * d.1).sqrt();
        if dl < 1e-6 {
            return Err("Kesme çizgisinin iki noktası farklı olmalı.".into());
        }
        #[derive(Clone, Copy)]
        enum Hit {
            Vertex(usize),
            Edge(usize, f64),
        }
        let mut hits: Vec<(f64, Hit)> = Vec::new();
        let eps = 1e-7;
        for i in 0..n {
            let (a, b) = (poly2[i], poly2[(i + 1) % n]);
            let e = (b.0 - a.0, b.1 - a.1);
            let den = d.0 * e.1 - d.1 * e.0;
            if den.abs() < 1e-12 * dl * (e.0 * e.0 + e.1 * e.1).sqrt().max(1.0) {
                continue;
            }
            let w = (a.0 - q0.0, a.1 - q0.1);
            let t = (w.0 * e.1 - w.1 * e.0) / den;
            let s = (w.0 * d.1 - w.1 * d.0) / den;
            if s < -eps || s > 1.0 + eps {
                continue;
            }
            let hit = if s < eps {
                Hit::Vertex(i)
            } else if s > 1.0 - eps {
                Hit::Vertex((i + 1) % n)
            } else {
                Hit::Edge(i, s)
            };
            hits.push((t * dl, hit));
        }
        hits.sort_by(|a, b| a.0.total_cmp(&b.0));
        // Aynı köşeye iki kenardan gelen vuruşları teke indir.
        hits.dedup_by(|b, a| matches!((a.1, b.1), (Hit::Vertex(x), Hit::Vertex(y)) if x == y));
        if hits.len() < 2 {
            return Err("Çizgi yüzün içinden geçmiyor.".into());
        }
        let inside = |p: (f64, f64)| {
            let mut c = false;
            for i in 0..n {
                let (a, b) = (poly2[i], poly2[(i + 1) % n]);
                if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
                    c = !c;
                }
            }
            c
        };
        // Tıklanan orta noktaya (t = dl/2) en yakın, içinden geçen parça.
        let mid_t = dl * 0.5;
        let mut best: Option<(usize, f64)> = None;
        for k in 0..hits.len() - 1 {
            let (ta, tb) = (hits[k].0, hits[k + 1].0);
            if tb - ta < 1e-6 {
                continue;
            }
            let tm = 0.5 * (ta + tb);
            if !inside((q0.0 + d.0 / dl * tm, q0.1 + d.1 / dl * tm)) {
                continue;
            }
            let gap = if mid_t < ta { ta - mid_t } else if mid_t > tb { mid_t - tb } else { 0.0 };
            if best.is_none_or(|b| gap < b.1) {
                best = Some((k, gap));
            }
        }
        let (k, _) = best.ok_or("Çizgi yüzün içinden geçmiyor.")?;
        // Uç köşelerini oluştur (kenara denk geliyorsa kenarı böl).
        let mut ids = [0u32; 2];
        let mut loop_face = face.clone();
        for (slot, h) in [hits[k].1, hits[k + 1].1].into_iter().enumerate() {
            match h {
                Hit::Vertex(i) => ids[slot] = face[i],
                Hit::Edge(i, s) => {
                    let (a, b) = (face[i], face[(i + 1) % n]);
                    let p = csg::add(self.verts[a as usize], csg::mul(csg::sub(self.verts[b as usize], self.verts[a as usize]), s));
                    self.verts.push(p);
                    let id = self.verts.len() as u32 - 1;
                    ids[slot] = id;
                    // Yüzün kendisine ve kenarı paylaşan komşulara ekle.
                    for (fi, other) in self.faces.iter_mut().enumerate() {
                        let target = if fi == f { &mut loop_face } else { other };
                        let m = target.len();
                        if let Some(pos) = (0..m).find(|j| (target[*j] == a && target[(j + 1) % m] == b) || (target[*j] == b && target[(j + 1) % m] == a)) {
                            target.insert(pos + 1, id);
                        }
                    }
                }
            }
        }
        let m = loop_face.len();
        let ia = loop_face.iter().position(|x| *x == ids[0]).unwrap();
        let ib = loop_face.iter().position(|x| *x == ids[1]).unwrap();
        if ia == ib || (ia + 1) % m == ib || (ib + 1) % m == ia {
            return Err("Çizgi yüzün bir kenarı boyunca gidiyor; yüzü bölmüyor.".into());
        }
        let walk = |from: usize, to: usize| -> Vec<u32> {
            let mut out = vec![loop_face[from]];
            let mut i = from;
            while i != to {
                i = (i + 1) % m;
                out.push(loop_face[i]);
            }
            out
        };
        let (f1, f2) = (walk(ia, ib), walk(ib, ia));
        self.faces[f] = f1;
        self.faces.push(f2);
        Ok((f, self.faces.len() - 1))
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
    use crate::geometry::pt;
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
    fn ucgenlenmis_kapaklar_tek_yuze_birlesir() {
        // Silindir: iki kapak + 32 yan yüz = 34 yüz (kapaklar tek çokgen).
        let polys = mesh::cone(500.0, 500.0, 1000.0, 32, 0.0, 1, [1, 2, 3]);
        let m = MeshData::from_polys(&polys);
        assert_eq!(m.faces.len(), 34, "{}", m.faces.len());
        assert!(m.faces.iter().any(|f| f.len() == 32));
        let v1 = vol(&m);
        assert!((v1 - std::f64::consts::PI * 500.0 * 500.0 * 1000.0).abs() / v1 < 0.01);
        // İçbükey (L) çokgen kapak: kulak kesme ile hacim doğru.
        let l = vec![pt(0.0, 0.0), pt(2000.0, 0.0), pt(2000.0, 1000.0), pt(1000.0, 1000.0), pt(1000.0, 2000.0), pt(0.0, 2000.0)];
        let lm = MeshData::from_polys(&mesh::extrude(&l, 500.0, 0.0, 1, [1, 2, 3]));
        let tops: String = lm.faces.iter().filter(|f| f.len() == 3).count().to_string();
        assert_eq!(lm.faces.len(), 8, "üçgen: {tops}, yüzler: {:?}", lm.faces);
        assert!((vol(&lm) - 3e6 * 500.0).abs() < 1.0, "{}", vol(&lm));
    }

    #[test]
    fn yuzleri_birlestir_boldugun_tersi() {
        let mut m = cube();
        let t = top(&m);
        let area_before = m.faces.len();
        let parts = m.subdivide_faces(&[t]);
        assert_eq!(m.faces.len(), area_before + 3);
        let v0 = vol(&m);
        let idx = m.merge_faces(&parts).unwrap();
        assert_eq!(m.faces.len(), area_before);
        assert_eq!(m.faces[idx].len(), 8, "kenar ortaları korunur: {:?}", m.faces[idx]);
        assert!((vol(&m) - v0).abs() < 1e-6);
        // Bitişik olmayan veya tek yüz.
        let mut c = cube();
        assert!(c.merge_faces(&[0]).is_err());
        // Aynı düzlemde olmayan komşu yüzler.
        assert!(c.merge_faces(&[0, 1]).is_err());
    }

    #[test]
    fn yuzu_dogru_boyunca_bol() {
        let mut m = cube();
        let t = top(&m);
        let c = m.face_center(t);
        let (a, b) = m.split_face_by_line(t, [c[0], c[1] - 1.0, c[2]], [c[0], c[1] + 1.0, c[2]]).unwrap();
        assert_ne!(a, b);
        assert_eq!(m.faces.len(), 7);
        assert!((vol(&m) - 1e9).abs() < 10.0);
        // Komşu yüzlere kenar köşesi eklendi: kapalı ve yönlü kalmalı.
        assert!(m.edge_faces().values().all(|fs| fs.len() == 2), "ağ kapalı kalmalı");
        // Köşegen boyunca.
        let mut d = cube();
        let t = top(&d);
        let ps: Vec<P3> = d.faces[t].iter().map(|v| d.verts[*v as usize]).collect();
        d.split_face_by_line(t, ps[0], ps[2]).unwrap();
        assert_eq!(d.faces.len(), 7);
        // Yüzün dışından geçen doğru ve kenar boyunca doğru.
        let mut e = cube();
        let t = top(&e);
        let ps: Vec<P3> = e.faces[t].iter().map(|v| e.verts[*v as usize]).collect();
        assert!(e.split_face_by_line(t, ps[0], ps[1]).is_err());
        let far = csg::add(ps[0], csg::mul(csg::sub(ps[1], ps[0]), 5.0));
        let far2 = csg::add(far, csg::sub(ps[3], ps[0]));
        assert!(e.split_face_by_line(t, far, far2).is_err());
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

#[cfg(test)]
mod ear_tests {
    use super::ear_clip;

    #[test]
    fn l_sekli_kulak_kesme() {
        let l = [(0.0, 0.0), (2000.0, 0.0), (2000.0, 1000.0), (1000.0, 1000.0), (1000.0, 2000.0), (0.0, 2000.0)];
        for rev in [false, true] {
            let mut p = l.to_vec();
            if rev {
                p.reverse();
            }
            let t = ear_clip(&p);
            assert_eq!(t.len(), 4);
            let mut total = 0.0;
            for tri in &t {
                let (a, b, c) = (p[tri[0]], p[tri[1]], p[tri[2]]);
                let ar = 0.5 * ((b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0));
                assert!(ar * if rev { -1.0 } else { 1.0 } > 0.0, "ters yönlü üçgen {tri:?}");
                total += ar.abs();
            }
            assert!((total - 3e6).abs() < 1.0, "{total}");
        }
    }
}

#[cfg(test)]
mod extrude_tests {
    use super::*;
    use crate::finish::{Finish, Tex};
    use crate::solid::mesh;

    fn cube() -> MeshData {
        MeshData::from_polys(&mesh::cuboid(1000.0, 1000.0, 1000.0, 0.0, 1, [1, 2, 3]))
    }

    #[test]
    fn kenar_cikar_kanat_ekler() {
        let mut m = cube();
        let e = m.edges()[0];
        let faces = m.faces.len();
        let made = m.extrude_edges(&[e], 300.0);
        assert_eq!(made.len(), 1);
        assert_eq!(m.faces.len(), faces + 1);
        assert_eq!(m.verts.len(), 10);
        let (a, b) = (m.verts[made[0].0 as usize], m.verts[made[0].1 as usize]);
        assert!((csg::len(csg::sub(a, b)) - csg::len(csg::sub(m.verts[e.0 as usize], m.verts[e.1 as usize]))).abs() < 1e-6);
    }

    #[test]
    fn kose_cikar_sivri_uc_yapar() {
        let mut m = cube();
        let faces = m.faces.len();
        let tips = m.extrude_verts(&[0], 400.0);
        assert_eq!(tips.len(), 1);
        // Köşede 3 yüz var: 3 yüz kalır + 3 üçgen.
        assert_eq!(m.faces.len(), faces + 3);
        let t = m.verts[tips[0] as usize];
        // Uç, küpün dışında olmalı.
        assert!(t.iter().any(|c| c.abs() > 500.0 + 1.0));
        assert!(m.edge_faces().values().all(|f| f.len() == 2), "ağ kapalı kalmalı");
    }

    #[test]
    fn yuz_malzemesi_islemlerden_sonra_korunur() {
        let mut m = cube();
        let top = (0..m.faces.len()).max_by(|a, b| m.face_center(*a)[2].total_cmp(&m.face_center(*b)[2])).unwrap();
        let f = Finish::new([200, 100, 50], Tex::Plain);
        m.set_finish(&[top], Some(f));
        assert_eq!(m.finish_of(top), Some(f));
        let old = m.clone();
        let sel = m.extrude_faces(&[top], 300.0);
        m.inherit_finish(&old);
        // Çıkarılan üst yüz malzemesini taşır, yan yüzler taşımaz.
        assert_eq!(m.finish_of(sel[0]), Some(f));
        assert_eq!(m.face_finish.iter().filter(|x| x.is_some()).count(), 1);
    }
}
