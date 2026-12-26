//! Blender benzeri ileri ağ işlemleri: kenar pahı (Bevel), döngü kesme (Loop Cut),
//! yumuşatma (Subdivision Surface), aynalama (Mirror) ve kalınlaştırma (Solidify).

use super::csg::{self, P3};
use super::edit::{edge, Edge, MeshData};
use std::collections::{BTreeSet, HashMap, HashSet};

fn rodrigues(v: P3, axis: P3, a: f64) -> P3 {
    let (s, c) = a.sin_cos();
    csg::add(csg::add(csg::mul(v, c), csg::mul(csg::cross(axis, v), s)), csg::mul(axis, csg::dot(axis, v) * (1.0 - c)))
}

fn lerp(a: P3, b: P3, t: f64) -> P3 {
    csg::add(a, csg::mul(csg::sub(b, a), t))
}

impl MeshData {
    /// Kenarın iki yüzü: `a -> b` yönünde geçen yüz ve `b -> a` yönünde geçen yüz.
    fn edge_pair(&self, a: u32, b: u32) -> Option<(usize, usize)> {
        let (mut fl, mut fr) = (None, None);
        for (fi, f) in self.faces.iter().enumerate() {
            let n = f.len();
            for i in 0..n {
                let (x, y) = (f[i], f[(i + 1) % n]);
                if (x, y) == (a, b) {
                    if fl.replace(fi).is_some() {
                        return None;
                    }
                } else if (x, y) == (b, a) && fr.replace(fi).is_some() {
                    return None;
                }
            }
        }
        Some((fl?, fr?))
    }

    fn vertex_faces(&self, v: u32) -> Vec<usize> {
        (0..self.faces.len()).filter(|f| self.faces[*f].contains(&v)).collect()
    }

    /// Seçili kenarlara pah (Bevel) kırar; tek bölümlü (düz) pah. Ayrıntı için `bevel_edges_seg`.
    pub fn bevel_edges(&mut self, sel: &[Edge], width: f64) -> (usize, usize, Vec<usize>) {
        self.bevel_edges_seg(sel, width, 1)
    }

    /// Seçili kenarlara `width` genişliğinde, `segments` bölümlü pah kırar (1 = düz pah, >1 = yuvarlatılmış).
    /// Uç köşeler 3 veya daha çok yüze bağlı olabilir; kenarlar köşe paylaşmamalıdır.
    /// Dönen: (pahlanan kenar sayısı, atlanan sayısı, yeni pah yüzleri).
    pub fn bevel_edges_seg(&mut self, sel: &[Edge], width: f64, segments: usize) -> (usize, usize, Vec<usize>) {
        let k = segments.clamp(1, 32);
        let mut used: HashSet<u32> = HashSet::new();
        let (mut done, mut skipped) = (0, 0);
        let mut made = Vec::new();
        let sel: BTreeSet<Edge> = sel.iter().copied().collect();
        for (a, b) in sel {
            if used.contains(&a) || used.contains(&b) {
                skipped += 1;
                continue;
            }
            let Some((fl, fr)) = self.edge_pair(a, b) else {
                skipped += 1;
                continue;
            };
            let (va, vb) = (self.vertex_faces(a), self.vertex_faces(b));
            if va.len() < 3 || vb.len() < 3 {
                skipped += 1;
                continue;
            }
            let nb = |f: usize, v: u32, next: bool| {
                let face = &self.faces[f];
                let n = face.len();
                let i = face.iter().position(|x| *x == v).unwrap();
                face[if next { (i + 1) % n } else { (i + n - 1) % n }]
            };
            // Fl: ... p -> a -> b -> q ...   Fr: ... p2 -> b -> a -> q2 ...
            let (p, q) = (nb(fl, a, false), nb(fl, b, true));
            let (p2, q2) = (nb(fr, b, false), nb(fr, a, true));
            // a ucunda: p->a ... a->q2 ; b ucunda: q->b ve b->p2 yönünde geçen komşu yüzler.
            let has_dir = |g: usize, x: u32, y: u32| {
                let face = &self.faces[g];
                let n = face.len();
                (0..n).any(|i| face[i] == x && face[(i + 1) % n] == y)
            };
            let find = |list: &[usize], x: u32, y: u32| list.iter().copied().find(|g| *g != fl && *g != fr && has_dir(*g, x, y));
            let (ga1, ga2) = (find(&va, a, p), find(&va, q2, a));
            let (gb1, gb2) = (find(&vb, q, b), find(&vb, b, p2));
            if va.len() > 3 && (ga1.is_none() || ga2.is_none() || ga1 == ga2) || vb.len() > 3 && (gb1.is_none() || gb2.is_none() || gb1 == gb2) {
                skipped += 1;
                continue;
            }
            let pos = |s: &Self, from: u32, to: u32| {
                let (f, t) = (s.verts[from as usize], s.verts[to as usize]);
                let l = csg::len(csg::sub(t, f)).max(1e-9);
                lerp(f, t, (width / l).clamp(0.0, 0.45))
            };
            let (pa_l, pa_r) = (pos(self, a, p), pos(self, a, q2));
            let (pb_l, pb_r) = (pos(self, b, q), pos(self, b, p2));
            // Köşedeki yay: iki ucu birleştiren, orijinal köşeye doğru bombeli dairesel yay (rasyonel Bezier).
            let arc = |corner: P3, l: P3, r: P3| -> Vec<P3> {
                let (u, v) = (csg::sub(l, corner), csg::sub(r, corner));
                let cosg = (csg::dot(u, v) / (csg::len(u) * csg::len(v)).max(1e-12)).clamp(-1.0, 1.0);
                let w = (cosg.acos() / 2.0).sin().clamp(0.2, 1.0);
                (1..k)
                    .map(|i| {
                        let t = i as f64 / k as f64;
                        let (c0, c1, c2) = ((1.0 - t) * (1.0 - t), 2.0 * t * (1.0 - t) * w, t * t);
                        let s = c0 + c1 + c2;
                        csg::mul(csg::add(csg::add(csg::mul(l, c0), csg::mul(corner, c1)), csg::mul(r, c2)), 1.0 / s)
                    })
                    .collect()
            };
            let (arc_a, arc_b) = (arc(self.verts[a as usize], pa_l, pa_r), arc(self.verts[b as usize], pb_l, pb_r));
            let base = self.verts.len() as u32;
            self.verts.extend([pa_l, pa_r, pb_l, pb_r]);
            let (al, ar, bl, br) = (base, base + 1, base + 2, base + 3);
            let mut ida = Vec::new();
            for pt in &arc_a {
                self.verts.push(*pt);
                ida.push(self.verts.len() as u32 - 1);
            }
            let mut idb = Vec::new();
            for pt in &arc_b {
                self.verts.push(*pt);
                idb.push(self.verts.len() as u32 - 1);
            }
            let rev = |v: &[u32]| v.iter().rev().copied().collect::<Vec<u32>>();
            let cat = |parts: &[&[u32]]| parts.iter().flat_map(|p| p.iter().copied()).collect::<Vec<u32>>();
            let rep = |face: &mut Vec<u32>, v: u32, with: &[u32]| {
                let i = face.iter().position(|x| *x == v).unwrap();
                face.splice(i..=i, with.iter().copied());
            };
            let mut seen = HashSet::new();
            for &g in va.iter().chain(vb.iter()) {
                if !seen.insert(g) {
                    continue;
                }
                let face = self.faces[g].clone();
                let n = face.len();
                let mut f = face.clone();
                if face.contains(&a) {
                    let with: Option<Vec<u32>> = if g == fl {
                        Some(vec![al])
                    } else if g == fr {
                        Some(vec![ar])
                    } else if va.len() == 3 {
                        let i = face.iter().position(|x| *x == a).unwrap();
                        Some(if face[(i + 1) % n] == p { cat(&[&[ar], &rev(&ida), &[al]]) } else { cat(&[&[al], &ida, &[ar]]) })
                    } else if Some(g) == ga1 {
                        Some(vec![a, al])
                    } else if Some(g) == ga2 {
                        Some(vec![ar, a])
                    } else {
                        None
                    };
                    if let Some(w) = with {
                        rep(&mut f, a, &w);
                    }
                }
                if face.contains(&b) {
                    let with: Option<Vec<u32>> = if g == fl {
                        Some(vec![bl])
                    } else if g == fr {
                        Some(vec![br])
                    } else if vb.len() == 3 {
                        let i = face.iter().position(|x| *x == b).unwrap();
                        Some(if face[(i + 1) % n] == p2 { cat(&[&[bl], &idb, &[br]]) } else { cat(&[&[br], &rev(&idb), &[bl]]) })
                    } else if Some(g) == gb1 {
                        Some(vec![bl, b])
                    } else if Some(g) == gb2 {
                        Some(vec![b, br])
                    } else {
                        None
                    };
                    if let Some(w) = with {
                        rep(&mut f, b, &w);
                    }
                }
                self.faces[g] = f;
            }
            // Pah şeridi: bl..br ile al..ar profilleri arasında dörtgenler.
            let (pa, pb) = (cat(&[&[al], &ida, &[ar]]), cat(&[&[bl], &idb, &[br]]));
            for i in 0..k {
                self.faces.push(vec![pb[i], pa[i], pa[i + 1], pb[i + 1]]);
                made.push(self.faces.len() - 1);
            }
            // 4+ yüzlü köşelerde köşe korunur; boşluğu küçük bir kapak yüzü kapatır.
            if va.len() > 3 {
                self.faces.push(cat(&[&[al, a, ar], &rev(&ida)]));
                made.push(self.faces.len() - 1);
            }
            if vb.len() > 3 {
                self.faces.push(cat(&[&[b, bl], &idb, &[br]]));
                made.push(self.faces.len() - 1);
            }
            used.insert(a);
            used.insert(b);
            done += 1;
        }
        self.cleanup_keep_order();
        (done, skipped, made)
    }

    /// Kullanılmayan köşeleri atar (yüz sırası değişmez).
    fn cleanup_keep_order(&mut self) {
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

    /// Döngü kesme (Loop Cut): kenarın geçtiği dörtgen halkayı `cuts` adet eşit aralıklı kesitle böler.
    /// Dönen: yeni kesit kenarları.
    pub fn loop_cut(&mut self, start: Edge, cuts: usize) -> Result<Vec<Edge>, String> {
        let cuts = cuts.clamp(1, 32);
        let ef = self.edge_faces();
        let Some(first) = ef.get(&start) else { return Err("Kenar bulunamadı.".into()) };
        let opposite = |face: &Vec<u32>, e: Edge| -> Option<Edge> {
            if face.len() != 4 {
                return None;
            }
            let i = (0..4).find(|i| edge(face[*i], face[(i + 1) % 4]) == e)?;
            Some(edge(face[(i + 2) % 4], face[(i + 3) % 4]))
        };
        let mut ring: BTreeSet<Edge> = BTreeSet::new();
        let mut ring_faces: BTreeSet<usize> = BTreeSet::new();
        ring.insert(start);
        for &f0 in first {
            let (mut f, mut e) = (f0, start);
            while !ring_faces.contains(&f) {
                let Some(opp) = opposite(&self.faces[f], e) else { break };
                ring_faces.insert(f);
                ring.insert(opp);
                let Some(next) = ef.get(&opp).and_then(|v| if v.len() == 2 { v.iter().copied().find(|x| *x != f) } else { None }) else { break };
                f = next;
                e = opp;
            }
        }
        if ring_faces.is_empty() {
            return Err("Döngü kesme için kenarın dörtgen yüzlere bağlı olması gerekir.".into());
        }
        // Her halka kenarına `cuts` köşe (küçük numaralı uçtan büyüğe doğru).
        let mut pts: HashMap<Edge, Vec<u32>> = HashMap::new();
        for e in &ring {
            let (p, q) = (self.verts[e.0 as usize], self.verts[e.1 as usize]);
            let mut ids = Vec::new();
            for k in 1..=cuts {
                self.verts.push(lerp(p, q, k as f64 / (cuts + 1) as f64));
                ids.push(self.verts.len() as u32 - 1);
            }
            pts.insert(*e, ids);
        }
        let along = |pts: &HashMap<Edge, Vec<u32>>, from: u32, to: u32| -> Vec<u32> {
            let e = edge(from, to);
            let mut v = pts[&e].clone();
            if from > to {
                v.reverse();
            }
            v
        };
        let old = std::mem::take(&mut self.faces);
        let old_finish = std::mem::take(&mut self.face_finish);
        let mut finish = Vec::new();
        let mut cut_edges = Vec::new();
        for (fi, face) in old.iter().enumerate() {
            let fin = old_finish.get(fi).copied().flatten();
            if ring_faces.contains(&fi) {
                let i = (0..4).find(|i| ring.contains(&edge(face[*i], face[(i + 1) % 4]))).unwrap();
                let v: Vec<u32> = (0..4).map(|k| face[(i + k) % 4]).collect();
                let pp = along(&pts, v[0], v[1]);
                let qq = along(&pts, v[3], v[2]);
                let mut top = vec![v[0]];
                top.extend(&pp);
                top.push(v[1]);
                let mut bot = vec![v[3]];
                bot.extend(&qq);
                bot.push(v[2]);
                for k in 0..=cuts {
                    self.faces.push(vec![top[k], top[k + 1], bot[k + 1], bot[k]]);
                    finish.push(fin);
                }
                for k in 1..=cuts {
                    cut_edges.push(edge(top[k], bot[k]));
                }
            } else {
                let n = face.len();
                let mut nf = Vec::new();
                for j in 0..n {
                    nf.push(face[j]);
                    let e = edge(face[j], face[(j + 1) % n]);
                    if ring.contains(&e) {
                        nf.extend(along(&pts, face[j], face[(j + 1) % n]));
                    }
                }
                self.faces.push(nf);
                finish.push(fin);
            }
        }
        if old_finish.iter().any(|f| f.is_some()) {
            self.face_finish = finish;
        }
        cut_edges.sort();
        cut_edges.dedup();
        Ok(cut_edges)
    }

    /// Catmull-Clark yumuşatma (Subdivision Surface); bir seviye. Tüm yüzler dörtgen olur.
    pub fn smooth_subdivide(&mut self) {
        let nf = self.faces.len();
        if nf == 0 {
            return;
        }
        let fpt: Vec<P3> = (0..nf).map(|f| super::edit::centroid(&self.faces[f].iter().map(|v| self.verts[*v as usize]).collect::<Vec<_>>())).collect();
        let ef = self.edge_faces();
        let nv = self.verts.len();
        let mut vert_faces: Vec<Vec<usize>> = vec![Vec::new(); nv];
        for (fi, f) in self.faces.iter().enumerate() {
            for v in f {
                vert_faces[*v as usize].push(fi);
            }
        }
        // Kenar noktaları
        let mut new_verts: Vec<P3> = Vec::new();
        let mut face_id = Vec::new();
        for p in &fpt {
            new_verts.push(*p);
            face_id.push(nv as u32 + new_verts.len() as u32 - 1);
        }
        let mut edge_id: HashMap<Edge, u32> = HashMap::new();
        let mut nbrs: Vec<Vec<u32>> = vec![Vec::new(); nv];
        let mut boundary: Vec<Vec<u32>> = vec![Vec::new(); nv];
        // Sıra deterministik olmalı (Multires seviyeleri aynı köşe sırasına dayanır).
        let mut ef_sorted: Vec<(&Edge, &Vec<usize>)> = ef.iter().collect();
        ef_sorted.sort_by_key(|(e, _)| **e);
        for (e, fs) in ef_sorted {
            let (p, q) = (self.verts[e.0 as usize], self.verts[e.1 as usize]);
            let pt = if fs.len() == 2 {
                let avg = csg::mul(csg::add(csg::add(p, q), csg::add(fpt[fs[0]], fpt[fs[1]])), 0.25);
                nbrs[e.0 as usize].push(e.1);
                nbrs[e.1 as usize].push(e.0);
                avg
            } else {
                nbrs[e.0 as usize].push(e.1);
                nbrs[e.1 as usize].push(e.0);
                if fs.len() == 1 {
                    boundary[e.0 as usize].push(e.1);
                    boundary[e.1 as usize].push(e.0);
                }
                csg::mul(csg::add(p, q), 0.5)
            };
            new_verts.push(pt);
            edge_id.insert(*e, nv as u32 + new_verts.len() as u32 - 1);
        }
        // Eski köşelerin yeni konumu
        let mut moved = self.verts.clone();
        for v in 0..nv {
            let p = self.verts[v];
            let n = vert_faces[v].len() as f64;
            if n == 0.0 {
                continue;
            }
            if !boundary[v].is_empty() {
                if boundary[v].len() == 2 {
                    let s = csg::add(self.verts[boundary[v][0] as usize], self.verts[boundary[v][1] as usize]);
                    moved[v] = csg::mul(csg::add(csg::mul(p, 6.0), s), 1.0 / 8.0);
                }
                continue;
            }
            let f_avg = csg::mul(vert_faces[v].iter().fold([0.0; 3], |s, f| csg::add(s, fpt[*f])), 1.0 / n);
            let mut r = [0.0; 3];
            let deg = nbrs[v].len() as f64;
            for w in &nbrs[v] {
                r = csg::add(r, csg::mul(csg::add(p, self.verts[*w as usize]), 0.5));
            }
            let r_avg = csg::mul(r, 1.0 / deg.max(1.0));
            moved[v] = csg::mul(csg::add(csg::add(f_avg, csg::mul(r_avg, 2.0)), csg::mul(p, n - 3.0)), 1.0 / n);
        }
        let old = std::mem::take(&mut self.faces);
        let old_finish = std::mem::take(&mut self.face_finish);
        let mut finish = Vec::new();
        for (fi, face) in old.iter().enumerate() {
            let n = face.len();
            for i in 0..n {
                let prev = edge_id[&edge(face[(i + n - 1) % n], face[i])];
                let next = edge_id[&edge(face[i], face[(i + 1) % n])];
                self.faces.push(vec![face[i], next, face_id[fi], prev]);
                finish.push(old_finish.get(fi).copied().flatten());
            }
        }
        if old_finish.iter().any(|f| f.is_some()) {
            self.face_finish = finish;
        }
        moved.extend(new_verts);
        self.verts = moved;
    }

    /// Aynalama (Mirror): `axis` (0=X, 1=Y, 2=Z) için sınır kutusunun `positive` ise üst, değilse alt yüzü
    /// düzlem alınır; ağın aynadaki kopyası eklenir, düzlem üzerindeki köşeler kaynaşır.
    pub fn mirror(&mut self, axis: usize, positive: bool) -> usize {
        if self.verts.is_empty() || axis > 2 {
            return 0;
        }
        let plane = if positive {
            self.verts.iter().map(|v| v[axis]).fold(f64::MIN, f64::max)
        } else {
            self.verts.iter().map(|v| v[axis]).fold(f64::MAX, f64::min)
        };
        let n = self.verts.len();
        let mut map = vec![0u32; n];
        let mut added = 0;
        for i in 0..n {
            let v = self.verts[i];
            if (v[axis] - plane).abs() < 0.5 {
                map[i] = i as u32;
            } else {
                let mut m = v;
                m[axis] = 2.0 * plane - v[axis];
                self.verts.push(m);
                map[i] = self.verts.len() as u32 - 1;
                added += 1;
            }
        }
        let count = self.faces.len();
        for fi in 0..count {
            let mut f: Vec<u32> = self.faces[fi].iter().map(|v| map[*v as usize]).collect();
            f.reverse();
            self.faces.push(f);
        }
        let mut fin = self.face_finish.clone();
        fin.resize(count, None);
        fin.extend(fin.clone());
        // Düzlem üzerindeki yüzler (orijinal + ayna) iç duvar olur; ikisi de silinir.
        let on_plane = |f: &Vec<u32>| f.iter().all(|v| (*v as usize) < n && map[*v as usize] == *v);
        let keep: Vec<bool> = self.faces.iter().map(|f| !(on_plane(f) && self.face_in_plane(f, axis, plane))).collect();
        let mut i = 0;
        self.faces.retain(|_| {
            i += 1;
            keep[i - 1]
        });
        let mut j = 0;
        fin.retain(|_| {
            j += 1;
            keep[j - 1]
        });
        if fin.iter().any(|f| f.is_some()) {
            self.face_finish = fin;
        }
        self.cleanup();
        added
    }

    fn face_in_plane(&self, f: &[u32], axis: usize, plane: f64) -> bool {
        f.iter().all(|v| (self.verts[*v as usize][axis] - plane).abs() < 0.5)
    }

    /// Kenar halkası (Edge Loop): kenardan başlayıp 4 kenarlı köşelerden düz devam eder.
    pub fn edge_loop(&self, start: Edge) -> Vec<Edge> {
        let ef = self.edge_faces();
        let mut inc: HashMap<u32, Vec<Edge>> = HashMap::new();
        for e in ef.keys() {
            inc.entry(e.0).or_default().push(*e);
            inc.entry(e.1).or_default().push(*e);
        }
        let mut out: BTreeSet<Edge> = BTreeSet::new();
        out.insert(start);
        for dir in [start.1, start.0] {
            let (mut cur, mut v) = (start, dir);
            loop {
                let Some(list) = inc.get(&v) else { break };
                if list.len() != 4 {
                    break;
                }
                let cur_faces: HashSet<usize> = ef[&cur].iter().copied().collect();
                let next: Vec<Edge> = list.iter().copied().filter(|e| *e != cur && !ef[e].iter().any(|f| cur_faces.contains(f))).collect();
                if next.len() != 1 {
                    break;
                }
                let n = next[0];
                if !out.insert(n) {
                    break;
                }
                v = if n.0 == v { n.1 } else { n.0 };
                cur = n;
            }
        }
        out.into_iter().collect()
    }

    /// Kenar halkası kesiti (Edge Ring): kenarın geçtiği dörtgenler boyunca paralel kenarlar.
    pub fn edge_ring(&self, start: Edge) -> Vec<Edge> {
        let ef = self.edge_faces();
        let mut ring: BTreeSet<Edge> = BTreeSet::new();
        let mut seen: HashSet<usize> = HashSet::new();
        ring.insert(start);
        let Some(first) = ef.get(&start) else { return vec![start] };
        for &f0 in first {
            let (mut f, mut e) = (f0, start);
            while seen.insert(f) {
                let face = &self.faces[f];
                if face.len() != 4 {
                    break;
                }
                let Some(i) = (0..4).find(|i| edge(face[*i], face[(i + 1) % 4]) == e) else { break };
                let opp = edge(face[(i + 2) % 4], face[(i + 3) % 4]);
                ring.insert(opp);
                let Some(next) = ef.get(&opp).filter(|v| v.len() == 2).and_then(|v| v.iter().copied().find(|x| *x != f)) else { break };
                f = next;
                e = opp;
            }
        }
        ring.into_iter().collect()
    }

    /// İki halka arasına dörtgenlerle köprü kurar. Halkalar, kaldırılan yüzlerin yönünde verilir.
    fn bridge_rings(&mut self, a: &[u32], b: &[u32]) -> Result<Vec<usize>, String> {
        let n = a.len();
        if n != b.len() || n < 3 {
            return Err(format!("İki halkanın köşe sayısı eşit olmalı ({} ve {}).", a.len(), b.len()));
        }
        let mut best = (f64::MAX, 0usize);
        for s in 0..n {
            let mut sum = 0.0;
            for i in 0..n {
                sum += csg::len(csg::sub(self.verts[a[i] as usize], self.verts[b[(s + n - i) % n] as usize]));
            }
            if sum < best.0 {
                best = (sum, s);
            }
        }
        let s = best.1;
        let mut made = Vec::new();
        for i in 0..n {
            let (a0, a1) = (a[i], a[(i + 1) % n]);
            let (b0, b1) = (b[(s + 2 * n - i - 1) % n], b[(s + n - i) % n]);
            self.faces.push(vec![a0, a1, b0, b1]);
            made.push(self.faces.len() - 1);
        }
        Ok(made)
    }

    /// Seçili yüzlerden iki ayrı grup arasında köprü kurar; seçili yüzler silinir.
    pub fn bridge_faces(&mut self, sel: &[usize]) -> Result<Vec<usize>, String> {
        let set: BTreeSet<usize> = sel.iter().copied().filter(|f| *f < self.faces.len()).collect();
        let ef = self.edge_faces();
        let mut groups: Vec<BTreeSet<usize>> = Vec::new();
        let mut left = set.clone();
        while let Some(&f0) = left.iter().next() {
            let mut g = BTreeSet::new();
            let mut stack = vec![f0];
            while let Some(f) = stack.pop() {
                if !left.remove(&f) {
                    continue;
                }
                g.insert(f);
                let face = &self.faces[f];
                for i in 0..face.len() {
                    if let Some(fs) = ef.get(&edge(face[i], face[(i + 1) % face.len()])) {
                        stack.extend(fs.iter().copied().filter(|x| set.contains(x)));
                    }
                }
            }
            groups.push(g);
        }
        if groups.len() != 2 {
            return Err(format!("Köprü için birbirinden ayrı tam iki yüz grubu seçin (şu an {}).", groups.len()));
        }
        let ra = self.boundary_ring(&groups[0])?;
        let rb = self.boundary_ring(&groups[1])?;
        if ra.len() != rb.len() {
            return Err(format!("İki yüz grubunun sınır köşe sayısı eşit olmalı ({} ve {}).", ra.len(), rb.len()));
        }
        let mut idx = 0;
        self.faces.retain(|_| {
            idx += 1;
            !set.contains(&(idx - 1))
        });
        let made = self.bridge_rings(&ra, &rb)?;
        self.cleanup_keep_order();
        Ok(made)
    }

    /// Seçili açık (tek yüzlü) kenarlardan oluşan iki kapalı halka arasında köprü kurar.
    pub fn bridge_edges(&mut self, sel: &[Edge]) -> Result<Vec<usize>, String> {
        let ef = self.edge_faces();
        let mut dir: HashMap<u32, Vec<u32>> = HashMap::new();
        for e in sel {
            let Some(fs) = ef.get(e) else { continue };
            if fs.len() != 1 {
                return Err("Köprü için açık (tek yüze bağlı) kenarlar seçin; kapalı ağda yüz kipinde iki yüz seçin.".into());
            }
            let face = &self.faces[fs[0]];
            let n = face.len();
            let i = (0..n).find(|i| edge(face[*i], face[(i + 1) % n]) == *e).unwrap();
            // Köprü dörtgeni mevcut yüzün tersi yönde geçer; halka yönü yüzün tersidir.
            dir.entry(face[(i + 1) % n]).or_default().push(face[i]);
        }
        let mut rings: Vec<Vec<u32>> = Vec::new();
        let mut left: BTreeSet<u32> = dir.keys().copied().collect();
        while let Some(&s) = left.iter().next() {
            let mut ring = vec![s];
            left.remove(&s);
            let mut cur = s;
            loop {
                let nexts = dir.get(&cur).cloned().unwrap_or_default();
                if nexts.len() != 1 {
                    return Err("Seçili kenarlar kapalı ve ayrık halkalar oluşturmuyor.".into());
                }
                let n = nexts[0];
                if n == s {
                    break;
                }
                if !left.remove(&n) {
                    return Err("Seçili kenarlar kapalı ve ayrık halkalar oluşturmuyor.".into());
                }
                ring.push(n);
                cur = n;
            }
            rings.push(ring);
        }
        if rings.len() != 2 {
            return Err(format!("Köprü için tam iki kapalı kenar halkası seçin (şu an {}).", rings.len()));
        }
        // Halka yönleri mevcut yüzlerin tersidir; bridge_rings kaldırılmış yüz yönü bekler.
        let (a, b) = (rings[0].clone(), rings[1].clone());
        let made = self.bridge_rings(&a, &b)?;
        Ok(made)
    }

    /// Seçili yüzleri eksen çevresinde döndürerek yüzey oluşturur (Spin / Lathe).
    /// `angle` derece; 360 ise kapalı döner ve seçili yüzler silinir. Dönen: yeni yüzler.
    pub fn spin_faces(&mut self, sel: &[usize], axis: usize, pivot: P3, angle: f64, steps: usize) -> Result<Vec<usize>, String> {
        let sel: BTreeSet<usize> = sel.iter().copied().filter(|f| *f < self.faces.len()).collect();
        if sel.is_empty() {
            return Err("Döndürmek için en az bir yüz seçin.".into());
        }
        let steps = steps.clamp(2, 128);
        let full = (angle.abs() - 360.0).abs() < 1e-6;
        let angle = angle.clamp(-360.0, 360.0);
        let mut dir_edges: HashSet<(u32, u32)> = HashSet::new();
        for f in &sel {
            let face = &self.faces[*f];
            for i in 0..face.len() {
                dir_edges.insert((face[i], face[(i + 1) % face.len()]));
            }
        }
        let boundary: Vec<(u32, u32)> = {
            let mut v: Vec<(u32, u32)> = dir_edges.iter().copied().filter(|(a, b)| !dir_edges.contains(&(*b, *a))).collect();
            v.sort();
            v
        };
        if boundary.is_empty() {
            return Err("Seçili yüzlerin açık bir sınırı yok.".into());
        }
        let used: BTreeSet<u32> = sel.iter().flat_map(|f| self.faces[*f].iter().copied()).collect();
        let ax = {
            let mut a = [0.0; 3];
            a[axis.min(2)] = 1.0;
            a
        };
        let rot = |p: P3, a: f64| csg::add(pivot, rodrigues(csg::sub(p, pivot), ax, a));
        let build = |sign: f64| -> (Vec<P3>, Vec<Vec<u32>>, HashMap<(u32, usize), u32>) {
            let mut verts: Vec<P3> = Vec::new();
            let mut ids: HashMap<(u32, usize), u32> = HashMap::new();
            let ring_count = if full { steps } else { steps + 1 };
            let base = self.verts.len() as u32;
            for v in &used {
                let p = self.verts[*v as usize];
                let r = csg::sub(p, pivot);
                let off_axis = (0..3).filter(|k| *k != axis.min(2)).map(|k| r[k] * r[k]).sum::<f64>().sqrt();
                for k in 0..ring_count {
                    if k == 0 || off_axis < 0.5 {
                        ids.insert((*v, k), *v);
                    } else {
                        verts.push(rot(p, sign * angle.to_radians() * k as f64 / steps as f64));
                        ids.insert((*v, k), base + verts.len() as u32 - 1);
                    }
                }
            }
            let mut faces = Vec::new();
            for (a, b) in &boundary {
                for k in 0..steps {
                    let k1 = if full { (k + 1) % steps } else { k + 1 };
                    faces.push(vec![ids[&(*b, k)], ids[&(*a, k)], ids[&(*a, k1)], ids[&(*b, k1)]]);
                }
            }
            if !full {
                for f in &sel {
                    let mut cap: Vec<u32> = self.faces[*f].iter().map(|v| ids[&(*v, steps)]).collect();
                    cap.reverse();
                    faces.push(cap);
                }
            }
            (verts, faces, ids)
        };
        let volume = |verts: &Vec<P3>, faces: &Vec<Vec<u32>>, this: &MeshData| -> f64 {
            let all = |v: u32| if (v as usize) < this.verts.len() { this.verts[v as usize] } else { verts[v as usize - this.verts.len()] };
            let mut vol = 0.0;
            let shell: Vec<&Vec<u32>> = faces.iter().chain(if full { [].iter() } else { [].iter() }).collect();
            let mut polys: Vec<Vec<u32>> = shell.into_iter().cloned().collect();
            if !full {
                for f in &sel {
                    polys.push(this.faces[*f].clone());
                }
            }
            for f in polys {
                for i in 1..f.len().saturating_sub(1) {
                    let (a, b, c) = (all(f[0]), all(f[i]), all(f[i + 1]));
                    vol += csg::dot(a, csg::cross(b, c)) / 6.0;
                }
            }
            vol
        };
        let (mut verts, mut faces, _) = build(1.0);
        if volume(&verts, &faces, self) < 0.0 {
            let r = build(-1.0);
            verts = r.0;
            faces = r.1;
        }
        self.verts.extend(verts);
        let start = self.faces.len();
        self.faces.extend(faces);
        let new_count = self.faces.len() - start;
        if full {
            let mut i = 0;
            self.faces = std::mem::take(&mut self.faces)
                .into_iter()
                .filter(|_| {
                    i += 1;
                    !(sel.contains(&(i - 1)))
                })
                .collect();
        }
        self.cleanup_keep_order();
        // Dejenere (üçgene inen) yüzler için temizlik
        let before = self.faces.len();
        for f in &mut self.faces {
            let mut v: Vec<u32> = Vec::new();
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
        self.faces.retain(|f| f.len() >= 3);
        let _ = before;
        let total = self.faces.len();
        Ok((total.saturating_sub(new_count)..total).collect())
    }

    /// Kalınlaştırma (Solidify): yüzeye `thickness` kalınlık verir (içeri doğru; negatifse dışarı).
    /// Açık kenarlara kenar bandı eklenir.
    pub fn solidify(&mut self, thickness: f64) {
        let n = self.verts.len();
        let mut normal = vec![[0.0; 3]; n];
        for f in 0..self.faces.len() {
            let fnorm = self.face_normal(f);
            for v in &self.faces[f] {
                normal[*v as usize] = csg::add(normal[*v as usize], fnorm);
            }
        }
        for (i, nm) in normal.iter().enumerate() {
            let l = csg::len(*nm);
            let u = if l < 1e-9 { [0.0, 0.0, 1.0] } else { csg::mul(*nm, 1.0 / l) };
            self.verts.push(csg::sub(self.verts[i], csg::mul(u, thickness)));
        }
        let count = self.faces.len();
        let mut directed: HashSet<(u32, u32)> = HashSet::new();
        for f in &self.faces[..count] {
            for i in 0..f.len() {
                directed.insert((f[i], f[(i + 1) % f.len()]));
            }
        }
        for fi in 0..count {
            let mut f: Vec<u32> = self.faces[fi].iter().map(|v| v + n as u32).collect();
            f.reverse();
            self.faces.push(f);
        }
        let mut rim: Vec<(u32, u32)> = directed.iter().copied().filter(|(a, b)| !directed.contains(&(*b, *a))).collect();
        rim.sort();
        for (a, b) in rim {
            self.faces.push(vec![b, a, a + n as u32, b + n as u32]);
        }
        if self.face_finish.iter().any(|f| f.is_some()) {
            let mut fin = self.face_finish.clone();
            fin.resize(count, None);
            let inner = fin.clone();
            fin.extend(inner);
            self.face_finish = fin;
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

    fn volume(m: &MeshData) -> f64 {
        let mut v = 0.0;
        for fi in 0..m.faces.len() {
            for t in m.face_triangles(fi) {
                let (a, b, c) = (m.verts[t[0] as usize], m.verts[t[1] as usize], m.verts[t[2] as usize]);
                v += csg::dot(a, csg::cross(b, c)) / 6.0;
            }
        }
        v
    }

    fn closed(m: &MeshData) -> bool {
        m.edge_faces().values().all(|f| f.len() == 2)
    }

    #[test]
    fn kenar_pahi_kupu_kapali_tutar() {
        let mut m = cube();
        let v0 = volume(&m);
        let e = m.edges()[0];
        let (done, skipped, made) = m.bevel_edges(&[e], 200.0);
        assert_eq!((done, skipped, made.len()), (1, 0, 1));
        assert_eq!(m.faces.len(), 7);
        assert!(closed(&m));
        let v1 = volume(&m);
        assert!(v1 > 0.0 && v1 < v0, "{v0} {v1}");
    }

    #[test]
    fn dongu_kesme_kupu_bolur() {
        let mut m = cube();
        let v0 = volume(&m);
        let e = m.edges()[0];
        let cuts = m.loop_cut(e, 2).unwrap();
        assert_eq!(cuts.len(), 8);
        assert_eq!(m.faces.len(), 6 + 4 * 2);
        assert!(closed(&m));
        assert!((volume(&m) - v0).abs() < 1.0);
    }

    #[test]
    fn yumusatma_kapali_ve_kucuk() {
        let mut m = cube();
        let v0 = volume(&m);
        m.smooth_subdivide();
        assert_eq!(m.faces.len(), 24);
        assert!(closed(&m));
        let v1 = volume(&m);
        assert!(v1 > 0.0 && v1 < v0);
    }

    #[test]
    fn aynalama_hacmi_ikiler() {
        let mut m = cube();
        let v0 = volume(&m);
        m.mirror(0, true);
        assert!(closed(&m));
        assert!((volume(&m) - 2.0 * v0).abs() < 1.0);
        assert_eq!(m.verts.len(), 12);
    }

    #[test]
    fn kalinlastirma_acik_yuzeyi_kapatir() {
        let mut m = cube();
        m.delete_faces(&[0]);
        m.solidify(50.0);
        assert!(closed(&m));
    }

    fn two_cubes() -> MeshData {
        let mut polys = mesh::cuboid(1000.0, 1000.0, 1000.0, 0.0, 1, [1, 2, 3]);
        let mut other = mesh::cuboid(1000.0, 1000.0, 1000.0, 0.0, 1, [1, 2, 3]);
        for p in &mut other {
            for q in &mut p.pts {
                q[0] += 3000.0;
            }
        }
        polys.extend(other);
        MeshData::from_polys(&polys)
    }

    #[test]
    fn kenar_halkasi_ve_kesiti() {
        let mut m = cube();
        let e = m.edges()[0];
        assert_eq!(m.edge_ring(e).len(), 4);
        let cuts = m.loop_cut(e, 1).unwrap();
        assert_eq!(m.edge_loop(cuts[0]).len(), 4);
    }

    #[test]
    fn yuz_koprusu_iki_kupu_baglar() {
        let mut m = two_cubes();
        // Birbirine bakan yüzleri bul (x ekseninde en yakın iki yüz).
        let mut best = None;
        for a in 0..m.faces.len() {
            for b in 0..m.faces.len() {
                let (na, nb) = (m.face_normal(a), m.face_normal(b));
                if na[0] > 0.9 && nb[0] < -0.9 && m.face_center(a)[0] < m.face_center(b)[0] {
                    let d = m.face_center(b)[0] - m.face_center(a)[0];
                    if best.is_none_or(|(_, _, bd)| d < bd) {
                        best = Some((a, b, d));
                    }
                }
            }
        }
        let (a, b, _) = best.unwrap();
        let made = m.bridge_faces(&[a, b]).unwrap();
        assert_eq!(made.len(), 4);
        assert_eq!(m.faces.len(), 10 + 4);
        assert!(closed(&m));
        assert!(volume(&m) > 2.0e9);
    }

    #[test]
    fn spin_dikdortgeni_halka_yapar() {
        let polys = vec![csg::Poly { pts: vec![[1000.0, 0.0, 0.0], [2000.0, 0.0, 0.0], [2000.0, 0.0, 500.0], [1000.0, 0.0, 500.0]], color: [1, 2, 3] }];
        let mut m = MeshData::from_polys(&polys);
        let made = m.spin_faces(&[0], 2, [0.0; 3], 360.0, 12).unwrap();
        assert_eq!(made.len(), 4 * 12);
        assert!(closed(&m));
        assert!(volume(&m) > 0.0);
        // Kısmi dönüş: kapaklar eklenir, hacim yine pozitif ve kapalı.
        let mut m = MeshData::from_polys(&polys);
        m.spin_faces(&[0], 2, [0.0; 3], 90.0, 6).unwrap();
        assert!(closed(&m));
        assert!(volume(&m) > 0.0);
    }
}
