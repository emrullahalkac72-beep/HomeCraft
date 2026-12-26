//! Normal boyunca çıkarma (her yüz ayrı) ile kenar ve köşe kaydırma (Edge/Vertex Slide).

use super::csg::{self, P3};
use super::edit::{edge, Edge, MeshData};
use std::collections::{HashMap, HashSet, VecDeque};

impl MeshData {
    /// Her seçili yüzü kendi normali boyunca `dist` kadar çıkarır (Blender: Extrude Faces Along Normals).
    /// Komşu seçili yüzler birbirine bağlanmaz; her yüzün yan duvarları ayrıdır. Yüz sıraları korunur.
    pub fn extrude_faces_individual(&mut self, sel: &[usize], dist: f64) -> Vec<usize> {
        let mut sel: Vec<usize> = sel.iter().copied().filter(|f| *f < self.faces.len()).collect();
        sel.sort_unstable();
        sel.dedup();
        if sel.is_empty() || dist == 0.0 {
            return sel;
        }
        let mut sides = Vec::new();
        for &f in &sel {
            let n = self.face_normal(f);
            let face = self.faces[f].clone();
            let mut ids = Vec::with_capacity(face.len());
            for v in &face {
                let p = csg::add(self.verts[*v as usize], csg::mul(n, dist));
                self.verts.push(p);
                ids.push(self.verts.len() as u32 - 1);
            }
            let m = face.len();
            for i in 0..m {
                sides.push(vec![face[i], face[(i + 1) % m], ids[(i + 1) % m], ids[i]]);
            }
            self.faces[f] = ids;
        }
        self.faces.extend(sides);
        self.prune_unused();
        sel
    }

    /// Köşenin komşuları (artan sırada).
    pub fn vertex_neighbors(&self, v: u32) -> Vec<u32> {
        let mut out: Vec<u32> = Vec::new();
        for f in &self.faces {
            let n = f.len();
            for i in 0..n {
                if f[i] == v {
                    out.push(f[(i + 1) % n]);
                    out.push(f[(i + n - 1) % n]);
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Seçili köşeleri `pick`inci komşu kenarları boyunca kaydırır (`t`: kenar uzunluğunun oranı; negatif = ters yön).
    /// Dönen: kaydırılan köşe sayısı.
    pub fn slide_vertices(&mut self, sel: &[u32], pick: usize, t: f64) -> usize {
        let t = t.clamp(-1.0, 0.99);
        let moves: Vec<(u32, P3)> = sel
            .iter()
            .filter_map(|v| {
                let nb = self.vertex_neighbors(*v);
                if nb.is_empty() {
                    return None;
                }
                let w = nb[pick % nb.len()];
                let p = self.verts[*v as usize];
                Some((*v, csg::add(p, csg::mul(csg::sub(self.verts[w as usize], p), t))))
            })
            .collect();
        for (v, p) in &moves {
            self.verts[*v as usize] = *p;
        }
        moves.len()
    }

    /// Seçili kenarları (kenar halkasını) komşu yüzlerin kenarları boyunca kaydırır.
    /// `t` > 0 kenarların soluna (kenar a→b yönünde giden yüzün tarafı), `t` < 0 sağına kayar;
    /// |t| = 1 komşu kenarın ucuna varır. Dönen: kaydırılan köşe sayısı.
    pub fn slide_edges(&mut self, sel: &[Edge], t: f64) -> usize {
        let t = t.clamp(-0.99, 0.99);
        let selset: HashSet<Edge> = sel.iter().map(|e| edge(e.0, e.1)).collect();
        if selset.is_empty() || t == 0.0 {
            return 0;
        }
        let mut ordered: Vec<Edge> = selset.iter().copied().collect();
        ordered.sort_unstable();
        let mut inc: HashMap<u32, Vec<Edge>> = HashMap::new();
        for e in &ordered {
            inc.entry(e.0).or_default().push(*e);
            inc.entry(e.1).or_default().push(*e);
        }
        // Kenarlara tutarlı yön ver: zincir boyunca uç uca.
        let mut dir: HashMap<Edge, (u32, u32)> = HashMap::new();
        for e in &ordered {
            if dir.contains_key(e) {
                continue;
            }
            dir.insert(*e, (e.0, e.1));
            let mut q = VecDeque::from([*e]);
            while let Some(cur) = q.pop_front() {
                let (u, v) = dir[&cur];
                for w in inc[&v].clone() {
                    if !dir.contains_key(&w) {
                        dir.insert(w, if w.0 == v { (w.0, w.1) } else { (w.1, w.0) });
                        q.push_back(w);
                    }
                }
                for w in inc[&u].clone() {
                    if !dir.contains_key(&w) {
                        dir.insert(w, if w.1 == u { (w.0, w.1) } else { (w.1, w.0) });
                        q.push_back(w);
                    }
                }
            }
        }
        let find = |s: &Self, x: u32, y: u32| -> Option<(u32, u32)> {
            // x->y yönünde geçen yüzün (önceki, sonraki) köşeleri: (x'in öncesi, y'nin sonrası).
            for f in &s.faces {
                let n = f.len();
                for i in 0..n {
                    if f[i] == x && f[(i + 1) % n] == y {
                        return Some((f[(i + n - 1) % n], f[(i + 2) % n]));
                    }
                }
            }
            None
        };
        let (mut left, mut right): (HashMap<u32, u32>, HashMap<u32, u32>) = (HashMap::new(), HashMap::new());
        for (u, v) in dir.values().copied() {
            if let Some((x, y)) = find(self, u, v) {
                left.entry(u).or_insert(x);
                left.entry(v).or_insert(y);
            }
            if let Some((y2, x2)) = find(self, v, u) {
                // v->u yüzü: ... x2 -> v -> u -> y2 ...; find (önceki=x2 of v, sonraki=y2 of u)
                right.entry(v).or_insert(y2);
                right.entry(u).or_insert(x2);
            }
        }
        let side = if t > 0.0 { &left } else { &right };
        let amount = t.abs();
        let mut moves = Vec::new();
        for (v, w) in side {
            if selset.contains(&edge(*v, *w)) {
                continue;
            }
            let p = self.verts[*v as usize];
            moves.push((*v, csg::add(p, csg::mul(csg::sub(self.verts[*w as usize], p), amount))));
        }
        for (v, p) in &moves {
            self.verts[*v as usize] = *p;
        }
        moves.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solid::{mesh, edit::MeshData};

    fn cube() -> MeshData {
        MeshData::from_polys(&mesh::cuboid(1000.0, 1000.0, 1000.0, 0.0, 1, [1, 2, 3]))
    }

    fn top_face(m: &MeshData) -> usize {
        (0..m.faces.len()).max_by(|a, b| m.face_center(*a)[2].total_cmp(&m.face_center(*b)[2])).unwrap()
    }

    #[test]
    fn normal_boyunca_cikarma_kapali_kalir() {
        let mut m = cube();
        let (v0, vol0) = (m.verts.len(), crate::solid::mesh::volume(&crate::solid::mesh::triangles(&m.to_polys([1, 2, 3]))));
        let t = top_face(&m);
        let sel = m.extrude_faces_individual(&[t], 300.0);
        assert_eq!(sel, vec![t]);
        assert_eq!(m.verts.len(), v0 + 4);
        assert!(m.edge_faces().values().all(|f| f.len() == 2), "ağ kapalı kalmalı");
        let vol = crate::solid::mesh::volume(&crate::solid::mesh::triangles(&m.to_polys([1, 2, 3])));
        assert!((vol - (vol0 + 1000.0 * 1000.0 * 300.0)).abs() < 1.0, "{vol} {vol0}");
    }

    #[test]
    fn komsu_yuzler_ayri_cikar() {
        let mut m = cube();
        let t = top_face(&m);
        let m2 = { let mut c = m.clone(); c.subdivide_faces(&[t]); c };
        m = m2;
        let tops: Vec<usize> = (0..m.faces.len()).filter(|f| m.face_normal(*f)[2] > 0.9).collect();
        assert!(tops.len() >= 2);
        let n0 = m.faces.len();
        m.extrude_faces_individual(&tops, 200.0);
        assert!(m.edge_faces().values().all(|f| f.len() == 2), "ağ kapalı kalmalı");
        assert_eq!(m.faces.len(), n0 + tops.iter().map(|f| m.faces[*f].len()).sum::<usize>());
    }

    #[test]
    fn kenar_kaydirma_halkayi_tasir() {
        let mut m = cube();
        m.loop_cut(m.edges()[0], 1).unwrap();
        // Kesilen halkanın kenarlarını bul (z ortada).
        let ring: Vec<Edge> = m.edges().into_iter().filter(|e| {
            let (a, b) = (m.verts[e.0 as usize], m.verts[e.1 as usize]);
            a[2].abs() < 1.0 && b[2].abs() < 1.0 || (a[0].abs() < 1.0 && b[0].abs() < 1.0) || (a[1].abs() < 1.0 && b[1].abs() < 1.0)
        }).collect();
        assert!(!ring.is_empty());
        let before = m.verts.clone();
        let n = m.slide_edges(&ring, 0.5);
        assert!(n > 0);
        assert!(m.verts != before);
        assert!(m.edge_faces().values().all(|f| f.len() == 2), "topoloji bozulmamalı");
    }

    #[test]
    fn kose_kaydirma_komsuya_dogru() {
        let mut m = cube();
        let v = 0u32;
        let nb = m.vertex_neighbors(v);
        let (p, w) = (m.verts[0], m.verts[nb[1] as usize]);
        assert_eq!(m.slide_vertices(&[v], 1, 0.5), 1);
        let mid = csg::mul(csg::add(p, w), 0.5);
        assert!(csg::len(csg::sub(m.verts[0], mid)) < 1e-6);
    }

    fn closed(m: &MeshData) -> bool {
        m.edge_faces().values().all(|f| f.len() == 2)
    }

    fn vol(m: &MeshData) -> f64 {
        crate::solid::mesh::volume(&crate::solid::mesh::triangles(&m.to_polys([1, 2, 3])))
    }

    #[test]
    fn pah_bolum_sayisi_yuvarlatir() {
        let mut flat = cube();
        let e = flat.edges()[0];
        let (d1, _, made1) = flat.bevel_edges_seg(&[e], 200.0, 1);
        assert_eq!((d1, made1.len()), (1, 1));
        assert!(closed(&flat));
        let mut round = cube();
        let (d4, _, made4) = round.bevel_edges_seg(&[e], 200.0, 4);
        assert_eq!((d4, made4.len()), (1, 4));
        assert!(closed(&round), "yuvarlatılmış pah sonrası ağ kapalı olmalı");
        // Yuvarlak pah, düz pahtan daha az malzeme keser; ikisi de küpten küçük.
        assert!(vol(&round) < 1e9 && vol(&round) > vol(&flat), "{} {}", vol(&round), vol(&flat));
    }

    #[test]
    fn pah_dort_yuzlu_koseyi_de_kirar() {
        let mut m = cube();
        // Döngü kesmesiyle bazı köşeler 4 yüze bağlanır.
        m.loop_cut(m.edges()[0], 1).unwrap();
        let v0 = vol(&m);
        let before = m.faces.len();
        let cand: Vec<Edge> = m.edges().into_iter().filter(|e| {
            let c = |v: u32| m.faces.iter().filter(|f| f.contains(&v)).count();
            c(e.0) >= 4 || c(e.1) >= 4
        }).collect();
        assert!(!cand.is_empty());
        let (done, _, made) = m.bevel_edges_seg(&cand[..1], 100.0, 2);
        assert_eq!(done, 1, "4 yüzlü uçlu kenar pahlanmalı");
        assert!(made.len() >= 2);
        assert!(m.faces.len() > before);
        assert!(closed(&m), "ağ kapalı kalmalı");
        assert!(vol(&m) < v0 + 1.0 && vol(&m) > v0 * 0.9, "{} {}", vol(&m), v0);
    }
}
