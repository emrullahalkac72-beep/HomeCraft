//! Ek ağ araçları: yakın köşeleri birleştirme, normal düzeltme, delik doldurma, delme (poke),
//! üçgenleme, köşe yumuşatma/düzleştirme/küreselleştirme, kalınlaştırma ve seçim büyütme/küçültme.

use super::csg::{self, P3};
use super::edit::{edge, Edge, MeshData};
use std::collections::{BTreeSet, HashMap, HashSet};

fn lerp(a: P3, b: P3, t: f64) -> P3 {
    csg::add(a, csg::mul(csg::sub(b, a), t))
}

impl MeshData {
    /// `d` mesafesinden yakın köşeleri birleştirir. Dönen: azalan köşe sayısı.
    pub fn weld_by_distance(&mut self, d: f64) -> usize {
        let n = self.verts.len();
        let d = d.max(1e-9);
        let key = |p: P3| ((p[0] / d).floor() as i64, (p[1] / d).floor() as i64, (p[2] / d).floor() as i64);
        let mut grid: HashMap<(i64, i64, i64), Vec<u32>> = HashMap::new();
        let mut map: Vec<u32> = (0..n as u32).collect();
        for i in 0..n {
            let p = self.verts[i];
            let k = key(p);
            let mut found = None;
            'o: for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        if let Some(list) = grid.get(&(k.0 + dx, k.1 + dy, k.2 + dz)) {
                            for j in list {
                                if csg::len(csg::sub(self.verts[*j as usize], p)) <= d {
                                    found = Some(*j);
                                    break 'o;
                                }
                            }
                        }
                    }
                }
            }
            match found {
                Some(j) => map[i] = map[j as usize],
                None => grid.entry(k).or_default().push(i as u32),
            }
        }
        let merged = map.iter().enumerate().filter(|(i, m)| *i as u32 != **m).count();
        if merged == 0 {
            return 0;
        }
        for f in &mut self.faces {
            for v in f.iter_mut() {
                *v = map[*v as usize];
            }
        }
        self.cleanup();
        merged
    }

    /// Yüz yönlerini tutarlı yapar ve kapalı parçaları dışa baktırır. Dönen: çevrilen yüz sayısı.
    pub fn recalc_normals_outside(&mut self) -> usize {
        let nf = self.faces.len();
        let mut by_edge: HashMap<Edge, Vec<usize>> = HashMap::new();
        for (i, f) in self.faces.iter().enumerate() {
            for k in 0..f.len() {
                by_edge.entry(edge(f[k], f[(k + 1) % f.len()])).or_default().push(i);
            }
        }
        let dir_of = |s: &Self, f: usize, e: Edge| -> Option<bool> {
            let face = &s.faces[f];
            (0..face.len()).find_map(|k| {
                let (a, b) = (face[k], face[(k + 1) % face.len()]);
                (edge(a, b) == e).then_some(a == e.0)
            })
        };
        let mut flip = vec![false; nf];
        let mut comp = vec![usize::MAX; nf];
        let mut ncomp = 0;
        for s in 0..nf {
            if comp[s] != usize::MAX {
                continue;
            }
            comp[s] = ncomp;
            let mut stack = vec![s];
            while let Some(f) = stack.pop() {
                let face = self.faces[f].clone();
                for k in 0..face.len() {
                    let e = edge(face[k], face[(k + 1) % face.len()]);
                    let fd = dir_of(self, f, e).unwrap() ^ flip[f];
                    for g in &by_edge[&e] {
                        if *g == f || comp[*g] != usize::MAX {
                            continue;
                        }
                        let gd = dir_of(self, *g, e).unwrap();
                        flip[*g] = gd == fd;
                        comp[*g] = ncomp;
                        stack.push(*g);
                    }
                }
            }
            ncomp += 1;
        }
        // Parça başına işaretli hacim: negatifse hepsini çevir.
        let mut vol = vec![0.0; ncomp];
        for f in 0..nf {
            let face = &self.faces[f];
            let c = self.face_center(f);
            for k in 0..face.len() {
                let (a, b) = (self.verts[face[k] as usize], self.verts[face[(k + 1) % face.len()] as usize]);
                let v = csg::dot(c, csg::cross(a, b)) / 6.0;
                vol[comp[f]] += if flip[f] { -v } else { v };
            }
        }
        let mut flipped = 0;
        for f in 0..nf {
            let closed = by_edge.values().filter(|l| l.iter().any(|g| comp[*g] == comp[f])).all(|l| l.len() == 2);
            let outward_fix = closed && vol[comp[f]] < 0.0;
            if flip[f] ^ outward_fix {
                self.faces[f].reverse();
                flipped += 1;
            }
        }
        flipped
    }

    /// Açık kenar halkalarını (delikleri) yüzle kapatır. Dönen: eklenen yüz sayısı.
    pub fn fill_holes(&mut self) -> usize {
        let mut dir: HashSet<(u32, u32)> = HashSet::new();
        for f in &self.faces {
            for k in 0..f.len() {
                dir.insert((f[k], f[(k + 1) % f.len()]));
            }
        }
        // Sınır: karşı yönü olmayan kenarlar.
        let mut next: HashMap<u32, Vec<u32>> = HashMap::new();
        for (a, b) in &dir {
            if !dir.contains(&(*b, *a)) {
                next.entry(*a).or_default().push(*b);
            }
        }
        for v in next.values_mut() {
            v.sort_unstable();
        }
        let mut starts: Vec<u32> = next.keys().copied().collect();
        starts.sort_unstable();
        let mut added = 0;
        for s in starts {
            while let Some(first) = next.get_mut(&s).and_then(|l| l.pop()) {
                let mut lp = vec![s];
                let mut cur = first;
                let mut ok = true;
                while cur != s {
                    lp.push(cur);
                    match next.get_mut(&cur).and_then(|l| l.pop()) {
                        Some(n) => cur = n,
                        None => {
                            ok = false;
                            break;
                        }
                    }
                    if lp.len() > self.verts.len() {
                        ok = false;
                        break;
                    }
                }
                if ok && lp.len() >= 3 {
                    lp.reverse();
                    self.faces.push(lp);
                    added += 1;
                }
            }
        }
        added
    }

    /// Her seçili yüzün ortasına köşe ekleyip üçgen yelpazesine böler; `offset` normal yönünde yükseltir.
    /// Dönen: ortaya çıkan tüm yüzler.
    pub fn poke_faces(&mut self, sel: &[usize], offset: f64) -> Vec<usize> {
        let mut sel: Vec<usize> = sel.iter().copied().filter(|f| *f < self.faces.len()).collect();
        sel.sort_unstable();
        sel.dedup();
        let mut out = Vec::new();
        for f in sel {
            let face = self.faces[f].clone();
            let c = csg::add(self.face_center(f), csg::mul(self.face_normal(f), offset));
            self.verts.push(c);
            let ci = self.verts.len() as u32 - 1;
            let n = face.len();
            self.faces[f] = vec![face[0], face[1], ci];
            out.push(f);
            for k in 1..n {
                self.faces.push(vec![face[k], face[(k + 1) % n], ci]);
                out.push(self.faces.len() - 1);
            }
        }
        out
    }

    /// Seçili yüzleri üçgenlere ayırır. Dönen: ortaya çıkan yüzler.
    pub fn triangulate_faces(&mut self, sel: &[usize]) -> Vec<usize> {
        let mut sel: Vec<usize> = sel.iter().copied().filter(|f| *f < self.faces.len()).collect();
        sel.sort_unstable();
        sel.dedup();
        let mut out = Vec::new();
        for f in sel {
            if self.faces[f].len() <= 3 {
                out.push(f);
                continue;
            }
            let tris = self.face_triangles(f);
            let mut it = tris.into_iter();
            if let Some(t) = it.next() {
                self.faces[f] = t.to_vec();
                out.push(f);
            }
            for t in it {
                self.faces.push(t.to_vec());
                out.push(self.faces.len() - 1);
            }
        }
        out
    }

    fn adjacency(&self) -> HashMap<u32, Vec<u32>> {
        let mut m: HashMap<u32, BTreeSet<u32>> = HashMap::new();
        for f in &self.faces {
            let n = f.len();
            for k in 0..n {
                m.entry(f[k]).or_default().insert(f[(k + 1) % n]);
                m.entry(f[k]).or_default().insert(f[(k + n - 1) % n]);
            }
        }
        m.into_iter().map(|(k, v)| (k, v.into_iter().collect())).collect()
    }

    /// Seçili köşeleri komşularının ortalamasına doğru yumuşatır (`factor` 0..1, `iters` tekrar).
    pub fn smooth_vertices(&mut self, sel: &[u32], factor: f64, iters: usize) -> usize {
        let adj = self.adjacency();
        let sel: Vec<u32> = sel.iter().copied().filter(|v| adj.contains_key(v)).collect();
        for _ in 0..iters.clamp(1, 50) {
            let moved: Vec<(u32, P3)> = sel
                .iter()
                .map(|v| {
                    let nb = &adj[v];
                    let mut avg = [0.0; 3];
                    for w in nb {
                        avg = csg::add(avg, self.verts[*w as usize]);
                    }
                    let avg = csg::mul(avg, 1.0 / nb.len() as f64);
                    (*v, lerp(self.verts[*v as usize], avg, factor.clamp(0.0, 1.0)))
                })
                .collect();
            for (v, p) in moved {
                self.verts[v as usize] = p;
            }
        }
        sel.len()
    }

    fn centroid(&self, sel: &[u32]) -> P3 {
        let mut c = [0.0; 3];
        for v in sel {
            c = csg::add(c, self.verts[*v as usize]);
        }
        csg::mul(c, 1.0 / sel.len().max(1) as f64)
    }

    /// Köşe normali: bağlı yüz normallerinin ortalaması.
    pub fn vertex_normal(&self, v: u32) -> P3 {
        let mut n = [0.0; 3];
        for (i, f) in self.faces.iter().enumerate() {
            if f.contains(&v) {
                n = csg::add(n, self.face_normal(i));
            }
        }
        let l = csg::len(n);
        if l < 1e-12 { [0.0, 0.0, 1.0] } else { csg::mul(n, 1.0 / l) }
    }

    /// Seçili köşeleri ortak düzleme yaklaştırır (`factor` 1 = tam düz).
    pub fn flatten_vertices(&mut self, sel: &[u32], factor: f64) -> usize {
        if sel.len() < 3 {
            return 0;
        }
        let c = self.centroid(sel);
        // En küçük özdeğerli yön (kovaryans matrisi): en iyi uyan düzlemin normali.
        let mut cov = [[0.0f64; 3]; 3];
        for v in sel {
            let d = csg::sub(self.verts[*v as usize], c);
            for i in 0..3 {
                for j in 0..3 {
                    cov[i][j] += d[i] * d[j];
                }
            }
        }
        let mul = |m: &[[f64; 3]; 3], x: P3| -> P3 { [0, 1, 2].map(|i| m[i][0] * x[0] + m[i][1] * x[1] + m[i][2] * x[2]) };
        let power = |m: &[[f64; 3]; 3]| -> (P3, f64) {
            let mut x = [0.577, 0.5771, 0.5769];
            let mut l = 0.0;
            for _ in 0..200 {
                let y = mul(m, x);
                l = csg::len(y);
                if l < 1e-18 {
                    break;
                }
                x = csg::mul(y, 1.0 / l);
            }
            (x, l)
        };
        let (_, lmax) = power(&cov);
        let mut shifted = cov;
        for i in 0..3 {
            for j in 0..3 {
                shifted[i][j] = if i == j { lmax } else { 0.0 } - cov[i][j];
            }
        }
        let (n, _) = power(&shifted);
        if csg::len(n) < 1e-9 {
            return 0;
        }
        let n = csg::mul(n, 1.0 / csg::len(n));
        for v in sel {
            let p = self.verts[*v as usize];
            let off = csg::dot(csg::sub(p, c), n);
            self.verts[*v as usize] = csg::sub(p, csg::mul(n, off * factor.clamp(0.0, 1.0)));
        }
        sel.len()
    }

    /// Seçili köşeleri ortak merkezli küreye yaklaştırır (`factor` 1 = tam küre).
    pub fn spherify_vertices(&mut self, sel: &[u32], factor: f64) -> usize {
        if sel.len() < 2 {
            return 0;
        }
        let c = self.centroid(sel);
        let r = sel.iter().map(|v| csg::len(csg::sub(self.verts[*v as usize], c))).sum::<f64>() / sel.len() as f64;
        for v in sel {
            let p = self.verts[*v as usize];
            let d = csg::sub(p, c);
            let l = csg::len(d);
            if l > 1e-9 {
                self.verts[*v as usize] = lerp(p, csg::add(c, csg::mul(d, r / l)), factor.clamp(0.0, 1.0));
            }
        }
        sel.len()
    }

    /// Seçili köşeleri köşe normalleri yönünde `dist` kadar iter (Shrink/Fatten).
    pub fn shrink_fatten(&mut self, sel: &[u32], dist: f64) -> usize {
        let moves: Vec<(u32, P3)> = sel.iter().map(|v| (*v, csg::add(self.verts[*v as usize], csg::mul(self.vertex_normal(*v), dist)))).collect();
        for (v, p) in &moves {
            self.verts[*v as usize] = *p;
        }
        moves.len()
    }

    /// Seçimi bir halka büyütür (`grow`) ya da küçültür. Yalnız ilgili kümeyi değiştirir.
    pub fn grow_verts(&self, set: &BTreeSet<u32>, grow: bool) -> BTreeSet<u32> {
        let adj = self.adjacency();
        if grow {
            let mut out = set.clone();
            for v in set {
                out.extend(adj.get(v).into_iter().flatten().copied());
            }
            out
        } else {
            set.iter().copied().filter(|v| adj.get(v).is_none_or(|nb| nb.iter().all(|w| set.contains(w)))).collect()
        }
    }

    pub fn grow_edges(&self, set: &BTreeSet<Edge>, grow: bool) -> BTreeSet<Edge> {
        let verts: BTreeSet<u32> = set.iter().flat_map(|e| [e.0, e.1]).collect();
        if grow {
            self.edges().into_iter().filter(|e| verts.contains(&e.0) || verts.contains(&e.1)).chain(set.iter().copied()).collect()
        } else {
            let all = self.edges();
            let ok = |v: u32| all.iter().filter(|e| e.0 == v || e.1 == v).all(|e| set.contains(e));
            set.iter().copied().filter(|e| ok(e.0) && ok(e.1)).collect()
        }
    }

    pub fn grow_faces(&self, set: &BTreeSet<usize>, grow: bool) -> BTreeSet<usize> {
        let verts: HashSet<u32> = set.iter().filter_map(|f| self.faces.get(*f)).flatten().copied().collect();
        if grow {
            (0..self.faces.len()).filter(|f| set.contains(f) || self.faces[*f].iter().any(|v| verts.contains(v))).collect()
        } else {
            let unsel: HashSet<u32> = (0..self.faces.len()).filter(|f| !set.contains(f)).flat_map(|f| self.faces[f].iter().copied()).collect();
            set.iter().copied().filter(|f| self.faces.get(*f).is_some_and(|fc| fc.iter().all(|v| !unsel.contains(v)))).collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solid::mesh;

    fn cube() -> MeshData {
        MeshData::from_polys(&mesh::cuboid(1000.0, 1000.0, 1000.0, 0.0, 1, [1, 2, 3]))
    }
    fn closed(m: &MeshData) -> bool {
        m.edge_faces().values().all(|f| f.len() == 2)
    }
    fn vol(m: &MeshData) -> f64 {
        mesh::volume(&mesh::triangles(&m.to_polys([1, 2, 3])))
    }

    #[test]
    fn yakin_koseler_birlesir() {
        let mut m = cube();
        let n0 = m.verts.len();
        // Her köşeyi neredeyse üst üste kopyala: yüzlerden birinin köşelerini ayır.
        let f = m.faces[0].clone();
        let mut ids = Vec::new();
        for v in &f {
            let p = m.verts[*v as usize];
            m.verts.push([p[0] + 0.01, p[1], p[2]]);
            ids.push(m.verts.len() as u32 - 1);
        }
        m.faces[0] = ids;
        assert!(!closed(&m));
        let removed = m.weld_by_distance(0.1);
        assert_eq!(removed, 4);
        assert_eq!(m.verts.len(), n0);
        assert!(closed(&m));
    }

    #[test]
    fn normaller_disa_bakar() {
        let mut m = cube();
        let v0 = vol(&m);
        m.faces[0].reverse();
        m.faces[3].reverse();
        let n = m.recalc_normals_outside();
        assert!(n >= 1);
        assert!((vol(&m) - v0).abs() < 1.0 && vol(&m) > 0.0, "{} {}", vol(&m), v0);
        // Tamamen içe bakan küp de düzelir.
        for f in &mut m.faces {
            f.reverse();
        }
        m.recalc_normals_outside();
        assert!(vol(&m) > 0.0);
    }

    #[test]
    fn delik_dolar() {
        let mut m = cube();
        m.faces.pop();
        assert!(!closed(&m));
        assert_eq!(m.fill_holes(), 1);
        assert!(closed(&m));
        assert!(vol(&m) > 0.9e9);
    }

    #[test]
    fn poke_ve_ucgenle() {
        let mut m = cube();
        let n = m.faces.len();
        let out = m.poke_faces(&[0], 100.0);
        assert_eq!(out.len(), 4);
        assert_eq!(m.faces.len(), n + 3);
        assert!(closed(&m));
        let mut t = cube();
        let out = t.triangulate_faces(&[0, 1]);
        assert_eq!(out.len(), 4);
        assert!(closed(&t));
        assert!((vol(&t) - 1e9).abs() < 1.0);
    }

    #[test]
    fn yumusat_duzlestir_kurelestir() {
        let mut m = cube();
        m.subdivide_all();
        let all: Vec<u32> = (0..m.verts.len() as u32).collect();
        let before = m.verts.clone();
        m.smooth_vertices(&all, 0.5, 3);
        assert!(m.verts != before);
        let mut s = cube();
        let top: Vec<u32> = (0..s.verts.len() as u32).filter(|v| s.verts[*v as usize][2] > 0.0).collect();
        s.verts[top[0] as usize][2] += 300.0;
        assert_eq!(s.flatten_vertices(&top, 1.0), 4);
        let q: Vec<P3> = top.iter().map(|v| s.verts[*v as usize]).collect();
        let tet = csg::dot(csg::sub(q[1], q[0]), csg::cross(csg::sub(q[2], q[0]), csg::sub(q[3], q[0])));
        assert!(tet.abs() < 1.0, "dört nokta aynı düzlemde olmalı: {tet}");
        let mut k = cube();
        let all: Vec<u32> = (0..8).collect();
        k.spherify_vertices(&all, 1.0);
        let c = k.centroid(&all);
        let r0 = csg::len(csg::sub(k.verts[0], c));
        assert!(all.iter().all(|v| (csg::len(csg::sub(k.verts[*v as usize], c)) - r0).abs() < 1e-6));
    }

    #[test]
    fn kalinlastir_ve_secim_buyut() {
        let mut m = cube();
        let v0 = vol(&m);
        let all: Vec<u32> = (0..8).collect();
        m.shrink_fatten(&all, 100.0);
        assert!(vol(&m) > v0);
        let mut s = cube();
        s.subdivide_all();
        let one: BTreeSet<u32> = [0u32].into_iter().collect();
        let g = s.grow_verts(&one, true);
        assert!(g.len() > 1);
        let back = s.grow_verts(&g, false);
        assert!(back.contains(&0) && back.len() <= g.len());
        let f: BTreeSet<usize> = [0usize].into_iter().collect();
        let gf = s.grow_faces(&f, true);
        assert!(gf.len() > 1 && s.grow_faces(&gf, false).contains(&0));
    }
}
