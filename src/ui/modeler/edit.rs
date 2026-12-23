//! Ağ düzenleme: köşe, kenar ve yüz seçimi ile işlemleri.

use crate::ui::icons::{self, Icon};
use super::view::{rodrigues, Gizmo, View, Xform, USER_AXES};
use super::{keys, EvApp};
use crate::solid::csg;
use crate::solid::edit::{edge, Edge, MeshData};
use crate::solid::{Shape, Solid, P3};
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Stroke};
use std::collections::{BTreeSet, HashSet};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sub {
    Vert,
    Edge,
    Face,
}

impl Sub {
    pub const ALL: [Sub; 3] = [Sub::Vert, Sub::Edge, Sub::Face];
    pub fn label(self) -> &'static str {
        match self {
            Sub::Vert => "Köşe",
            Sub::Edge => "Kenar",
            Sub::Face => "Yüz",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Edit {
    pub solid: u64,
    pub sub: Sub,
    pub verts: BTreeSet<u32>,
    pub edges: BTreeSet<Edge>,
    pub faces: BTreeSet<usize>,
    pub xray: bool,
}

impl Edit {
    pub fn new(solid: u64) -> Self {
        Self { solid, sub: Sub::Face, verts: BTreeSet::new(), edges: BTreeSet::new(), faces: BTreeSet::new(), xray: false }
    }
    pub fn clear(&mut self) {
        self.verts.clear();
        self.edges.clear();
        self.faces.clear();
    }
    pub fn count(&self) -> usize {
        match self.sub {
            Sub::Vert => self.verts.len(),
            Sub::Edge => self.edges.len(),
            Sub::Face => self.faces.len(),
        }
    }
    /// Seçimin dokunduğu köşeler.
    pub fn affected(&self, m: &MeshData) -> Vec<u32> {
        let mut set = BTreeSet::new();
        match self.sub {
            Sub::Vert => set.extend(self.verts.iter().copied()),
            Sub::Edge => {
                for e in &self.edges {
                    set.insert(e.0);
                    set.insert(e.1);
                }
            }
            Sub::Face => {
                for f in &self.faces {
                    if let Some(face) = m.faces.get(*f) {
                        set.extend(face.iter().copied());
                    }
                }
            }
        }
        set.into_iter().filter(|v| (*v as usize) < m.verts.len()).collect()
    }
    /// Köşe sayısı artık geçerli olmayan seçimleri atar.
    pub fn validate(&mut self, m: &MeshData) {
        let n = m.verts.len() as u32;
        self.verts.retain(|v| *v < n);
        self.edges.retain(|e| e.0 < n && e.1 < n);
        self.faces.retain(|f| *f < m.faces.len());
    }
}

/// Bir karedeki ağın dünya koordinatlı görünümü.
pub struct EditView {
    pub world: Vec<P3>,
    pub front: Vec<bool>,
    pub vis_v: Vec<bool>,
    pub edges: Vec<(Edge, bool)>,
}

impl EditView {
    pub fn build(view: &View, solid: &Solid, m: &MeshData, xray: bool) -> Self {
        let world: Vec<P3> = m.verts.iter().map(|v| solid.apply(*v)).collect();
        let mirrored = solid.scale[0] * solid.scale[1] * solid.scale[2] < 0.0;
        let mut front = Vec::with_capacity(m.faces.len());
        let mut vis_v = vec![xray; m.verts.len()];
        for f in 0..m.faces.len() {
            let pts: Vec<P3> = m.faces[f].iter().map(|v| world[*v as usize]).collect();
            let mut n = [0.0; 3];
            for i in 0..pts.len() {
                let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                n[0] += (a[1] - b[1]) * (a[2] + b[2]);
                n[1] += (a[2] - b[2]) * (a[0] + b[0]);
                n[2] += (a[0] - b[0]) * (a[1] + b[1]);
            }
            if mirrored {
                n = csg::mul(n, -1.0);
            }
            let c = super::edit_centroid(&pts);
            let is_front = view.faces_camera(c, n);
            front.push(is_front);
            if is_front {
                for v in &m.faces[f] {
                    vis_v[*v as usize] = true;
                }
            }
        }
        let ef = m.edge_faces();
        let edges = m.edges().into_iter().map(|e| (e, xray || ef.get(&e).is_some_and(|fs| fs.iter().any(|f| front[*f])))).collect();
        Self { world, front, vis_v, edges }
    }
}

impl EvApp {
    pub(super) fn edit_solid(&self) -> Option<&Solid> {
        let e = self.modeler.edit.as_ref()?;
        self.project.solids.iter().find(|s| s.id == e.solid)
    }

    pub fn model_enter_edit(&mut self) {
        let ids = self.modeler.selected.clone();
        let [id] = ids[..] else {
            return self.model_fail("Düzenlemek için tek bir cisim seçin.".into());
        };
        let Some(i) = self.project.solids.iter().position(|s| s.id == id) else { return };
        if !matches!(self.project.solids[i].shape, Shape::Mesh(_)) {
            self.commit();
            let data = self.project.solids[i].to_mesh_data();
            if data.faces.is_empty() {
                return self.model_fail("Cisim boş; düzenlenemez.".into());
            }
            self.project.solids[i].shape = Shape::Mesh(data);
            self.model_done("Cisim düzenlenebilir ağa çevrildi (ölçüler artık köşelerden değiştirilir). Geri almak için Ctrl+Z.".into());
        }
        self.modeler.edit = Some(Edit::new(id));
        self.modeler.tool = super::view::Tool3::Select;
        self.modeler.message = "Düzenleme: köşe/kenar/yüz seçin. Q seç, W taşı, E döndür, R ölçekle; Enter çıkış.".into();
    }

    pub fn model_exit_edit(&mut self) {
        self.modeler.cut_mode = false;
        self.modeler.cut_first = None;
        self.modeler.edit = None;
        self.modeler.gdrag = None;
        self.modeler.marquee = None;
    }

    pub fn model_toggle_edit(&mut self) {
        if self.modeler.edit.is_some() {
            self.model_exit_edit();
        } else {
            self.model_enter_edit();
        }
    }

    fn edit_index(&self) -> Option<usize> {
        let e = self.modeler.edit.as_ref()?;
        self.project.solids.iter().position(|s| s.id == e.solid)
    }

    /// Ağı değiştirir (geri alma noktası ekler); `f` isteğe bağlı bir ileti döndürür.
    fn edit_apply(&mut self, f: impl FnOnce(&mut MeshData, &mut Edit) -> Option<String>) {
        let Some(i) = self.edit_index() else { return };
        self.commit();
        let mut edit = self.modeler.edit.take().unwrap();
        let mut message = None;
        if let Shape::Mesh(m) = &mut self.project.solids[i].shape {
            let old = m.clone();
            message = f(m, &mut edit);
            // Yüz malzemeleri, işlemin değiştirdiği yüz yapısına taşınır (işlem kendisi atadıysa dokunulmaz).
            if m.face_finish == old.face_finish {
                m.inherit_finish(&old);
            }
            edit.validate(m);
        }
        self.modeler.edit = Some(edit);
        if let Some(msg) = message {
            self.model_done(msg);
        }
    }

    pub fn edit_select_all(&mut self) {
        let Some(i) = self.edit_index() else { return };
        let Shape::Mesh(m) = &self.project.solids[i].shape else { return };
        let edit = self.modeler.edit.as_mut().unwrap();
        match edit.sub {
            Sub::Vert => edit.verts = (0..m.verts.len() as u32).collect(),
            Sub::Edge => edit.edges = m.edges().into_iter().collect(),
            Sub::Face => edit.faces = (0..m.faces.len()).collect(),
        }
    }

    pub fn edit_invert(&mut self) {
        let Some(i) = self.edit_index() else { return };
        let Shape::Mesh(m) = &self.project.solids[i].shape else { return };
        let edit = self.modeler.edit.as_mut().unwrap();
        match edit.sub {
            Sub::Vert => edit.verts = (0..m.verts.len() as u32).filter(|v| !edit.verts.contains(v)).collect(),
            Sub::Edge => edit.edges = m.edges().into_iter().filter(|e| !edit.edges.contains(e)).collect(),
            Sub::Face => edit.faces = (0..m.faces.len()).filter(|f| !edit.faces.contains(f)).collect(),
        }
    }

    /// Alt türü değiştirir; seçimi yeni türe taşır.
    pub fn edit_set_sub(&mut self, sub: Sub) {
        self.modeler.cut_mode = false;
        self.modeler.cut_first = None;
        let Some(i) = self.edit_index() else { return };
        let Shape::Mesh(m) = &self.project.solids[i].shape else { return };
        let edit = self.modeler.edit.as_mut().unwrap();
        if edit.sub == sub {
            return;
        }
        let verts = edit.affected(m);
        let vset: HashSet<u32> = verts.iter().copied().collect();
        edit.clear();
        match sub {
            Sub::Vert => edit.verts = verts.into_iter().collect(),
            Sub::Edge => edit.edges = m.edges().into_iter().filter(|e| vset.contains(&e.0) && vset.contains(&e.1) && vset.len() > 1).collect(),
            Sub::Face => edit.faces = (0..m.faces.len()).filter(|f| m.faces[*f].iter().all(|v| vset.contains(v)) && !vset.is_empty()).collect(),
        }
        edit.sub = sub;
    }

    pub fn edit_delete(&mut self) {
        let Some(edit) = self.modeler.edit.as_ref() else { return };
        if edit.count() == 0 {
            return;
        }
        self.edit_apply(|m, e| {
            match e.sub {
                Sub::Vert => m.delete_vertices(&e.verts.iter().copied().collect::<Vec<_>>()),
                Sub::Edge => m.delete_edges(&e.edges.iter().copied().collect::<Vec<_>>()),
                Sub::Face => m.delete_faces(&e.faces.iter().copied().collect::<Vec<_>>()),
            }
            e.clear();
            Some("Seçim silindi.".into())
        });
    }

    pub fn edit_extrude(&mut self, dist: f64) {
        self.edit_apply(|m, e| {
            let sel: Vec<usize> = e.faces.iter().copied().collect();
            e.faces = m.extrude_faces(&sel, dist).into_iter().collect();
            Some(format!("{} yüz çıkarıldı.", e.faces.len()))
        });
    }

    pub fn edit_extrude_edges(&mut self, dist: f64) {
        self.edit_apply(|m, e| {
            let sel: Vec<Edge> = e.edges.iter().copied().collect();
            let made = m.extrude_edges(&sel, dist);
            if made.is_empty() {
                return Some("Kenar çıkarılamadı (kenar seçin ve mesafe girin).".into());
            }
            e.edges = made.iter().copied().collect();
            Some(format!("{} kenar çıkarıldı.", made.len()))
        });
    }

    pub fn edit_extrude_verts(&mut self, dist: f64) {
        self.edit_apply(|m, e| {
            let sel: Vec<u32> = e.verts.iter().copied().collect();
            let tips = m.extrude_verts(&sel, dist);
            if tips.is_empty() {
                return Some("Köşe çıkarılamadı (her yönden yüzle çevrili köşe seçin).".into());
            }
            e.verts = tips.iter().copied().collect();
            Some(format!("{} köşe çıkarıldı.", tips.len()))
        });
    }

    /// Seçili yüzlere malzeme/doku atar (`None`: cismin malzemesine döner).
    pub fn edit_set_finish(&mut self, finish: Option<crate::finish::Finish>) {
        self.edit_apply(|m, e| {
            let sel: Vec<usize> = e.faces.iter().copied().collect();
            m.set_finish(&sel, finish);
            Some(if finish.is_some() { format!("{} yüze malzeme verildi.", sel.len()) } else { "Yüz malzemesi kaldırıldı.".into() })
        });
    }

    pub fn edit_inset(&mut self, amount: f64) {
        self.edit_apply(|m, e| {
            let sel: Vec<usize> = e.faces.iter().copied().collect();
            e.faces = m.inset_faces(&sel, amount).into_iter().collect();
            Some("Yüzler içeri eklendi; şimdi Çıkar ile derinlik verebilirsiniz.".into())
        });
    }

    pub fn edit_subdivide(&mut self) {
        self.edit_apply(|m, e| {
            let sel: Vec<usize> = e.faces.iter().copied().collect();
            e.faces = m.subdivide_faces(&sel).into_iter().collect();
            Some("Yüzler bölündü.".into())
        });
    }

    pub fn edit_subdivide_all(&mut self) {
        self.edit_apply(|m, e| {
            m.subdivide_all();
            e.clear();
            Some("Tüm yüzler bölündü.".into())
        });
    }

    pub fn edit_merge_faces(&mut self) {
        self.edit_apply(|m, e| {
            let sel: Vec<usize> = e.faces.iter().copied().collect();
            Some(match m.merge_faces(&sel) {
                Ok(idx) => {
                    e.clear();
                    e.faces.insert(idx);
                    "Yüzler tek yüzde birleştirildi.".to_string()
                }
                Err(msg) => msg,
            })
        });
    }

    /// Yüzü fareyle çizgiyle bölme kipini açar/kapatır (tek yüz seçili olmalı).
    pub fn edit_toggle_cut(&mut self) {
        if self.modeler.cut_mode {
            self.modeler.cut_mode = false;
            self.modeler.cut_first = None;
            return;
        }
        let ok = self.modeler.edit.as_ref().is_some_and(|e| e.sub == Sub::Face && e.faces.len() == 1);
        if !ok {
            return self.model_fail("Önce Yüz kipinde bölünecek tek bir yüz seçin.".into());
        }
        self.modeler.cut_mode = true;
        self.modeler.cut_first = None;
        self.model_done("Yüzün üzerinde çizginin ilk noktasını tıklayın (köşe ve kenar ortalarına yapışır). Esc: iptal.".into());
    }

    /// Fare konumunun seçili yüzün düzlemindeki karşılığı: (dünya, yerel). Köşe/kenar ortasına yapışır.
    fn cut_point(&self, view: &View, p: Pos2) -> Option<(P3, P3)> {
        let edit = self.modeler.edit.as_ref()?;
        let f = *edit.faces.iter().next()?;
        let solid = self.edit_solid()?;
        let Shape::Mesh(m) = &solid.shape else { return None };
        let face = m.faces.get(f)?;
        let world: Vec<P3> = face.iter().map(|v| solid.apply(m.verts[*v as usize])).collect();
        let mut n = [0.0; 3];
        for i in 0..world.len() {
            let (a, b) = (world[i], world[(i + 1) % world.len()]);
            n[0] += (a[1] - b[1]) * (a[2] + b[2]);
            n[1] += (a[2] - b[2]) * (a[0] + b[0]);
            n[2] += (a[0] - b[0]) * (a[1] + b[1]);
        }
        let n = super::view::norm(n);
        // Yapışma adayları: köşeler ve kenar ortaları.
        let mut best: Option<(f64, P3)> = None;
        for i in 0..world.len() {
            for c in [world[i], csg::mul(csg::add(world[i], world[(i + 1) % world.len()]), 0.5)] {
                if let Some((s, _)) = view.project(c) {
                    let d = (s - p).length() as f64;
                    if d < 12.0 && best.is_none_or(|b| d < b.0) {
                        best = Some((d, c));
                    }
                }
            }
        }
        let w = if let Some((_, c)) = best {
            c
        } else {
            let (o, d) = view.ray(p);
            let den = csg::dot(d, n);
            if den.abs() < 1e-9 {
                return None;
            }
            let t = csg::dot(csg::sub(world[0], o), n) / den;
            csg::add(o, csg::mul(d, t))
        };
        Some((w, solid.unapply(w)))
    }

    pub(super) fn edit_cut_click(&mut self, view: &View, p: Pos2) {
        let Some((_, local)) = self.cut_point(view, p) else { return };
        let Some(first) = self.modeler.cut_first else {
            self.modeler.cut_first = Some(local);
            self.model_done("İkinci noktayı tıklayın; yüz bu iki noktadan geçen çizgi boyunca bölünür.".into());
            return;
        };
        let Some(f) = self.modeler.edit.as_ref().and_then(|e| e.faces.iter().next().copied()) else { return };
        let mut ok = false;
        self.edit_apply(|m, e| {
            Some(match m.split_face_by_line(f, first, local) {
                Ok((a, b)) => {
                    ok = true;
                    e.clear();
                    e.faces.insert(a);
                    e.faces.insert(b);
                    "Yüz bölündü.".to_string()
                }
                Err(msg) => msg,
            })
        });
        self.modeler.cut_first = None;
        if ok {
            self.modeler.cut_mode = false;
        }
    }

    /// Aynı düzlemdeki bitişik yüzleri (üçgenlenmiş kapaklar, bölünmüş duvarlar) tek yüzde toplar.
    pub fn edit_simplify(&mut self) {
        self.edit_apply(|m, e| {
            let before = m.faces.len();
            m.merge_coplanar();
            e.clear();
            Some(format!("Sadeleştirildi: {before} → {} yüz.", m.faces.len()))
        });
    }

    pub fn edit_flip(&mut self) {
        self.edit_apply(|m, e| {
            let sel: Vec<usize> = e.faces.iter().copied().collect();
            m.flip_faces(&sel);
            Some("Yüz yönleri ters çevrildi.".into())
        });
    }

    pub fn edit_split_edges(&mut self) {
        self.edit_apply(|m, e| {
            let sel: Vec<Edge> = e.edges.iter().copied().collect();
            let new = m.split_edges(&sel);
            e.clear();
            e.sub = Sub::Vert;
            e.verts = new.into_iter().collect();
            Some("Kenarlar ortadan bölündü; yeni köşeler seçili.".into())
        });
    }

    pub fn edit_collapse_edges(&mut self) {
        self.edit_apply(|m, e| {
            let mut list: Vec<Edge> = e.edges.iter().copied().collect();
            let mut merged = 0;
            while let Some(ed) = list.pop() {
                if ed.0 as usize >= m.verts.len() || ed.1 as usize >= m.verts.len() || ed.0 == ed.1 {
                    continue;
                }
                let (_, map) = m.merge_vertices_map(&[ed.0, ed.1]);
                merged += 1;
                // Köşe numaraları değişti: kalan kenarları yeni numaralara çevir.
                list = list.into_iter().filter_map(|(a, b)| Some(edge(map.get(a as usize).copied().flatten()?, map.get(b as usize).copied().flatten()?))).collect();
            }
            e.clear();
            Some(format!("{merged} kenar büzüldü."))
        });
    }

    pub fn edit_merge_vertices(&mut self) {
        self.edit_apply(|m, e| {
            let sel: Vec<u32> = e.verts.iter().copied().collect();
            let v = m.merge_vertices(&sel);
            e.clear();
            e.verts = v.into_iter().collect();
            Some("Köşeler birleştirildi.".into())
        });
    }

    pub fn edit_select_loop(&mut self, ring: bool) {
        let Some(s) = self.edit_solid() else { return };
        let Shape::Mesh(m) = &s.shape else { return };
        let Some(ed) = self.modeler.edit.as_ref() else { return };
        let mut extra = Vec::new();
        for e in &ed.edges {
            extra.extend(if ring { m.edge_ring(*e) } else { m.edge_loop(*e) });
        }
        let ed = self.modeler.edit.as_mut().unwrap();
        ed.edges.extend(extra);
        let n = ed.edges.len();
        self.modeler.message = format!("{n} kenar seçili.");
    }

    pub fn edit_bridge(&mut self) {
        self.edit_apply(|m, e| {
            let res = match e.sub {
                Sub::Face => m.bridge_faces(&e.faces.iter().copied().collect::<Vec<_>>()),
                Sub::Edge => m.bridge_edges(&e.edges.iter().copied().collect::<Vec<_>>()),
                Sub::Vert => Err("Köprü için yüz veya kenar kipine geçin.".to_string()),
            };
            Some(match res {
                Ok(made) => {
                    e.clear();
                    e.sub = Sub::Face;
                    e.faces = made.into_iter().collect();
                    "Köprü kuruldu.".to_string()
                }
                Err(msg) => msg,
            })
        });
    }

    pub fn edit_spin(&mut self) {
        let (axis, angle, steps) = (self.modeler.spin_axis, self.modeler.spin_angle, self.modeler.spin_steps);
        self.edit_apply(move |m, e| {
            let sel: Vec<usize> = e.faces.iter().copied().collect();
            let pts = e.affected(m);
            let pivot = if pts.is_empty() { [0.0; 3] } else { crate::solid::edit::centroid(&pts.iter().map(|v| m.verts[*v as usize]).collect::<Vec<_>>()) };
            Some(match m.spin_faces(&sel, axis, pivot, angle, steps) {
                Ok(made) => {
                    e.clear();
                    e.sub = Sub::Face;
                    e.faces = made.into_iter().collect();
                    "Yüzeyler döndürülerek oluşturuldu.".to_string()
                }
                Err(msg) => msg,
            })
        });
    }

    pub fn edit_bevel(&mut self, w: f64) {
        self.edit_apply(|m, e| {
            let sel: Vec<(u32, u32)> = e.edges.iter().copied().collect();
            let (done, skipped, made) = m.bevel_edges(&sel, w);
            e.clear();
            e.faces = made.into_iter().collect();
            e.sub = Sub::Face;
            Some(if done == 0 {
                "Pah kırılamadı: kenarın iki ucu da tam 3 yüze bağlı olmalı ve kenarlar köşe paylaşmamalı.".to_string()
            } else if skipped > 0 {
                format!("{done} kenar pahlandı, {skipped} kenar atlandı.")
            } else {
                format!("{done} kenar pahlandı.")
            })
        });
    }

    pub fn edit_loop_cut(&mut self, cuts: usize) {
        self.edit_apply(|m, e| {
            let Some(first) = e.edges.iter().next().copied() else { return Some("Döngü kesmek için bir kenar seçin.".into()) };
            Some(match m.loop_cut(first, cuts) {
                Ok(new_edges) => {
                    e.clear();
                    e.sub = Sub::Edge;
                    e.edges = new_edges.into_iter().collect();
                    format!("Döngü kesildi ({cuts} kesit); yeni kenarlar seçili.")
                }
                Err(msg) => msg,
            })
        });
    }

    pub fn edit_smooth(&mut self) {
        self.edit_apply(|m, e| {
            m.smooth_subdivide();
            e.clear();
            Some(format!("Yumuşatıldı: {} yüz.", m.faces.len()))
        });
    }

    pub fn edit_solidify(&mut self, t: f64) {
        self.edit_apply(|m, e| {
            m.solidify(t);
            e.clear();
            Some("Kalınlık verildi.".into())
        });
    }

    pub fn edit_mirror(&mut self, axis: usize, positive: bool) {
        self.edit_apply(|m, e| {
            m.mirror(axis, positive);
            e.clear();
            Some("Ayna kopyası eklendi.".into())
        });
    }

    pub fn edit_chamfer(&mut self, d: f64) {
        self.edit_apply(|m, e| {
            let sel: Vec<u32> = e.verts.iter().copied().collect();
            let n = m.chamfer_vertices(&sel, d);
            e.clear();
            Some(if n == 0 { "Köşe kesilemedi (en az 3 yüze bağlı olmalı).".to_string() } else { format!("{n} köşe kesildi.") })
        });
    }

    /// Seçilen öğelerin dünya konumundaki sınır kutusu merkezi.
    pub fn edit_pivot(&self) -> Option<P3> {
        let solid = self.edit_solid()?;
        let Shape::Mesh(m) = &solid.shape else { return None };
        let edit = self.modeler.edit.as_ref()?;
        let verts = edit.affected(m);
        if verts.is_empty() {
            return None;
        }
        let pts: Vec<P3> = verts.iter().map(|v| solid.apply(m.verts[*v as usize])).collect();
        Some(crate::solid::edit::centroid(&pts))
    }

    /// Dönüşüm başlangıcı: etkilenen köşeler ve özgün konumları. Orantılı düzenleme açıksa
    /// yarıçap içindeki komşu köşeler de ağırlıkla eklenir (`prop_w`).
    pub(super) fn edit_snapshot(&mut self) -> Option<(Vec<P3>, Vec<u32>)> {
        let solid = self.edit_solid()?.clone();
        let Shape::Mesh(m) = &solid.shape else { return None };
        let mut affected = self.modeler.edit.as_ref()?.affected(m);
        let mut weights = vec![1.0; affected.len()];
        if self.modeler.prop_on && !affected.is_empty() {
            let r = self.modeler.prop_radius.max(1.0);
            let sel: Vec<P3> = affected.iter().map(|v| solid.apply(m.verts[*v as usize])).collect();
            let chosen: BTreeSet<u32> = affected.iter().copied().collect();
            for (i, v) in m.verts.iter().enumerate() {
                if chosen.contains(&(i as u32)) {
                    continue;
                }
                let w = solid.apply(*v);
                let d = sel.iter().map(|s| csg::len(csg::sub(w, *s))).fold(f64::MAX, f64::min);
                if d < r {
                    let t = 1.0 - d / r;
                    affected.push(i as u32);
                    weights.push(t * t * (3.0 - 2.0 * t));
                }
            }
        }
        let original = affected.iter().map(|v| m.verts[*v as usize]).collect();
        self.modeler.prop_w = weights;
        Some((original, affected))
    }

    /// Seçimi dünya koordinatında dönüştürür (özgün konumlardan başlayarak).
    pub fn edit_transform(&mut self, original: &[P3], affected: &[u32], pivot: P3, x: &Xform) {
        let Some(i) = self.edit_index() else { return };
        let solid = self.project.solids[i].clone();
        let Shape::Mesh(m) = &mut self.project.solids[i].shape else { return };
        let weights = self.modeler.prop_w.clone();
        for (idx, (v, orig)) in affected.iter().zip(original).enumerate() {
            let w0 = solid.apply(*orig);
            let w = match x {
                Xform::Move(d) => csg::add(w0, *d),
                Xform::Rotate(_, axis, a) => csg::add(pivot, rodrigues(csg::sub(w0, pivot), *axis, *a)),
                Xform::Scale(None, _, f) => csg::add(pivot, csg::mul(csg::sub(w0, pivot), *f)),
                Xform::Scale(Some(_), dir, f) => {
                    let along = csg::dot(csg::sub(w0, pivot), *dir);
                    csg::add(w0, csg::mul(*dir, (f - 1.0) * along))
                }
            };
            let k = weights.get(idx).copied().unwrap_or(1.0);
            let w = if k < 1.0 { csg::add(w0, csg::mul(csg::sub(w, w0), k)) } else { w };
            m.verts[*v as usize] = solid.unapply(w);
        }
    }

    /// Sayısal dönüşüm (kullanıcı eksenlerinde).
    pub fn edit_numeric(&mut self, x: Xform) {
        let Some(pivot) = self.edit_pivot() else { return };
        let Some((original, affected)) = self.edit_snapshot() else { return };
        self.commit();
        self.edit_transform(&original, &affected, pivot, &x);
        self.model_done("Seçim dönüştürüldü.".into());
    }

    pub(super) fn edit_gizmo(&self, tool: super::view::Tool3) -> Option<Gizmo> {
        let pivot = self.edit_pivot()?;
        Some(Gizmo { tool, pivot, dirs: USER_AXES, rings: [true; 3], scale_axes: true })
    }

    // ------------------------------------------------------------ Seçim

    pub(super) fn edit_view(&self, view: &View) -> Option<(EditView, Solid)> {
        let solid = self.edit_solid()?.clone();
        let Shape::Mesh(m) = &solid.shape else { return None };
        Some((EditView::build(view, &solid, m, self.modeler.edit.as_ref()?.xray), solid))
    }

    fn pick_element(&self, view: &View, ev: &EditView, m: &MeshData, sub: Sub, p: Pos2) -> Option<Picked> {
        match sub {
            Sub::Vert => ev
                .world
                .iter()
                .enumerate()
                .filter(|(i, _)| ev.vis_v[*i])
                .filter_map(|(i, w)| view.project(*w).map(|(s, _)| (i as u32, (s - p).length())))
                .filter(|(_, d)| *d < 12.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| Picked::Vert(i)),
            Sub::Edge => ev
                .edges
                .iter()
                .filter(|(_, vis)| *vis)
                .filter_map(|(e, _)| {
                    let (a, b) = (view.project(ev.world[e.0 as usize])?.0, view.project(ev.world[e.1 as usize])?.0);
                    Some((*e, super::view::seg_dist(p, a, b)))
                })
                .filter(|(_, d)| *d < 8.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(e, _)| Picked::Edge(e)),
            Sub::Face => {
                let (o, d) = view.ray(p);
                let mut best: Option<(usize, f64)> = None;
                for (fi, _face) in m.faces.iter().enumerate() {
                    if !ev.front[fi] && !self.modeler.edit.as_ref().is_some_and(|e| e.xray) {
                        continue;
                    }
                    for tri in m.face_triangles(fi) {
                        let t = tri.map(|v| ev.world[v as usize]);
                        if let Some(dist) = super::ray_triangle(o, d, &t) {
                            if best.is_none_or(|b| dist < b.1) {
                                best = Some((fi, dist));
                            }
                        }
                    }
                }
                best.map(|b| Picked::Face(b.0))
            }
        }
    }

    pub(super) fn edit_click(&mut self, view: &View, p: Pos2, multi: bool, alt: bool, ctrl: bool) {
        let Some((ev, solid)) = self.edit_view(view) else { return };
        let Shape::Mesh(m) = &solid.shape else { return };
        let sub = self.modeler.edit.as_ref().unwrap().sub;
        let hit = self.pick_element(view, &ev, m, sub, p);
        let edit = self.modeler.edit.as_mut().unwrap();
        if !multi {
            edit.clear();
        }
        // Alt+tık: kenar halkası; Ctrl+Alt+tık: kenar kesiti (ring).
        if let (true, Some(Picked::Edge(e))) = (alt, &hit) {
            let list = if ctrl { m.edge_ring(*e) } else { m.edge_loop(*e) };
            edit.edges.extend(list);
            return;
        }
        let toggle = |set_has: bool| !(multi && set_has);
        match hit {
            Some(Picked::Vert(v)) => {
                if toggle(edit.verts.contains(&v)) {
                    edit.verts.insert(v);
                } else {
                    edit.verts.remove(&v);
                }
            }
            Some(Picked::Edge(e)) => {
                if toggle(edit.edges.contains(&e)) {
                    edit.edges.insert(e);
                } else {
                    edit.edges.remove(&e);
                }
            }
            Some(Picked::Face(f)) => {
                if toggle(edit.faces.contains(&f)) {
                    edit.faces.insert(f);
                } else {
                    edit.faces.remove(&f);
                }
            }
            None => {}
        }
    }

    pub(super) fn edit_marquee(&mut self, view: &View, r: Rect, add: bool) {
        let Some((ev, solid)) = self.edit_view(view) else { return };
        let Shape::Mesh(m) = &solid.shape else { return };
        let edit = self.modeler.edit.as_mut().unwrap();
        if !add {
            edit.clear();
        }
        let inside = |w: P3| view.project(w).is_some_and(|(s, _)| r.contains(s));
        match edit.sub {
            Sub::Vert => {
                for (i, w) in ev.world.iter().enumerate() {
                    if ev.vis_v[i] && inside(*w) {
                        edit.verts.insert(i as u32);
                    }
                }
            }
            Sub::Edge => {
                for (e, vis) in &ev.edges {
                    if *vis && inside(ev.world[e.0 as usize]) && inside(ev.world[e.1 as usize]) {
                        edit.edges.insert(*e);
                    }
                }
            }
            Sub::Face => {
                for (fi, f) in m.faces.iter().enumerate() {
                    let pts: Vec<P3> = f.iter().map(|v| ev.world[*v as usize]).collect();
                    if (ev.front[fi] || edit.xray) && inside(super::edit_centroid(&pts)) {
                        edit.faces.insert(fi);
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------ Çizim

    pub(super) fn edit_draw(&self, painter: &egui::Painter, view: &View, hover: Option<Pos2>) {
        let Some((ev, solid)) = self.edit_view(view) else { return };
        let Shape::Mesh(m) = &solid.shape else { return };
        let edit = self.modeler.edit.as_ref().unwrap();
        let dark = self.dark;
        let base = if dark { Color32::from_rgb(190, 198, 214) } else { Color32::from_rgb(30, 34, 44) };
        let orange = Color32::from_rgb(255, 140, 20);
        let proj: Vec<Option<Pos2>> = ev.world.iter().map(|w| view.project(*w).map(|x| x.0)).collect();
        // Seçili yüzler.
        let mut mesh = egui::Mesh::default();
        for f in &edit.faces {
            let Some(face) = m.faces.get(*f) else { continue };
            let pts: Vec<Option<Pos2>> = face.iter().map(|v| proj[*v as usize]).collect();
            if pts.iter().any(|p| p.is_none()) {
                continue;
            }
            let base_i = mesh.vertices.len() as u32;
            for p in &pts {
                mesh.colored_vertex(p.unwrap(), Color32::from_rgba_unmultiplied(255, 140, 20, 120));
            }
            for tri in m.face_triangles(*f) {
                let at = |v: u32| face.iter().position(|x| *x == v).unwrap_or(0) as u32;
                mesh.add_triangle(base_i + at(tri[0]), base_i + at(tri[1]), base_i + at(tri[2]));
            }
        }
        painter.add(egui::Shape::mesh(mesh));
        // Kenarlar.
        let selected_face_edge: HashSet<Edge> = edit
            .faces
            .iter()
            .filter_map(|f| m.faces.get(*f))
            .flat_map(|face| (0..face.len()).map(move |i| edge(face[i], face[(i + 1) % face.len()])))
            .collect();
        for (e, vis) in &ev.edges {
            let (Some(a), Some(b)) = (proj[e.0 as usize], proj[e.1 as usize]) else { continue };
            let sel = edit.edges.contains(e) || selected_face_edge.contains(e);
            if !*vis {
                continue;
            }
            let stroke = if edit.edges.contains(e) {
                Stroke::new(3.0_f32, orange)
            } else if sel {
                Stroke::new(1.8_f32, orange)
            } else {
                Stroke::new(1.0_f32, base)
            };
            painter.line_segment([a, b], stroke);
        }
        // Çizgiyle bölme önizlemesi.
        if self.modeler.cut_mode {
            let cut = Color32::from_rgb(255, 214, 64);
            let first = self.modeler.cut_first.map(|l| solid.apply(l));
            let cur = hover.and_then(|h| self.cut_point(view, h)).map(|c| c.0);
            if let Some(a) = first.and_then(|w| view.project(w)) {
                painter.circle_filled(a.0, 5.0, cut);
                if let Some(b) = cur.and_then(|w| view.project(w)) {
                    painter.line_segment([a.0, b.0], Stroke::new(2.0_f32, cut));
                }
            }
            if let Some(b) = cur.and_then(|w| view.project(w)) {
                painter.circle_stroke(b.0, 6.0, Stroke::new(2.0_f32, cut));
            }
        }
        // Köşeler.
        let near = hover;
        for (i, p) in proj.iter().enumerate() {
            let Some(p) = p else { continue };
            let selected = edit.verts.contains(&(i as u32));
            if edit.sub != Sub::Vert && !selected {
                continue;
            }
            if !ev.vis_v[i] {
                continue;
            }
            let hot = near.is_some_and(|h| (h - *p).length() < 12.0);
            let (r, c) = if selected { (4.5, orange) } else if hot { (4.5, Color32::from_rgb(255, 214, 64)) } else { (3.0, base) };
            painter.circle_filled(*p, r, c);
        }
    }

    // ------------------------------------------------------------ Panel

    pub(super) fn edit_panel(&mut self, ui: &mut egui::Ui) {
        let unit = self.unit();
        let Some(i) = self.edit_index() else { return };
        let Shape::Mesh(m) = &self.project.solids[i].shape else { return };
        let (nv, ne, nf) = (m.verts.len(), m.edges().len(), m.faces.len());
        let name = self.project.solids[i].name.clone();
        ui.heading("Ağ düzenleme");
        ui.label(format!("{name}: {nv} köşe · {ne} kenar · {nf} yüz"));
        let edit = self.modeler.edit.clone().unwrap();
        ui.horizontal(|ui| {
            for s in Sub::ALL {
                if self.tip(icons::button(ui, super::sub_icon(s), s.label(), "", edit.sub == s), match s { Sub::Vert => keys::Cmd::SubVert, Sub::Edge => keys::Cmd::SubEdge, Sub::Face => keys::Cmd::SubFace }).clicked() {
                    self.edit_set_sub(s);
                }
            }
        });
        ui.label(RichText::new(format!("Seçili: {} · Shift/Ctrl ile ekle · Q aracıyla kutu seçimi", edit.count())).small());
        ui.horizontal_wrapped(|ui| {
            if self.tip(icons::button(ui, Icon::SelectAll, "Tümünü seç", "", false), keys::Cmd::SelectAll).clicked() {
                self.edit_select_all();
            }
            if self.tip(icons::button(ui, Icon::MFlip, "Ters çevir", "", false), keys::Cmd::EditInvert).clicked() {
                self.edit_invert();
            }
            if self.tip(icons::button(ui, Icon::MClear, "Seçimi kaldır", "", false), keys::Cmd::EditClear).clicked() {
                self.modeler.edit.as_mut().unwrap().clear();
            }
        });
        let mut xray = edit.xray;
        if ui.checkbox(&mut xray, "Arka öğeleri de seç/göster (X-ray)").changed() {
            self.modeler.edit.as_mut().unwrap().xray = xray;
        }
        ui.separator();
        let n = edit.count();
        super::group(ui, "Seçilen öğe işlemleri", true, |ui| {
        match edit.sub {
            Sub::Face => {
                ui.strong("Yüz işlemleri");
                let (mut dist, mut inset) = (self.modeler.extrude_dist, self.modeler.inset_amount);
                super::unit_field(ui, unit, "Çıkarma mesafesi", &mut dist, -1e6);
                self.modeler.extrude_dist = dist;
                ui.horizontal_wrapped(|ui| {
                    if self.tip(icons::button_en(ui, Icon::MExtrude, "Çıkar (Extrude)", "", false, n > 0), keys::Cmd::EditExtrude).clicked() {
                        self.edit_extrude(dist);
                    }
                });
                super::unit_field(ui, unit, "İçeri ekleme miktarı", &mut inset, 1.0);
                self.modeler.inset_amount = inset;
                ui.horizontal_wrapped(|ui| {
                    if self.tip(icons::button_en(ui, Icon::MInset, "İçeri ekle (Inset)", "", false, n > 0), keys::Cmd::EditInset).clicked() {
                        self.edit_inset(inset);
                    }
                    if self.tip(icons::button_en(ui, Icon::MSubdivide, "Böl", "", false, n > 0), keys::Cmd::EditSubdivide).clicked() {
                        self.edit_subdivide();
                    }
                    if self.tip(icons::button_en(ui, Icon::MFlip, "Yönü ters çevir", "", false, n > 0), keys::Cmd::EditFlip).clicked() {
                        self.edit_flip();
                    }
                });
                self.face_material_panel(ui, n);
                ui.horizontal_wrapped(|ui| {
                    if self.tip(icons::button_en(ui, Icon::MMerge, "Yüzleri birleştir", "", false, n > 1), keys::Cmd::EditMergeFaces).clicked() {
                        self.edit_merge_faces();
                    }
                    if self.tip(icons::button_en(ui, Icon::MSplit, "Çizgiyle böl", "", self.modeler.cut_mode, n == 1 || self.modeler.cut_mode), keys::Cmd::EditCutFace).clicked() {
                        self.edit_toggle_cut();
                    }
                });
            }
            Sub::Edge => {
                ui.strong("Kenar işlemleri");
                let mut dist = self.modeler.extrude_dist;
                super::unit_field(ui, unit, "Çıkarma mesafesi", &mut dist, -1e6);
                self.modeler.extrude_dist = dist;
                ui.horizontal_wrapped(|ui| {
                    if self.tip(icons::button_en(ui, Icon::MExtrude, "Kenar çıkar (Extrude)", "", false, n > 0), keys::Cmd::EditExtrudeEdge).clicked() {
                        self.edit_extrude_edges(dist);
                    }
                });
                let (mut bw, mut cc) = (self.modeler.bevel_width, self.modeler.cut_count as i32);
                super::unit_field(ui, unit, "Pah genişliği", &mut bw, 1.0);
                self.modeler.bevel_width = bw;
                ui.horizontal(|ui| {
                    ui.label("Kesit sayısı");
                    ui.add(egui::DragValue::new(&mut cc).range(1..=32));
                });
                self.modeler.cut_count = cc as usize;
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Kenar halkası seç").on_hover_text("Alt+tık ile de seçilir.").clicked() {
                        self.edit_select_loop(false);
                    }
                    if ui.button("Kenar kesiti seç").on_hover_text("Ctrl+Alt+tık ile de seçilir.").clicked() {
                        self.edit_select_loop(true);
                    }
                    if self.tip(icons::button_en(ui, Icon::MMerge, "Köprü kur (Bridge)", "", false, n > 0), keys::Cmd::EditBridge).clicked() {
                        self.edit_bridge();
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if self.tip(icons::button_en(ui, Icon::MChamfer, "Kenar pahı (Bevel)", "", false, n > 0), keys::Cmd::EditBevel).clicked() {
                        self.edit_bevel(bw);
                    }
                    if self.tip(icons::button_en(ui, Icon::MSplit, "Döngü kes (Loop Cut)", "", false, n > 0), keys::Cmd::EditLoopCut).clicked() {
                        self.edit_loop_cut(cc as usize);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if self.tip(icons::button_en(ui, Icon::MSubdivide, "Ortadan böl", "", false, n > 0), keys::Cmd::EditSplitEdges).clicked() {
                        self.edit_split_edges();
                    }
                    if self.tip(icons::button_en(ui, Icon::MCollapse, "Kenarı büz", "", false, n > 0), keys::Cmd::EditCollapse).clicked() {
                        self.edit_collapse_edges();
                    }
                });
            }
            Sub::Vert => {
                ui.strong("Köşe işlemleri");
                let mut d = self.modeler.chamfer_dist;
                super::unit_field(ui, unit, "Pah mesafesi", &mut d, 1.0);
                self.modeler.chamfer_dist = d;
                let mut dist = self.modeler.extrude_dist;
                super::unit_field(ui, unit, "Çıkarma mesafesi", &mut dist, -1e6);
                self.modeler.extrude_dist = dist;
                ui.horizontal_wrapped(|ui| {
                    if self.tip(icons::button_en(ui, Icon::MExtrude, "Köşe çıkar (Extrude)", "", false, n > 0), keys::Cmd::EditExtrudeVert).clicked() {
                        self.edit_extrude_verts(dist);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if self.tip(icons::button_en(ui, Icon::MChamfer, "Köşe pahı", "", false, n > 0), keys::Cmd::EditChamfer).clicked() {
                        self.edit_chamfer(d);
                    }
                    if self.tip(icons::button_en(ui, Icon::MMerge, "Birleştir", "", false, n > 1), keys::Cmd::EditMerge).clicked() {
                        self.edit_merge_vertices();
                    }
                });
            }
        }
        if self.tip(icons::button_en(ui, Icon::Delete, "Seçimi sil (Del)", "", false, n > 0), keys::Cmd::Delete).clicked() {
            self.edit_delete();
        }
        if self.tip(icons::button(ui, Icon::MSubdivide, "Tüm yüzleri böl", "", false), keys::Cmd::EditSubdivideAll).clicked() {
            self.edit_subdivide_all();
        }
        if self.tip(icons::button(ui, Icon::MMerge, "Düz yüzleri sadeleştir", "", false), keys::Cmd::EditSimplify).clicked() {
            self.edit_simplify();
        }
        });
        super::group(ui, "Orantılı düzenleme", true, |ui| {
        ui.checkbox(&mut self.modeler.prop_on, "Orantılı düzenleme (O)").on_hover_text("Taşı/döndür/ölçekle yakındaki köşeleri de yumuşak düşüşle etkiler.");
        if self.modeler.prop_on {
            let mut r = self.modeler.prop_radius;
            super::unit_field(ui, unit, "Etki yarıçapı", &mut r, 1.0);
            self.modeler.prop_radius = r.max(1.0);
        }
        });
        super::group(ui, "Spin (döndürerek yüzey)", false, |ui| {
        ui.horizontal(|ui| {
            for (i, n) in ["X", "Y", "Z"].iter().enumerate() {
                ui.selectable_value(&mut self.modeler.spin_axis, i, *n);
            }
            ui.add(egui::DragValue::new(&mut self.modeler.spin_angle).range(-360.0..=360.0).suffix("°"));
            ui.add(egui::DragValue::new(&mut self.modeler.spin_steps).range(2..=128).suffix(" adım"));
        });
        if self.tip(icons::button(ui, Icon::MExtrude, "Döndürerek yüzey (Spin)", "", false), keys::Cmd::EditSpin).clicked() {
            self.edit_spin();
        }
        });
        super::group(ui, "Cisim değiştiricileri", false, |ui| {
        if self.tip(icons::button(ui, Icon::MSubdivide, "Yumuşat (Subdivision Surface)", "", false), keys::Cmd::EditSmooth).clicked() {
            self.edit_smooth();
        }
        let mut th = self.modeler.solid_thick;
        super::unit_field(ui, unit, "Kalınlık", &mut th, -1e6);
        self.modeler.solid_thick = th;
        if self.tip(icons::button(ui, Icon::MExtrude, "Kalınlaştır (Solidify)", "", false), keys::Cmd::EditSolidify).clicked() {
            self.edit_solidify(th);
        }
        ui.label("Aynala (sınır kutusu yüzüne göre):");
        ui.horizontal_wrapped(|ui| {
            for (axis, name) in ["X", "Y", "Z"].iter().enumerate() {
                if ui.button(format!("+{name}")).on_hover_text("Cismin bu eksendeki üst yüzüne göre aynalar ve kaynaştırır.").clicked() {
                    self.edit_mirror(axis, true);
                }
                if ui.button(format!("−{name}")).on_hover_text("Cismin bu eksendeki alt yüzüne göre aynalar ve kaynaştırır.").clicked() {
                    self.edit_mirror(axis, false);
                }
            }
        });
        });
        super::group(ui, "Seçimi dönüştür (sayısal)", true, |ui| {
        ui.label(RichText::new("Sürükleyerek dönüştürmek için W / E / R tutamaçlarını kullanın.").small());
        let mut delta = self.modeler.edit_delta;
        ui.horizontal(|ui| {
            for (k, a) in ["ΔX", "ΔY", "ΔZ"].iter().enumerate() {
                super::unit_field(ui, unit, a, &mut delta[k], -1e6);
            }
        });
        self.modeler.edit_delta = delta;
        if self.tip(icons::button_en(ui, Icon::MMove, "Taşı", "", false, n > 0), keys::Cmd::EditMove).clicked() {
            let d = [delta[0], -delta[1], delta[2]];
            self.edit_numeric(Xform::Move(d));
        }
        ui.horizontal(|ui| {
            ui.label("Ölçek ×");
            ui.add(egui::DragValue::new(&mut self.modeler.edit_scale).speed(0.01).range(0.05..=20.0));
            if self.tip(icons::button_en(ui, Icon::MScale, "Ölçekle", "", false, n > 0), keys::Cmd::EditScale).clicked() {
                let f = self.modeler.edit_scale;
                self.edit_numeric(Xform::Scale(None, [1.0, 0.0, 0.0], f));
            }
        });
        ui.horizontal(|ui| {
            ui.label("Açı");
            ui.add(egui::DragValue::new(&mut self.modeler.edit_angle).range(-360.0..=360.0).suffix("°"));
            for (k, a) in ["X", "Y", "Z"].iter().enumerate() {
                if self.tip(icons::button_en(ui, Icon::Rotate, &format!("Döndür {a}"), "", false, n > 0), [keys::Cmd::EditRotX, keys::Cmd::EditRotY, keys::Cmd::EditRotZ][k]).clicked() {
                    let ang = self.modeler.edit_angle.to_radians();
                    self.edit_numeric(Xform::Rotate(k, USER_AXES[k], ang));
                }
            }
        });
        });
        ui.separator();
        if self.tip(icons::button(ui, Icon::Exit, "Düzenlemeden çık (Enter)", "", false), keys::Cmd::EditToggle).clicked() {
            self.model_exit_edit();
        }
    }
}

impl EvApp {
    /// Seçili yüzlerin rengi/dokusu.
    fn face_material_panel(&mut self, ui: &mut egui::Ui, n: usize) {
        super::group(ui, "Yüz malzemesi (renk / doku)", false, |ui| {
        let Some(i) = self.edit_index() else { return };
        let solid = &self.project.solids[i];
        let first = self.modeler.edit.as_ref().and_then(|e| e.faces.iter().next().copied());
        let own = match (&solid.shape, first) {
            (Shape::Mesh(m), Some(f)) => m.finish_of(f),
            _ => None,
        };
        let shown = own.or(solid.finish).unwrap_or_else(|| crate::finish::Finish::new(solid.color, crate::finish::Tex::Plain));
        if n == 0 {
            ui.label(RichText::new("Malzeme vermek için yüz seçin.").small());
            return;
        }
        if let Some(change) = self.look_editor(ui, "face_look", shown, own.is_some()) {
            self.edit_set_finish(change);
        }
        });
    }
}

enum Picked {
    Vert(u32),
    Edge(Edge),
    Face(usize),
}
