//! 3B modelleme görünümü: cisim ekleme, seçme, taşı/döndür/ölçekle tutamaçları, görünümler,
//! köşe/kenar/yüz düzenleme, pah, boolean, bölme, dizi ve dışa aktarma.

mod edit;
mod view;

use super::{safe_name, EvApp};
use crate::geometry::{pt, Pt};
use crate::project::{floor_name, ShapeKind};
use crate::renderer_3d::{build_scene, render, v3, Camera, Scene, SceneOptions, SLAB, V3};
use crate::solid::{self, csg, mesh, BoolOp, Poly, Shape, Solid, COLORS, P3};
use eframe::egui::{self, Color32, PointerButton, RichText, Sense};
use edit::{Edit, Sub};
use std::collections::HashMap;
use std::path::Path;
use view::{Gizmo, Grab, StdView, Tool3, View, Xform};

/// Kenar çizgisi: iki komşu yüzün normaliyle (görünürlük için).
struct Line {
    a: P3,
    b: P3,
    n1: P3,
    n2: P3,
    solid: u64,
}

struct Built {
    key: String,
    scene: Scene,
    picks: Vec<(u64, Vec<[V3; 3]>)>,
    lines: Vec<Line>,
}

/// Tutamakla sürüklemede başlangıç durumu.
#[derive(Clone)]
enum GSnap {
    Objects(Vec<(u64, P3, P3, P3)>),
    Verts { original: Vec<P3>, affected: Vec<u32> },
}

pub struct ModelerState {
    /// Seçim sırası önemlidir: ilk cisim boolean işleminde esas alınır.
    pub selected: Vec<u64>,
    pub show_house: bool,
    pub split_axis: usize,
    pub split_count: u32,
    pub split_gap: f64,
    pub array_count: u32,
    pub array_step: P3,
    pub extrude_height: f64,
    pub message: String,
    pub tool: Tool3,
    pub edit: Option<Edit>,
    pub wire: bool,
    pub edges_on: bool,
    pub axes_on: bool,
    pub pivot_origin: bool,
    fit: bool,
    pub extrude_dist: f64,
    pub inset_amount: f64,
    pub chamfer_dist: f64,
    pub edit_delta: P3,
    pub edit_scale: f64,
    pub edit_angle: f64,
    camera: Option<Camera>,
    /// Cisim tanımı -> yerel ağ (boolean hesapları yinelenmesin).
    cache: HashMap<String, Vec<Poly>>,
    scene: Option<Built>,
    texture: Option<(String, egui::TextureHandle)>,
    /// Sürüklenen cisimlerin başlangıç konumları, düzlem yüksekliği ve tutulan nokta.
    drag: Option<(Vec<(u64, P3)>, f64, (f64, f64))>,
    gdrag: Option<(Grab, GSnap)>,
    marquee: Option<(egui::Pos2, egui::Pos2)>,
    orient_hover: Option<StdView>,
}

impl Default for ModelerState {
    fn default() -> Self {
        Self {
            selected: Vec::new(),
            show_house: false,
            split_axis: 0,
            split_count: 2,
            split_gap: 50.0,
            array_count: 3,
            array_step: [1500.0, 0.0, 0.0],
            extrude_height: 1000.0,
            message: String::new(),
            tool: Tool3::Select,
            edit: None,
            wire: false,
            edges_on: true,
            axes_on: true,
            pivot_origin: false,
            fit: false,
            extrude_dist: 300.0,
            inset_amount: 100.0,
            chamfer_dist: 150.0,
            edit_delta: [0.0, 0.0, 500.0],
            edit_scale: 1.5,
            edit_angle: 45.0,
            camera: None,
            cache: HashMap::new(),
            scene: None,
            texture: None,
            drag: None,
            gdrag: None,
            marquee: None,
            orient_hover: None,
        }
    }
}

impl ModelerState {
    /// Kamerayı seçime (yoksa tüm cisimlere) sığdırır.
    pub fn refit(&mut self) {
        self.fit = true;
    }
}

fn edit_centroid(pts: &[P3]) -> P3 {
    solid::edit::centroid(pts)
}

fn ray_triangle(o: P3, d: P3, t: &[P3; 3]) -> Option<f64> {
    let e1 = csg::sub(t[1], t[0]);
    let e2 = csg::sub(t[2], t[0]);
    let p = csg::cross(d, e2);
    let det = csg::dot(e1, p);
    if det.abs() < 1e-9 {
        return None;
    }
    let s = csg::sub(o, t[0]);
    let u = csg::dot(s, p) / det;
    let q = csg::cross(s, e1);
    let v = csg::dot(d, q) / det;
    let dist = csg::dot(e2, q) / det;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && dist > 0.0).then_some(dist)
}

fn hit_triangle(o: P3, d: P3, t: &[V3; 3]) -> Option<f64> {
    ray_triangle(o, d, &t.map(|p| [p.x, p.y, p.z]))
}

impl EvApp {
    fn snap(&self, v: f64) -> f64 {
        let s = &self.project.settings;
        if s.grid_snap && s.grid_step > 0.0 {
            (v / s.grid_step).round() * s.grid_step
        } else {
            v
        }
    }

    fn floor_z(&self) -> f64 {
        self.floor as f64 * (self.project.settings.wall_height + SLAB)
    }

    fn selected_solids(&self) -> Vec<Solid> {
        self.modeler.selected.iter().filter_map(|id| self.project.solids.iter().find(|s| s.id == *id)).cloned().collect()
    }

    fn model_done(&mut self, message: String) {
        self.modeler.message = message.clone();
        self.status = message;
        self.commit();
    }

    fn model_fail(&mut self, message: String) {
        self.modeler.message = message.clone();
        self.status = message;
    }

    /// Yeni cisim ekler ve seçer.
    pub fn model_add(&mut self, shape: Shape) -> u64 {
        self.commit();
        let id = self.project.new_id();
        let mut s = Solid::new(id, format!("{} {}", shape.label(), self.project.solids.len() + 1), shape);
        s.color = COLORS[self.project.solids.len() % COLORS.len()];
        let c = self.modeler.camera.map_or(v3(0.0, 0.0, 0.0), |c| c.target);
        let (x, mut y) = (self.snap(c.x), self.snap(c.y));
        let z = self.floor_z();
        while self.project.solids.iter().any(|o| (o.pos[0] - x).abs() < 1.0 && (o.pos[1] - y).abs() < 1.0 && (o.pos[2] - z).abs() < 1.0) {
            y += 500.0;
        }
        s.pos = [x, y, z];
        self.project.solids.push(s);
        self.modeler.selected = vec![id];
        self.model_done("Cisim eklendi. Taşımak için sürükleyin; ölçüleri sağ panelden değiştirin.".into());
        id
    }

    pub fn model_delete(&mut self) {
        if self.modeler.edit.is_some() {
            return self.edit_delete();
        }
        if self.modeler.selected.is_empty() {
            return;
        }
        self.commit();
        let ids = std::mem::take(&mut self.modeler.selected);
        self.project.solids.retain(|s| !ids.contains(&s.id));
        self.model_done(format!("{} cisim silindi.", ids.len()));
    }

    pub fn model_duplicate(&mut self) {
        let selected = self.selected_solids();
        if selected.is_empty() {
            return;
        }
        self.commit();
        let mut ids = Vec::new();
        for mut s in selected {
            s.id = self.project.new_id();
            s.name = format!("{} kopya", s.name);
            s.pos = csg::add(s.pos, [500.0, 500.0, 0.0]);
            ids.push(s.id);
            self.project.solids.push(s);
        }
        self.modeler.selected = ids;
        self.model_done("Kopyalandı.".into());
    }

    /// Seçili cisimleri (yerinde) aynalar; `axis` 0 = X, 1 = Y, 2 = Z.
    pub fn model_mirror(&mut self, axis: usize) {
        self.commit();
        let ids = self.modeler.selected.clone();
        for s in self.project.solids.iter_mut().filter(|s| ids.contains(&s.id)) {
            let Some((lo, hi)) = s.bounds() else { continue };
            // Dünya ekseninde yansıma: ölçek + dönme açılarının işareti.
            s.scale[axis] *= -1.0;
            for k in 0..3 {
                if k != axis {
                    s.rot[k] = -s.rot[k];
                }
            }
            if let Some((a, b)) = s.bounds() {
                s.pos[axis] += (lo[axis] + hi[axis] - a[axis] - b[axis]) / 2.0;
            }
        }
        self.model_done("Aynalandı.".into());
    }

    pub fn model_array(&mut self) {
        let selected = self.selected_solids();
        if selected.is_empty() {
            return;
        }
        self.commit();
        let (count, step) = (self.modeler.array_count.clamp(2, 50), self.modeler.array_step);
        let mut ids = self.modeler.selected.clone();
        for i in 1..count {
            for source in &selected {
                let mut s = source.clone();
                s.id = self.project.new_id();
                s.name = format!("{} ({})", source.name, i + 1);
                s.pos = csg::add(s.pos, csg::mul(step, i as f64));
                ids.push(s.id);
                self.project.solids.push(s);
            }
        }
        self.modeler.selected = ids;
        self.model_done(format!("Dizi oluşturuldu: {count} adet."));
    }

    pub fn model_boolean(&mut self, op: BoolOp) {
        let parts = self.selected_solids();
        let first_index = parts.first().and_then(|p| self.project.solids.iter().position(|s| s.id == p.id));
        let ids = self.modeler.selected.clone();
        let id = self.project.new_id();
        match solid::boolean(id, op, parts) {
            Ok(result) => {
                self.commit();
                self.project.solids.retain(|s| !ids.contains(&s.id));
                let at = first_index.unwrap_or(0).min(self.project.solids.len());
                self.project.solids.insert(at, result);
                self.modeler.selected = vec![id];
                self.model_done(format!("{} uygulandı. “Ayır” ile parçalara dönebilirsiniz.", op.label()));
            }
            Err(e) => self.model_fail(e),
        }
    }

    pub fn model_separate(&mut self) {
        let selected = self.selected_solids();
        let Some(parts) = selected.first().and_then(solid::separate) else {
            return self.model_fail("Ayırmak için boolean sonucu bir cisim seçin.".into());
        };
        self.commit();
        let source = selected[0].id;
        self.project.solids.retain(|s| s.id != source);
        self.modeler.selected = parts.iter().map(|p| p.id).collect();
        self.project.solids.extend(parts);
        self.model_done("Parçalar ayrıldı.".into());
    }

    pub fn model_split(&mut self) {
        let Some(source) = self.selected_solids().into_iter().next() else {
            return self.model_fail("Bölmek için bir cisim seçin.".into());
        };
        let (axis, count, gap) = (self.modeler.split_axis, self.modeler.split_count, self.modeler.split_gap);
        let project = &mut self.project;
        match solid::split(&source, axis, count, gap, &mut || project.new_id()) {
            Ok(parts) => {
                self.commit();
                self.project.solids.retain(|s| s.id != source.id);
                self.modeler.selected = parts.iter().map(|p| p.id).collect();
                let n = parts.len();
                self.project.solids.extend(parts);
                self.model_done(format!("{n} parçaya bölündü."));
            }
            Err(e) => self.model_fail(e),
        }
    }

    /// 2B plandaki kapalı çizimleri (seçiliyse yalnız onları) yükseltip cisme çevirir.
    pub fn model_extrude(&mut self) {
        let floor = self.current();
        let chosen: Vec<u64> = self.selection.iter().filter_map(|i| if let crate::edit::Item::Shape(id) = i { Some(*id) } else { None }).collect();
        let outlines: Vec<Vec<Pt>> = floor
            .shapes
            .iter()
            .filter(|s| chosen.is_empty() || chosen.contains(&s.id))
            .filter_map(|s| match s.kind {
                ShapeKind::Polygon if s.points.len() >= 3 => Some(s.points.clone()),
                ShapeKind::Circle if s.points.len() >= 2 => {
                    let (c, r) = (s.points[0], s.points[0].dist(s.points[1]));
                    Some((0..48).map(|i| i as f64 / 48.0 * std::f64::consts::TAU).map(|a| pt(c.x + r * a.cos(), c.y + r * a.sin())).collect())
                }
                _ => None,
            })
            .collect();
        if outlines.is_empty() {
            return self.model_fail("Yükseltilecek çizim yok. 2B planda Çember veya Çokgen çizin (Dikdörtgen için “Duvar olarak çiz” kapalı olmalı).".into());
        }
        self.commit();
        let z = self.floor_z();
        let mut ids = Vec::new();
        for points in outlines {
            let b = crate::geometry::Bounds::of(&points);
            let c = b.center();
            let id = self.project.new_id();
            let shape = Shape::Extrude { points: points.iter().map(|p| *p - c).collect(), h: self.modeler.extrude_height, bevel: 0.0, segments: 1 };
            let mut s = Solid::new(id, format!("Yükseltme {}", self.project.solids.len() + 1), shape);
            s.color = COLORS[self.project.solids.len() % COLORS.len()];
            s.pos = [c.x, c.y, z];
            self.project.solids.push(s);
            ids.push(id);
        }
        self.modeler.camera = None;
        self.modeler.selected = ids;
        self.model_done("Çizimden cisim oluşturuldu.".into());
    }

    /// Uzantıya göre STL veya OBJ yazar; seçim varsa yalnız seçilenler.
    pub fn model_export(&mut self, path: &Path) {
        let mut list = self.selected_solids();
        if list.is_empty() {
            list = self.project.solids.clone();
        }
        let obj = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("obj"));
        let text = if obj { solid::to_obj(&list) } else { solid::to_stl(&list) };
        self.status = match std::fs::write(path, text) {
            Ok(()) => format!("Dışa aktarıldı: {}", path.display()),
            Err(e) => format!("Dışa aktarılamadı: {e}"),
        };
        self.modeler.message = self.status.clone();
    }

    fn model_export_dialog(&mut self, ext: &str) {
        let name = format!("{}_model.{ext}", safe_name(&self.project.name));
        if let Some(p) = rfd::FileDialog::new().add_filter(ext.to_uppercase(), &[ext]).set_file_name(name).save_file() {
            self.model_export(&p);
        }
    }

    /// Geri alma sonrası artık var olmayan cisimleri seçimden çıkarır.
    pub(super) fn model_prune(&mut self) {
        let solids = &self.project.solids;
        self.modeler.selected.retain(|id| solids.iter().any(|s| s.id == *id));
        self.modeler.drag = None;
        self.modeler.gdrag = None;
        let valid = self.modeler.edit.as_ref().is_some_and(|e| solids.iter().any(|s| s.id == e.solid && matches!(s.shape, Shape::Mesh(_))));
        if !valid {
            self.modeler.edit = None;
        } else if let Some(i) = self.edit_solid().map(|s| s.id).and_then(|id| self.project.solids.iter().position(|s| s.id == id)) {
            if let Shape::Mesh(m) = &self.project.solids[i].shape {
                let m = m.clone();
                if let Some(e) = self.modeler.edit.as_mut() {
                    e.validate(&m);
                }
            }
        }
    }

    pub(super) fn model_left(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Cisim ekle");
            ui.horizontal_wrapped(|ui| {
                for (label, shape) in [
                    ("➕ Kutu", Shape::Box { w: 1000.0, d: 1000.0, h: 1000.0, bevel: 0.0, segments: 1 }),
                    ("➕ Silindir", Shape::Cylinder { r: 500.0, h: 1000.0, sides: 32, bevel: 0.0, segments: 1 }),
                    ("➕ Koni", Shape::Cone { r: 500.0, r_top: 0.0, h: 1000.0, sides: 32, bevel: 0.0, segments: 1 }),
                    ("➕ Küre", Shape::Sphere { r: 500.0, sides: 32 }),
                    ("➕ Halka", Shape::Torus { r: 500.0, tube: 120.0, sides: 32 }),
                ] {
                    if ui.button(label).clicked() {
                        self.model_add(shape);
                    }
                }
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.button("⬆ Çizimden yükselt").on_hover_text("2B plandaki Çember, Çokgen veya Dikdörtgen çizimlerini cisme çevirir").clicked() {
                    self.model_extrude();
                }
                self.length(ui, "Yükseklik", |a| &mut a.modeler.extrude_height, 10.0);
            });
            ui.separator();
            ui.heading(format!("Cisimler ({})", self.project.solids.len()));
            ui.label(RichText::new("Ctrl veya Shift ile birden çok seçin.").small());
            let multi = ui.input(|i| i.modifiers.command || i.modifiers.shift);
            let mut click = None;
            for s in &mut self.project.solids {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut s.visible, "").on_hover_text("Görünürlük");
                    let order = self.modeler.selected.iter().position(|id| *id == s.id);
                    let text = match order {
                        Some(i) if self.modeler.selected.len() > 1 => format!("{}. {}", i + 1, s.name),
                        _ => s.name.clone(),
                    };
                    if ui.selectable_label(order.is_some(), text).clicked() {
                        click = Some(s.id);
                    }
                });
            }
            if let Some(id) = click {
                self.model_click(id, multi);
            }
            ui.separator();
            ui.checkbox(&mut self.modeler.show_house, "Evi de göster");
            ui.horizontal(|ui| {
                if ui.button("STL kaydet…").clicked() {
                    self.model_export_dialog("stl");
                }
                if ui.button("OBJ kaydet…").clicked() {
                    self.model_export_dialog("obj");
                }
            });
        });
    }


    /// Seçili cisimlerin kullanıcı eksenindeki (Y yukarı) sınırları.
    fn user_bounds(s: &Solid) -> Option<(P3, P3)> {
        let (lo, hi) = s.bounds()?;
        Some(([lo[0], -hi[1], lo[2]], [hi[0], -lo[1], hi[2]]))
    }

    fn shift_user(s: &mut Solid, axis: usize, delta: f64) {
        if axis == 1 {
            s.pos[1] -= delta;
        } else {
            s.pos[axis] += delta;
        }
    }

    pub fn model_align(&mut self, axis: usize, mode: u8) {
        let ids = self.modeler.selected.clone();
        let Some(reference) = ids.first().and_then(|id| self.project.solids.iter().find(|s| s.id == *id)).and_then(Self::user_bounds) else { return };
        let pick = |b: (P3, P3)| match mode {
            0 => b.0[axis],
            1 => (b.0[axis] + b.1[axis]) / 2.0,
            _ => b.1[axis],
        };
        let target = pick(reference);
        self.commit();
        for s in self.project.solids.iter_mut().filter(|s| ids.contains(&s.id) && Some(&s.id) != ids.first()) {
            if let Some(b) = Self::user_bounds(s) {
                let d = target - pick(b);
                Self::shift_user(s, axis, d);
            }
        }
        self.model_done("Hizalandı.".into());
    }

    pub fn model_distribute(&mut self, axis: usize) {
        let ids = self.modeler.selected.clone();
        let mut items: Vec<(u64, f64)> = ids.iter().filter_map(|id| self.project.solids.iter().find(|s| s.id == *id)).filter_map(|s| Self::user_bounds(s).map(|b| (s.id, (b.0[axis] + b.1[axis]) / 2.0))).collect();
        if items.len() < 3 {
            return;
        }
        items.sort_by(|a, b| a.1.total_cmp(&b.1));
        let (first, last) = (items[0].1, items[items.len() - 1].1);
        self.commit();
        for (i, (id, c)) in items.iter().enumerate() {
            let want = first + (last - first) * i as f64 / (items.len() - 1) as f64;
            if let Some(s) = self.project.solids.iter_mut().find(|s| s.id == *id) {
                Self::shift_user(s, axis, want - c);
            }
        }
        self.model_done("Eşit aralıkla dağıtıldı.".into());
    }

    pub fn model_drop(&mut self) {
        let ids = self.modeler.selected.clone();
        let z = self.floor_z();
        self.commit();
        for s in self.project.solids.iter_mut().filter(|s| ids.contains(&s.id)) {
            if let Some((lo, _)) = s.bounds() {
                s.pos[2] += z - lo[2];
            }
        }
        self.model_done("Zemine oturtuldu.".into());
    }

    pub fn model_center(&mut self) {
        let ids = self.modeler.selected.clone();
        self.commit();
        for s in self.project.solids.iter_mut().filter(|s| ids.contains(&s.id)) {
            if let Some((lo, hi)) = s.bounds() {
                s.pos[0] -= (lo[0] + hi[0]) / 2.0;
                s.pos[1] -= (lo[1] + hi[1]) / 2.0;
            }
        }
        self.model_done("Merkeze alındı.".into());
    }

    pub fn model_isolate(&mut self) {
        let ids = self.modeler.selected.clone();
        for s in &mut self.project.solids {
            s.visible = ids.contains(&s.id);
        }
        self.modeler.message = "Seçili dışındakiler gizlendi (Hepsini göster ile geri gelir).".into();
    }

    /// Ctrl+A.
    pub fn model_select_all(&mut self) {
        if self.modeler.edit.is_some() {
            self.edit_select_all();
        } else {
            self.modeler.selected = self.project.solids.iter().map(|s| s.id).collect();
        }
    }

    /// Esc.
    pub fn model_escape(&mut self) {
        if let Some(e) = self.modeler.edit.as_mut() {
            e.clear();
        } else {
            self.modeler.selected.clear();
        }
    }

    fn model_click(&mut self, id: u64, multi: bool) {
        if self.modeler.edit.as_ref().is_some_and(|e| e.solid != id) {
            self.model_exit_edit();
        }
        let sel = &mut self.modeler.selected;
        if !multi {
            *sel = vec![id];
        } else if let Some(i) = sel.iter().position(|x| *x == id) {
            sel.remove(i);
        } else {
            sel.push(id);
        }
    }

    /// Uygulamanın seçili biriminde uzunluk alanı.
    fn length(&mut self, ui: &mut egui::Ui, label: &str, field: impl Fn(&mut EvApp) -> &mut f64, min: f64) {
        let unit = self.unit();
        let value = field(self);
        unit_field(ui, unit, label, value, min);
    }

    pub(super) fn model_right(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            if !self.modeler.message.is_empty() {
                ui.label(RichText::new(&self.modeler.message).color(Color32::from_rgb(200, 120, 30)));
                ui.separator();
            }
            if self.modeler.edit.is_some() {
                self.edit_panel(ui);
                return;
            }
            let unit = self.unit();
            let ids = self.modeler.selected.clone();
            let Some(first) = ids.first().copied() else {
                ui.label("Bir cisim ekleyin veya görünümde tıklayarak seçin.");
                return;
            };
            if ids.len() == 1 {
                if let Some(s) = self.project.solids.iter_mut().find(|s| s.id == first) {
                    solid_properties(ui, unit, s);
                }
            } else {
                ui.heading(format!("{} cisim seçili", ids.len()));
            }
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                if ui.button("Kopyala").on_hover_text("Ctrl+D").clicked() {
                    self.model_duplicate();
                }
                if ui.button("Sil").on_hover_text("Del").clicked() {
                    self.model_delete();
                }
                for (axis, label) in [(0, "Aynala X"), (1, "Aynala Y"), (2, "Aynala Z")] {
                    if ui.button(label).clicked() {
                        self.model_mirror(axis);
                    }
                }
            });
            if ui.add_enabled(ids.len() == 1, egui::Button::new("✎ Ağı düzenle: köşe / kenar / yüz (Enter)")).clicked() {
                self.model_enter_edit();
            }
            ui.separator();
            ui.strong("Konumlandır");
            ui.horizontal_wrapped(|ui| {
                if ui.button("Zemine oturt").on_hover_text("Cismin tabanını çalışma düzlemine indirir").clicked() {
                    self.model_drop();
                }
                if ui.button("Merkeze al (X,Y)").clicked() {
                    self.model_center();
                }
                if ui.button("Yalnız bunu göster").on_hover_text("Seçili olmayanları gizler").clicked() {
                    self.model_isolate();
                }
                if ui.button("Hepsini göster").clicked() {
                    for s in &mut self.project.solids {
                        s.visible = true;
                    }
                }
            });
            if ids.len() >= 2 {
                ui.label(RichText::new("Hizala (ilk seçilene göre) · Min / Orta / Maks").small());
                for (axis, name) in [(0usize, "X"), (1, "Y"), (2, "Z")] {
                    ui.horizontal(|ui| {
                        ui.label(name);
                        for (mode, label) in [(0u8, "Min"), (1, "Orta"), (2, "Maks")] {
                            if ui.small_button(label).clicked() {
                                self.model_align(axis, mode);
                            }
                        }
                        if ids.len() >= 3 && ui.small_button("Eşit dağıt").clicked() {
                            self.model_distribute(axis);
                        }
                    });
                }
            }
            ui.separator();
            ui.strong("Boolean");
            ui.label(RichText::new("En az iki cisim seçin. “Çıkar” ilk seçilenden diğerlerini çıkarır.").small());
            ui.horizontal_wrapped(|ui| {
                for op in BoolOp::ALL {
                    if ui.add_enabled(ids.len() >= 2, egui::Button::new(op.label())).clicked() {
                        self.model_boolean(op);
                    }
                }
                let separable = self.selected_solids().first().is_some_and(|s| matches!(s.shape, Shape::Boolean { .. }));
                if ui.add_enabled(separable, egui::Button::new("Ayır")).clicked() {
                    self.model_separate();
                }
            });
            ui.separator();
            ui.strong("Parçalara böl");
            ui.horizontal(|ui| {
                ui.label("Eksen");
                for (i, a) in ["X", "Y", "Z"].iter().enumerate() {
                    ui.selectable_value(&mut self.modeler.split_axis, i, *a);
                }
                ui.add(egui::DragValue::new(&mut self.modeler.split_count).range(2..=20).suffix(" parça"));
            });
            self.length(ui, "Aradaki boşluk", |a| &mut a.modeler.split_gap, 0.0);
            if ui.button("Böl").clicked() {
                self.model_split();
            }
            ui.separator();
            ui.strong("Dizi (çoğaltarak sırala)");
            ui.add(egui::DragValue::new(&mut self.modeler.array_count).range(2..=50).suffix(" adet"));
            ui.horizontal(|ui| {
                for (i, a) in ["ΔX", "ΔY", "ΔZ"].iter().enumerate() {
                    unit_field(ui, unit, a, &mut self.modeler.array_step[i], -1e6);
                }
            });
            if ui.button("Dizi oluştur").clicked() {
                self.model_array();
            }
        });
    }

    /// Sahne: zemin ızgarası (veya ev) ve cisimler; seçililer turuncu.
    fn model_scene(&mut self) -> bool {
        let key = format!(
            "{}|{:?}|{}|{}|{}|{}|{}|{}",
            serde_json::to_string(&self.project.solids).unwrap_or_default(),
            self.modeler.selected,
            self.modeler.show_house,
            self.dark,
            self.revision,
            self.floor,
            self.modeler.wire,
            self.modeler.edges_on
        );
        if self.modeler.scene.as_ref().is_some_and(|s| s.key == key) {
            return false;
        }
        let wire = self.modeler.wire;
        let mut scene = if self.modeler.show_house {
            build_scene(&self.project, &SceneOptions { solids: false, ..Default::default() })
        } else {
            let mut s = Scene::default();
            let z = self.floor_z();
            let (ground, line) = if self.dark { ([52, 56, 66], [86, 92, 106]) } else { ([214, 216, 220], [160, 165, 175]) };
            s.floor_polygon(&[pt(-6000.0, -6000.0), pt(6000.0, -6000.0), pt(6000.0, 6000.0), pt(-6000.0, 6000.0)], z - 8.0, ground);
            for i in -12..=12 {
                let a = i as f64 * 500.0;
                let w = if i == 0 { 14.0 } else { 5.0 };
                s.floor_polygon(&[pt(a - w, -6000.0), pt(a + w, -6000.0), pt(a + w, 6000.0), pt(a - w, 6000.0)], z - 3.0, line);
                s.floor_polygon(&[pt(-6000.0, a - w), pt(6000.0, a - w), pt(6000.0, a + w), pt(-6000.0, a + w)], z - 3.0, line);
            }
            s.radius = 6000.0;
            s
        };
        let mut picks = Vec::new();
        let mut lines = Vec::new();
        let mut cache = std::mem::take(&mut self.modeler.cache);
        let mut used = HashMap::new();
        let threshold = if wire { 1.0f64 } else { 24.0 }.to_radians().cos();
        for s in self.project.solids.iter().filter(|s| s.visible) {
            let k = serde_json::to_string(&(&s.shape, s.color)).unwrap_or_default();
            let local = cache.remove(&k).or_else(|| used.get(&k).cloned()).unwrap_or_else(|| s.local_mesh());
            used.insert(k, local.clone());
            let selected = self.modeler.selected.contains(&s.id);
            let mut tris = Vec::new();
            let world = s.transform(local);
            for poly in &world {
                let color = if selected { [((poly.color[0] as u32 + 255 * 2) / 3) as u8, ((poly.color[1] as u32 + 150 * 2) / 3) as u8, ((poly.color[2] as u32 + 30 * 2) / 3) as u8] } else { poly.color };
                let pts: Vec<V3> = poly.pts.iter().map(|p| v3(p[0], p[1], p[2])).collect();
                for i in 1..pts.len() - 1 {
                    tris.push([pts[0], pts[i], pts[i + 1]]);
                }
                if !wire {
                    scene.polygon(&pts, color, 255);
                }
            }
            if self.modeler.edges_on || wire {
                feature_lines(&world, threshold, s.id, &mut lines);
            }
            picks.push((s.id, tris));
        }
        self.modeler.cache = used;
        self.modeler.scene = Some(Built { key, scene, picks, lines });
        true
    }

    /// Verilen cisimlerin sınır kutusu; yoksa `None`.
    fn solids_bounds(&self, ids: Option<&[u64]>) -> Option<(P3, P3)> {
        let mut it = self.project.solids.iter().filter(|s| s.visible && ids.is_none_or(|l| l.contains(&s.id))).filter_map(Solid::bounds);
        let (mut lo, mut hi) = it.next()?;
        for (a, b) in it {
            for k in 0..3 {
                lo[k] = lo[k].min(a[k]);
                hi[k] = hi[k].max(b[k]);
            }
        }
        Some((lo, hi))
    }

    fn model_default_camera(&self) -> Camera {
        let z = self.floor_z();
        let (lo, hi) = self.solids_bounds(None).unwrap_or(([-1000.0, -1000.0, z], [1000.0, 1000.0, z + 1000.0]));
        let size = csg::len(csg::sub(hi, lo)).max(1500.0);
        Camera { target: v3((lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0), yaw: -0.6, pitch: 0.55, dist: size * 1.7, walk: false, ortho: false }
    }

    /// Bakış açısını koruyarak seçime (veya tüm cisimlere) sığdırır.
    fn fit_camera(&self, mut cam: Camera, selection: bool) -> Camera {
        let sel = self.modeler.selected.clone();
        let bounds = if selection && !sel.is_empty() { self.solids_bounds(Some(&sel)) } else { None };
        let z = self.floor_z();
        let (lo, hi) = bounds.or_else(|| self.solids_bounds(None)).unwrap_or(([-1000.0, -1000.0, z], [1000.0, 1000.0, z + 1000.0]));
        let size = csg::len(csg::sub(hi, lo)).max(800.0);
        cam.target = v3((lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0);
        cam.dist = size * 1.7;
        cam
    }

    /// Q/W/E/R araç tuşları ve Enter.
    fn model_keys(&mut self, ui: &mut egui::Ui) {
        if ui.ctx().wants_keyboard_input() {
            return;
        }
        let none = egui::Modifiers::NONE;
        for (k, t) in [(egui::Key::Q, Tool3::Select), (egui::Key::W, Tool3::Move), (egui::Key::E, Tool3::Rotate), (egui::Key::R, Tool3::Scale)] {
            if ui.input_mut(|i| i.consume_key(none, k)) {
                self.modeler.tool = t;
            }
        }
        if ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.any()) {
            self.model_toggle_edit();
        }
    }

    fn model_toolbar(&mut self, ui: &mut egui::Ui, cam: &mut Camera) {
        ui.horizontal_wrapped(|ui| {
            for t in Tool3::ALL {
                if ui.selectable_label(self.modeler.tool == t, format!("{} ({})", t.label(), t.key())).clicked() {
                    self.modeler.tool = t;
                }
            }
            ui.separator();
            let editing = self.modeler.edit.is_some();
            if ui.selectable_label(editing, "✎ Düzenle (Enter)").on_hover_text("Seçili cismin köşe, kenar ve yüzlerini düzenler").clicked() {
                self.model_toggle_edit();
            }
            if editing {
                let current = self.modeler.edit.as_ref().map(|e| e.sub);
                for s in Sub::ALL {
                    if ui.selectable_label(current == Some(s), s.label()).clicked() {
                        self.edit_set_sub(s);
                    }
                }
            } else {
                ui.checkbox(&mut self.modeler.pivot_origin, "Köken etrafında").on_hover_text("Kapalıyken döndürme/ölçekleme cismin merkezinden, açıkken kökeninden yapılır");
            }
        });
        ui.horizontal_wrapped(|ui| {
            let current = StdView::of(cam).or(if cam.ortho { None } else { Some(StdView::Persp) });
            for v in StdView::ALL {
                if ui.selectable_label(current == Some(v), v.label()).clicked() {
                    v.apply(cam);
                }
            }
            ui.checkbox(&mut cam.ortho, "Ortografik");
            if ui.small_button("-").on_hover_text("Uzaklaştır").clicked() {
                cam.dist = (cam.dist * 1.25).clamp(50.0, 300_000.0);
            }
            if ui.small_button("+").on_hover_text("Yakınlaştır").clicked() {
                cam.dist = (cam.dist / 1.25).clamp(50.0, 300_000.0);
            }
            if ui.button("Tümünü sığdır").clicked() {
                *cam = self.fit_camera(*cam, false);
            }
            if ui.add_enabled(!self.modeler.selected.is_empty(), egui::Button::new("Seçime odaklan (F)")).clicked() {
                *cam = self.fit_camera(*cam, true);
            }
            ui.separator();
            ui.selectable_value(&mut self.modeler.wire, false, "Gölgeli");
            ui.selectable_value(&mut self.modeler.wire, true, "Tel kafes");
            ui.checkbox(&mut self.modeler.edges_on, "Kenarlar");
            ui.checkbox(&mut self.modeler.axes_on, "Eksenler");
        });
    }

    /// Şu anki araca uygun tutamaç.
    fn current_gizmo(&self) -> Option<Gizmo> {
        let tool = self.modeler.tool;
        if tool == Tool3::Select {
            return None;
        }
        if self.modeler.edit.is_some() {
            return self.edit_gizmo(tool);
        }
        let sel = self.selected_solids();
        let first = sel.first()?;
        let single = sel.len() == 1;
        let pivot = if self.modeler.pivot_origin {
            edit_centroid(&sel.iter().map(|s| s.pos).collect::<Vec<_>>())
        } else {
            let (lo, hi) = self.solids_bounds(Some(&self.modeler.selected))?;
            [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0]
        };
        let mut g = Gizmo { tool, pivot, dirs: view::USER_AXES, rings: [true; 3], scale_axes: single };
        match tool {
            Tool3::Rotate => {
                if single {
                    // Euler açıları sırayla X, Y, Z uygulandığı için halkalar: Rz·Ry·ex, Rz·ey, ez.
                    let r = first.rot.map(f64::to_radians);
                    let ex = view::rodrigues(view::rodrigues([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], r[1]), [0.0, 0.0, 1.0], r[2]);
                    let ey = view::rodrigues([0.0, 1.0, 0.0], [0.0, 0.0, 1.0], r[2]);
                    g.dirs = [ex, ey, [0.0, 0.0, 1.0]];
                } else {
                    g.rings = [false, false, true];
                }
            }
            Tool3::Scale if single => g.dirs = first.axes(),
            _ => {}
        }
        Some(g)
    }

    fn begin_gizmo_drag(&mut self, grab: Grab) {
        let gz = grab.gizmo;
        let snap = if let Some(e) = &self.modeler.edit {
            let Some(solid) = self.edit_solid() else { return };
            let Shape::Mesh(m) = &solid.shape else { return };
            let affected = e.affected(m);
            GSnap::Verts { original: affected.iter().map(|v| m.verts[*v as usize]).collect(), affected }
        } else {
            GSnap::Objects(self.selected_solids().iter().map(|s| (s.id, s.pos, s.rot, s.scale)).collect())
        };
        let _ = gz;
        self.commit();
        self.modeler.gdrag = Some((grab, snap));
    }

    fn apply_gizmo(&mut self, grab: &Grab, snap: &GSnap, x: &Xform) {
        let pivot = grab.gizmo.pivot;
        match snap {
            GSnap::Verts { original, affected } => self.edit_transform(original, affected, pivot, x),
            GSnap::Objects(list) => {
                for (id, pos0, rot0, scale0) in list {
                    let Some(s) = self.project.solids.iter_mut().find(|s| s.id == *id) else { continue };
                    match x {
                        Xform::Move(d) => s.pos = csg::add(*pos0, *d),
                        Xform::Rotate(i, axis, a) => {
                            s.pos = csg::add(pivot, view::rodrigues(csg::sub(*pos0, pivot), *axis, *a));
                            s.rot = *rot0;
                            s.rot[*i] = rot0[*i] + a.to_degrees();
                        }
                        Xform::Scale(Some(i), dir, f) => {
                            let along = csg::dot(csg::sub(*pos0, pivot), *dir);
                            s.pos = csg::add(*pos0, csg::mul(*dir, (f - 1.0) * along));
                            s.scale = *scale0;
                            s.scale[*i] = scale0[*i] * f;
                        }
                        Xform::Scale(None, _, f) => {
                            s.pos = csg::add(pivot, csg::mul(csg::sub(*pos0, pivot), *f));
                            s.scale = [scale0[0] * f, scale0[1] * f, scale0[2] * f];
                        }
                    }
                }
            }
        }
    }

    pub(super) fn modeler_ui(&mut self, ui: &mut egui::Ui) {
        let mut cam = self.modeler.camera.unwrap_or_else(|| self.model_default_camera());
        if std::mem::take(&mut self.modeler.fit) {
            cam = self.fit_camera(cam, true);
        }
        self.model_keys(ui);
        self.model_toolbar(ui, &mut cam);
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let rect = response.rect;
        self.model_scene();
        let mut view = View { cam, rect };
        let hover = response.hover_pos();
        let (modifiers, pointer) = ui.input(|i| (i.modifiers, hover.or(i.pointer.hover_pos())));
        let (multi, alt) = (modifiers.command || modifiers.shift, modifiers.alt);
        let snap_step = {
            let s = &self.project.settings;
            (s.grid_snap && s.grid_step > 0.0).then_some(s.grid_step)
        };
        let pick = |state: &ModelerState, view: &View, p: egui::Pos2| -> Option<(u64, P3)> {
            let (o, d) = view.ray(p);
            let built = state.scene.as_ref()?;
            built
                .picks
                .iter()
                .flat_map(|(id, tris)| tris.iter().filter_map(move |t| hit_triangle(o, d, t).map(|dist| (*id, dist))))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(id, dist)| (id, csg::add(o, csg::mul(d, dist))))
        };
        let ground = |view: &View, p: egui::Pos2, z: f64| -> Option<(f64, f64)> {
            let (o, d) = view.ray(p);
            let t = (z - o[2]) / d[2];
            (d[2].abs() > 1e-6 && t > 0.0).then(|| (o[0] + d[0] * t, o[1] + d[1] * t))
        };
        let gizmo = if self.modeler.marquee.is_none() && self.modeler.drag.is_none() { self.current_gizmo() } else { None };
        let hover_handle = match (&gizmo, pointer, &self.modeler.gdrag) {
            (Some(g), Some(p), None) if rect.contains(p) && !alt => g.hit(&view, p),
            _ => None,
        };
        if hover_handle.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }

        if response.drag_started_by(PointerButton::Primary) {
            let press = ui.input(|i| i.pointer.press_origin());
            if let Some(p) = press.filter(|_| !alt) {
                if let Some((g, h)) = gizmo.and_then(|g| g.hit(&view, p).map(|h| (g, h))) {
                    let grab = view::begin_grab(&view, &g, h, p);
                    self.begin_gizmo_drag(grab);
                } else if self.modeler.tool == Tool3::Select && self.modeler.edit.is_some() {
                    self.modeler.marquee = Some((p, p));
                } else if self.modeler.tool == Tool3::Select {
                    if let Some((id, at)) = pick(&self.modeler, &view, p) {
                        if !self.modeler.selected.contains(&id) {
                            self.model_click(id, multi);
                        }
                        let start = self.project.solids.iter().filter(|s| self.modeler.selected.contains(&s.id)).map(|s| (s.id, s.pos)).collect();
                        self.commit();
                        self.modeler.drag = Some((start, at[2], (at[0], at[1])));
                    }
                }
            }
        }

        let d = response.drag_delta();
        let mut label = None;
        if let Some((grab, snap)) = self.modeler.gdrag.clone() {
            if let Some(x) = response.interact_pointer_pos().and_then(|p| view::grab_xform(&view, &grab, p, snap_step)) {
                self.apply_gizmo(&grab, &snap, &x);
                label = Some(view::xform_label(&x, self.unit()));
            }
            if response.drag_stopped() {
                self.modeler.gdrag = None;
                self.model_prune();
            }
        } else if let Some((a, _)) = self.modeler.marquee {
            if let Some(p) = response.interact_pointer_pos() {
                self.modeler.marquee = Some((a, p));
            }
            if response.drag_stopped() {
                if let Some((a, b)) = self.modeler.marquee.take() {
                    self.edit_marquee(&view, egui::Rect::from_two_pos(a, b), multi);
                }
            }
        } else if let Some((start, z, from)) = self.modeler.drag.clone() {
            if let Some(now) = response.interact_pointer_pos().and_then(|p| ground(&view, p, z)) {
                let (dx, dy) = (self.snap(now.0 - from.0), self.snap(now.1 - from.1));
                for (id, pos) in start {
                    if let Some(s) = self.project.solids.iter_mut().find(|s| s.id == id) {
                        s.pos = [pos[0] + dx, pos[1] + dy, pos[2]];
                    }
                }
            }
            if response.drag_stopped() {
                self.modeler.drag = None;
            }
        } else if response.dragged_by(PointerButton::Primary) || (response.dragged_by(PointerButton::Middle) && !modifiers.shift) {
            cam.yaw += d.x as f64 * 0.007;
            cam.pitch = (cam.pitch + d.y as f64 * 0.007).clamp(-1.55, 1.55);
        } else if response.dragged_by(PointerButton::Secondary) || response.dragged_by(PointerButton::Middle) {
            let k = view.mm_per_px(view.target());
            let (right, up) = (view.right(), view.up());
            let shift = csg::add(csg::mul(right, -(d.x as f64) * k), csg::mul(up, d.y as f64 * k));
            cam.target = v3(cam.target.x + shift[0], cam.target.y + shift[1], cam.target.z + shift[2]);
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y) as f64;
            if scroll != 0.0 {
                // İmlecin altındaki nokta yerinde kalacak şekilde yakınlaştır.
                let view_now = View { cam, rect };
                let anchor = pointer.and_then(|p| {
                    let (o, dir) = view_now.ray(p);
                    let f = view_now.fwd();
                    let t = csg::dot(csg::sub(view_now.target(), o), f) / csg::dot(dir, f);
                    Some((p, csg::add(o, csg::mul(dir, t))))
                });
                cam.dist = (cam.dist * (-scroll * 0.002).exp()).clamp(50.0, 300_000.0);
                if let Some((p, before)) = anchor {
                    let view_next = View { cam, rect };
                    let (o, dir) = view_next.ray(p);
                    let f = view_next.fwd();
                    let t = csg::dot(csg::sub(view_next.target(), o), f) / csg::dot(dir, f);
                    let after = csg::add(o, csg::mul(dir, t));
                    let shift = csg::sub(before, after);
                    cam.target = v3(cam.target.x + shift[0], cam.target.y + shift[1], cam.target.z + shift[2]);
                }
            }
        }
        self.modeler.camera = Some(cam);
        view.cam = cam;

        // Tıklama: yön göstergesi, tutamak, sonra seçim.
        if response.clicked() {
            let p = response.interact_pointer_pos();
            if let (Some(v), true) = (self.modeler.orient_hover, p.is_some()) {
                let mut c = cam;
                v.apply(&mut c);
                self.modeler.camera = Some(c);
            } else if hover_handle.is_none() {
                if let Some(p) = p {
                    if self.modeler.edit.is_some() {
                        self.edit_click(&view, p, multi);
                    } else {
                        match pick(&self.modeler, &view, p) {
                            Some((id, _)) => self.model_click(id, multi),
                            None if !multi => self.modeler.selected.clear(),
                            None => {}
                        }
                    }
                }
            }
        }

        // Görüntü.
        let scale = if response.dragged() { 0.6 } else { ui.ctx().pixels_per_point().min(1.5) };
        let (w, h) = (((rect.width() * scale) as usize).min(1600), ((rect.height() * scale) as usize).min(1200));
        let dark = self.dark;
        if let Some(b) = &mut self.modeler.scene {
            let tex_key = format!("{}/{w}x{h}/{:.4}/{:.4}/{:.1}/{:.0}/{:.0}/{:.0}/{}", b.key, cam.yaw, cam.pitch, cam.dist, cam.target.x, cam.target.y, cam.target.z, cam.ortho);
            if w > 16 && h > 16 && self.modeler.texture.as_ref().is_none_or(|t| t.0 != tex_key) {
                b.scene.dark_sky = dark;
                let img = render(&b.scene, &cam, w, h);
                let color = egui::ColorImage::from_rgba_unmultiplied([img.width, img.height], &img.rgba);
                self.modeler.texture = Some((tex_key, ui.ctx().load_texture("modeler", color, egui::TextureOptions::LINEAR)));
            }
        }
        if let Some((_, tex)) = &self.modeler.texture {
            painter.image(tex.id(), rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        }
        let painter = painter.with_clip_rect(rect);
        let ink = if dark { Color32::from_rgb(210, 216, 228) } else { Color32::from_rgb(30, 34, 44) };

        // Eksenler.
        if self.modeler.axes_on {
            let z = self.floor_z();
            for (i, (end, color)) in [([4000.0, 0.0, z], view::AXIS_COLORS[0]), ([0.0, -4000.0, z], view::AXIS_COLORS[1]), ([0.0, 0.0, z + 3000.0], view::AXIS_COLORS[2])].into_iter().enumerate() {
                let o = [0.0, 0.0, z];
                if let (Some((a, _)), Some((b, _))) = (view.project(o), view.project(end)) {
                    painter.line_segment([a, b], egui::Stroke::new(1.6_f32, color.gamma_multiply(0.8)));
                    painter.text(b, egui::Align2::CENTER_BOTTOM, view::AXIS_NAMES[i], egui::FontId::proportional(12.0), color);
                }
            }
        }
        // Kenar çizgileri.
        let edited = self.modeler.edit.as_ref().map(|e| e.solid);
        if let Some(b) = &self.modeler.scene {
            let wire = self.modeler.wire;
            let orange = Color32::from_rgb(255, 140, 20);
            for l in &b.lines {
                if Some(l.solid) == edited {
                    continue;
                }
                let mid = csg::mul(csg::add(l.a, l.b), 0.5);
                let front = view.faces_camera(mid, l.n1) || view.faces_camera(mid, l.n2);
                if !front && !wire {
                    continue;
                }
                let (Some((a, _)), Some((c, _))) = (view.project(l.a), view.project(l.b)) else { continue };
                let selected = self.modeler.selected.contains(&l.solid);
                let color = if selected { orange } else if front { ink.gamma_multiply(0.75) } else { ink.gamma_multiply(0.25) };
                painter.line_segment([a, c], egui::Stroke::new(if selected { 1.6_f32 } else { 1.1 }, color));
            }
        }
        if self.modeler.edit.is_some() {
            self.edit_draw(&painter, &view, pointer);
        }
        if let Some(g) = &gizmo {
            let active = self.modeler.gdrag.as_ref().map(|(g, _)| g.handle);
            g.draw(&painter, &view, hover_handle, active);
        }
        if let Some((a, b)) = self.modeler.marquee {
            let r = egui::Rect::from_two_pos(a, b);
            painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(255, 140, 20, 40));
            painter.rect_stroke(r, 0.0, egui::Stroke::new(1.0_f32, Color32::from_rgb(255, 140, 20)), egui::StrokeKind::Inside);
        }
        // Yön göstergesi.
        self.modeler.orient_hover = view::orientation_widget(&painter, &view, rect.right_top() + egui::vec2(-62.0, 72.0), pointer.filter(|p| rect.contains(*p)), dark);
        if let Some(l) = label {
            if let Some(p) = pointer {
                painter.text(p + egui::vec2(16.0, 16.0), egui::Align2::LEFT_TOP, l, egui::FontId::proportional(13.0), Color32::from_rgb(255, 140, 20));
            }
        }
        let hint = match (&self.modeler.edit, self.modeler.tool) {
            (Some(_), Tool3::Select) => "Tıkla: seç · Sürükle: kutu seçimi · Shift: ekle · Alt+sürükle veya orta tuş: döndür · Sağ tuş: kaydır · Tekerlek: yakınlaştır · Enter: çık",
            (Some(_), _) => "Tutamakları sürükleyin · Tıkla: seç · Boşta sürükle: döndür · Sağ tuş: kaydır · Tekerlek: yakınlaştır · Enter: çık",
            (None, Tool3::Select) => "Tıkla: seç · Cismi sürükle: taşı · Boşta sürükle: döndür · Sağ tuş: kaydır · Tekerlek: imlece yakınlaştır · F: odaklan",
            _ => "Tutamakları sürükleyin · Boşta sürükle: döndür · Sağ tuş: kaydır · Tekerlek: yakınlaştır · Izgara yakalama açıkken adımlı hareket",
        };
        painter.text(rect.left_bottom() + egui::vec2(8.0, -6.0), egui::Align2::LEFT_BOTTOM, hint, egui::FontId::proportional(12.0), ink);
        painter.text(rect.left_top() + egui::vec2(8.0, 6.0), egui::Align2::LEFT_TOP, format!("Çalışma düzlemi: {}", floor_name(self.floor)), egui::FontId::proportional(12.0), ink);
    }
}

/// Çokgen kenarlarından belirgin (açılı) kenar çizgilerini çıkarır.
fn feature_lines(world: &[Poly], threshold_cos: f64, solid: u64, out: &mut Vec<Line>) {
    type Key = (i64, i64, i64);
    let q = |p: P3| -> Key { ((p[0] * 50.0).round() as i64, (p[1] * 50.0).round() as i64, (p[2] * 50.0).round() as i64) };
    let mut map: HashMap<(Key, Key), (P3, P3, Vec<P3>)> = HashMap::new();
    for poly in world {
        let n = csg::cross(csg::sub(poly.pts[1], poly.pts[0]), csg::sub(poly.pts[2], poly.pts[0]));
        let l = csg::len(n);
        if l < 1e-9 {
            continue;
        }
        let n = csg::mul(n, 1.0 / l);
        for i in 0..poly.pts.len() {
            let (a, b) = (poly.pts[i], poly.pts[(i + 1) % poly.pts.len()]);
            let (ka, kb) = (q(a), q(b));
            if ka == kb {
                continue;
            }
            let key = if ka < kb { (ka, kb) } else { (kb, ka) };
            map.entry(key).or_insert_with(|| (a, b, Vec::new())).2.push(n);
        }
    }
    for (a, b, normals) in map.into_values() {
        let n1 = normals[0];
        let worst = normals.iter().skip(1).copied().min_by(|x, y| csg::dot(n1, *x).total_cmp(&csg::dot(n1, *y)));
        match worst {
            None => out.push(Line { a, b, n1, n2: n1, solid }),
            Some(n2) if csg::dot(n1, n2) < threshold_cos => out.push(Line { a, b, n1, n2, solid }),
            _ => {}
        }
    }
}

pub(super) fn unit_field(ui: &mut egui::Ui, unit: crate::project::Unit, label: &str, mm: &mut f64, min: f64) {
    ui.horizontal(|ui| {
        ui.label(label);
        let mut v = unit.from_mm(*mm);
        let max = unit.from_mm(1e6);
        if ui.add(egui::DragValue::new(&mut v).speed(unit.from_mm(5.0)).range(unit.from_mm(min)..=max).suffix(format!(" {}", unit.label()))).changed() {
            *mm = unit.to_mm(v);
        }
    });
}

fn solid_properties(ui: &mut egui::Ui, unit: crate::project::Unit, s: &mut Solid) {
    ui.heading(s.shape.label());
    ui.horizontal(|ui| {
        ui.label("Ad");
        ui.text_edit_singleline(&mut s.name);
    });
    ui.horizontal(|ui| {
        ui.label("Renk");
        egui::color_picker::color_edit_button_srgb(ui, &mut s.color);
        for c in COLORS {
            if ui.add(egui::Button::new("  ").fill(Color32::from_rgb(c[0], c[1], c[2]))).clicked() {
                s.color = c;
            }
        }
    });
    let bevel_fields = |ui: &mut egui::Ui, bevel: &mut f64, segments: &mut u32| {
        ui.separator();
        ui.strong("Pah / yuvarlatma (bevel)");
        unit_field(ui, unit, "Miktar", bevel, 0.0);
        ui.add(egui::Slider::new(segments, 1..=8).text("dilim"));
        ui.label(RichText::new("1 dilim düz pah, fazlası yuvarlatır.").small());
    };
    match &mut s.shape {
        Shape::Box { w, d, h, bevel, segments } => {
            unit_field(ui, unit, "Genişlik (X)", w, 1.0);
            unit_field(ui, unit, "Derinlik (Y)", d, 1.0);
            unit_field(ui, unit, "Yükseklik", h, 1.0);
            bevel_fields(ui, bevel, segments);
        }
        Shape::Cylinder { r, h, sides, bevel, segments } => {
            unit_field(ui, unit, "Yarıçap", r, 1.0);
            unit_field(ui, unit, "Yükseklik", h, 1.0);
            ui.add(egui::Slider::new(sides, 3..=64).text("kenar sayısı"));
            bevel_fields(ui, bevel, segments);
        }
        Shape::Cone { r, r_top, h, sides, bevel, segments } => {
            unit_field(ui, unit, "Alt yarıçap", r, 1.0);
            unit_field(ui, unit, "Üst yarıçap", r_top, 0.0);
            unit_field(ui, unit, "Yükseklik", h, 1.0);
            ui.add(egui::Slider::new(sides, 3..=64).text("kenar sayısı"));
            bevel_fields(ui, bevel, segments);
        }
        Shape::Sphere { r, sides } => {
            unit_field(ui, unit, "Yarıçap", r, 1.0);
            ui.add(egui::Slider::new(sides, 8..=48).text("pürüzsüzlük"));
        }
        Shape::Torus { r, tube, sides } => {
            unit_field(ui, unit, "Halka yarıçapı", r, 10.0);
            unit_field(ui, unit, "Kesit yarıçapı", tube, 1.0);
            ui.add(egui::Slider::new(sides, 8..=64).text("pürüzsüzlük"));
        }
        Shape::Extrude { h, bevel, segments, .. } => {
            unit_field(ui, unit, "Yükseklik", h, 1.0);
            bevel_fields(ui, bevel, segments);
        }
        Shape::Mesh(m) => {
            ui.label(format!("Düzenlenebilir ağ: {} köşe, {} yüz. Köşe/kenar/yüz düzenlemek için Enter.", m.verts.len(), m.faces.len()));
        }
        Shape::Boolean { parts, .. } => {
            ui.label(format!("{} parçadan oluşur. Parça ölçülerini değiştirmek için “Ayır”.", parts.len()));
        }
    }
    ui.separator();
    ui.strong("Konum");
    unit_field(ui, unit, "X", &mut s.pos[0], -1e6);
    // Plandaki gibi Y yukarı yönde artar.
    let mut y = 0.0 - s.pos[1];
    unit_field(ui, unit, "Y", &mut y, -1e6);
    s.pos[1] = -y;
    unit_field(ui, unit, "Z (yükseklik)", &mut s.pos[2], -1e6);
    ui.strong("Döndürme");
    ui.horizontal(|ui| {
        for (i, a) in ["X", "Y", "Z"].iter().enumerate() {
            ui.label(*a);
            ui.add(egui::DragValue::new(&mut s.rot[i]).range(-360.0..=360.0).suffix("°"));
        }
    });
    ui.strong("Ölçek");
    ui.horizontal(|ui| {
        for (i, a) in ["X", "Y", "Z"].iter().enumerate() {
            ui.label(*a);
            let sign = s.scale[i].signum();
            let mut v = s.scale[i].abs();
            if ui.add(egui::DragValue::new(&mut v).speed(0.01).range(0.01..=100.0)).changed() {
                s.scale[i] = sign * v;
            }
        }
    });
    if let Some((lo, hi)) = s.bounds() {
        let t = mesh::triangles(&s.mesh());
        ui.label(format!("Kapladığı: {} × {} × {}", unit.format(hi[0] - lo[0]), unit.format(hi[1] - lo[1]), unit.format(hi[2] - lo[2])));
        ui.label(format!("Hacim: {:.3} m³", mesh::volume(&t).abs() / 1e9));
    }
}

