//! Ağ düzenleme: köşe, kenar ve yüz seçimi ile işlemleri.

use super::view::{rodrigues, Gizmo, View, Xform, USER_AXES};
use super::EvApp;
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
            Sub::Vert => "• Köşe",
            Sub::Edge => "／ Kenar",
            Sub::Face => "▣ Yüz",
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
            message = f(m, &mut edit);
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

    /// Seçimi dünya koordinatında dönüştürür (özgün konumlardan başlayarak).
    pub fn edit_transform(&mut self, original: &[P3], affected: &[u32], pivot: P3, x: &Xform) {
        let Some(i) = self.edit_index() else { return };
        let solid = self.project.solids[i].clone();
        let Shape::Mesh(m) = &mut self.project.solids[i].shape else { return };
        for (v, orig) in affected.iter().zip(original) {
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
            m.verts[*v as usize] = solid.unapply(w);
        }
    }

    /// Sayısal dönüşüm (kullanıcı eksenlerinde).
    pub fn edit_numeric(&mut self, x: Xform) {
        let Some(pivot) = self.edit_pivot() else { return };
        let (original, affected) = {
            let Some(s) = self.edit_solid() else { return };
            let Shape::Mesh(m) = &s.shape else { return };
            let a = self.modeler.edit.as_ref().unwrap().affected(m);
            (a.iter().map(|v| m.verts[*v as usize]).collect::<Vec<_>>(), a)
        };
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
                for (fi, face) in m.faces.iter().enumerate() {
                    if !ev.front[fi] && !self.modeler.edit.as_ref().is_some_and(|e| e.xray) {
                        continue;
                    }
                    for k in 1..face.len() - 1 {
                        let t = [face[0], face[k], face[k + 1]].map(|v| ev.world[v as usize]);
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

    pub(super) fn edit_click(&mut self, view: &View, p: Pos2, multi: bool) {
        let Some((ev, solid)) = self.edit_view(view) else { return };
        let Shape::Mesh(m) = &solid.shape else { return };
        let sub = self.modeler.edit.as_ref().unwrap().sub;
        let hit = self.pick_element(view, &ev, m, sub, p);
        let edit = self.modeler.edit.as_mut().unwrap();
        if !multi {
            edit.clear();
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
            for k in 1..pts.len() - 1 {
                mesh.add_triangle(base_i, base_i + k as u32, base_i + k as u32 + 1);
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
                if ui.selectable_label(edit.sub == s, s.label()).clicked() {
                    self.edit_set_sub(s);
                }
            }
        });
        ui.label(RichText::new(format!("Seçili: {} · Shift/Ctrl ile ekle · Q aracıyla kutu seçimi", edit.count())).small());
        ui.horizontal_wrapped(|ui| {
            if ui.button("Tümünü seç").on_hover_text("Ctrl+A").clicked() {
                self.edit_select_all();
            }
            if ui.button("Ters çevir").clicked() {
                self.edit_invert();
            }
            if ui.button("Seçimi kaldır").on_hover_text("Esc").clicked() {
                self.modeler.edit.as_mut().unwrap().clear();
            }
        });
        let mut xray = edit.xray;
        if ui.checkbox(&mut xray, "Arka öğeleri de seç/göster (X-ray)").changed() {
            self.modeler.edit.as_mut().unwrap().xray = xray;
        }
        ui.separator();
        let n = edit.count();
        match edit.sub {
            Sub::Face => {
                ui.strong("Yüz işlemleri");
                let (mut dist, mut inset) = (self.modeler.extrude_dist, self.modeler.inset_amount);
                super::unit_field(ui, unit, "Çıkarma mesafesi", &mut dist, -1e6);
                self.modeler.extrude_dist = dist;
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(n > 0, egui::Button::new("Çıkar (Extrude)")).clicked() {
                        self.edit_extrude(dist);
                    }
                });
                super::unit_field(ui, unit, "İçeri ekleme miktarı", &mut inset, 1.0);
                self.modeler.inset_amount = inset;
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(n > 0, egui::Button::new("İçeri ekle (Inset)")).clicked() {
                        self.edit_inset(inset);
                    }
                    if ui.add_enabled(n > 0, egui::Button::new("Böl")).clicked() {
                        self.edit_subdivide();
                    }
                    if ui.add_enabled(n > 0, egui::Button::new("Yönü ters çevir")).clicked() {
                        self.edit_flip();
                    }
                });
            }
            Sub::Edge => {
                ui.strong("Kenar işlemleri");
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(n > 0, egui::Button::new("Ortadan böl")).clicked() {
                        self.edit_split_edges();
                    }
                    if ui.add_enabled(n > 0, egui::Button::new("Kenarı büz")).on_hover_text("Seçili kenarlardan birinin iki ucunu ortada birleştirir").clicked() {
                        self.edit_collapse_edges();
                    }
                });
            }
            Sub::Vert => {
                ui.strong("Köşe işlemleri");
                let mut d = self.modeler.chamfer_dist;
                super::unit_field(ui, unit, "Pah mesafesi", &mut d, 1.0);
                self.modeler.chamfer_dist = d;
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(n > 0, egui::Button::new("Köşe pahı")).clicked() {
                        self.edit_chamfer(d);
                    }
                    if ui.add_enabled(n > 1, egui::Button::new("Birleştir")).clicked() {
                        self.edit_merge_vertices();
                    }
                });
            }
        }
        if ui.add_enabled(n > 0, egui::Button::new("Seçimi sil (Del)")).clicked() {
            self.edit_delete();
        }
        if ui.button("Tüm yüzleri böl").on_hover_text("Ağı sıklaştırır; sonra köşeleri taşıyarak biçimlendirin").clicked() {
            self.edit_subdivide_all();
        }
        ui.separator();
        ui.strong("Seçimi dönüştür (sayısal)");
        ui.label(RichText::new("Sürükleyerek dönüştürmek için W / E / R tutamaçlarını kullanın.").small());
        let mut delta = self.modeler.edit_delta;
        ui.horizontal(|ui| {
            for (k, a) in ["ΔX", "ΔY", "ΔZ"].iter().enumerate() {
                super::unit_field(ui, unit, a, &mut delta[k], -1e6);
            }
        });
        self.modeler.edit_delta = delta;
        if ui.add_enabled(n > 0, egui::Button::new("Taşı")).clicked() {
            let d = [delta[0], -delta[1], delta[2]];
            self.edit_numeric(Xform::Move(d));
        }
        ui.horizontal(|ui| {
            ui.label("Ölçek ×");
            ui.add(egui::DragValue::new(&mut self.modeler.edit_scale).speed(0.01).range(0.05..=20.0));
            if ui.add_enabled(n > 0, egui::Button::new("Ölçekle")).clicked() {
                let f = self.modeler.edit_scale;
                self.edit_numeric(Xform::Scale(None, [1.0, 0.0, 0.0], f));
            }
        });
        ui.horizontal(|ui| {
            ui.label("Açı");
            ui.add(egui::DragValue::new(&mut self.modeler.edit_angle).range(-360.0..=360.0).suffix("°"));
            for (k, a) in ["X", "Y", "Z"].iter().enumerate() {
                if ui.add_enabled(n > 0, egui::Button::new(format!("Döndür {a}"))).clicked() {
                    let ang = self.modeler.edit_angle.to_radians();
                    self.edit_numeric(Xform::Rotate(k, USER_AXES[k], ang));
                }
            }
        });
        ui.separator();
        if ui.button("Düzenlemeden çık (Enter)").clicked() {
            self.model_exit_edit();
        }
    }
}

enum Picked {
    Vert(u32),
    Edge(Edge),
    Face(usize),
}
