//! 3B modelleme görünümü: cisim ekleme, seçme, taşı/döndür/ölçekle tutamaçları, görünümler,
//! köşe/kenar/yüz düzenleme, pah, boolean, bölme, dizi ve dışa aktarma.

mod cad;
mod edit;
pub mod keys;
mod view;

use super::icons::{self, Icon};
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
    /// Son çizilen 3B görünüm dikdörtgeni (testler ve işaretçi konumlama için).
    pub view_rect: Option<egui::Rect>,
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
    /// Izgara düzlemleri: [YZ (sol-sağ), XZ (ön-arka), XY (üst-alt/zemin)].
    pub grid_planes: [bool; 3],
    pub pivot_origin: bool,
    fit: bool,
    pub extrude_dist: f64,
    pub inset_amount: f64,
    pub chamfer_dist: f64,
    pub bevel_width: f64,
    pub bevel_segments: usize,
    pub weld_dist: f64,
    pub tool_factor: f64,
    pub tool_iters: usize,
    pub icons_only: bool,
    pub slide_t: f64,
    pub slide_pick: usize,
    pub cut_count: usize,
    pub prop_on: bool,
    pub prop_radius: f64,
    pub prop_w: Vec<f64>,
    pub spin_angle: f64,
    pub spin_steps: usize,
    pub spin_axis: usize,
    pub solid_thick: f64,
    pub edit_delta: P3,
    /// Çizimden yükseltmede çemberin kenar sayısı.
    pub circle_segments: u32,
    /// Yüzü çizgiyle bölme kipi ve ilk tıklanan nokta (cismin yerel koordinatında).
    pub cut_mode: bool,
    pub cut_first: Option<P3>,
    /// Dizi: 0 doğrusal, 1 dairesel.
    pub array_mode: usize,
    pub array_axis: usize,
    /// Dairesel dizi merkezi (kullanıcı koordinatı).
    pub array_center: P3,
    pub array_angle: f64,
    /// Açı her kopya arasındaki adım mı (kapalıysa toplam süpürme açısı).
    pub array_per_step: bool,
    pub array_rotate: bool,
    pub edit_scale: f64,
    pub edit_angle: f64,
    pub import_furniture: bool,
    pub import_roof: bool,
    pub import_doors: bool,
    pub import_current: bool,
    pub camera: Option<Camera>,
    /// Ölçüm aracı: açık mı, mod (0 mesafe, 1 açı), bekleyen noktalar ve tamamlanmış ölçümler.
    pub measure_on: bool,
    pub measure_mode: usize,
    pub measure_pts: Vec<P3>,
    pub measures: Vec<cad::Meas>,
    pub clip: cad::Clip,
    /// Nesne yakalama işareti (taşıma sırasında): hedef nokta ve ad.
    pub snap_marker: Option<(P3, &'static str)>,
    /// Ağırlık hesabı için yoğunluk (kg/m³).
    pub density: f64,
    /// Cisim tanımı -> yerel ağ (boolean hesapları yinelenmesin).
    cache: HashMap<String, Vec<Poly>>,
    scene: Option<Built>,
    texture: Option<(String, egui::TextureHandle)>,
    /// Son çizimin derinlik belleği (gizli çizgi ayıklama için).
    depth: Option<(usize, usize, Vec<f32>)>,
    /// Sürüklenen cisimlerin başlangıç konumları, düzlem yüksekliği ve tutulan nokta.
    drag: Option<(Vec<(u64, P3)>, f64, (f64, f64))>,
    gdrag: Option<(Grab, GSnap)>,
    marquee: Option<(egui::Pos2, egui::Pos2)>,
    orient_hover: Option<StdView>,
    /// Kısayol eşlemesi ve düzenleyici penceresi.
    pub keys: keys::KeyMap,
    pub key_editor: keys::KeyEditor,
}

impl Default for ModelerState {
    fn default() -> Self {
        Self {
            view_rect: None,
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
            grid_planes: [false, false, true],
            measure_on: false,
            measure_mode: 0,
            measure_pts: Vec::new(),
            measures: Vec::new(),
            clip: cad::Clip::default(),
            snap_marker: None,
            density: 2400.0,
            pivot_origin: false,
            fit: false,
            extrude_dist: 300.0,
            inset_amount: 100.0,
            chamfer_dist: 150.0,
            bevel_width: 100.0,
            bevel_segments: 1,
            weld_dist: 1.0,
            tool_factor: 0.5,
            tool_iters: 1,
            icons_only: false,
            slide_t: 0.5,
            slide_pick: 0,
            cut_count: 1,
            prop_on: false,
            prop_radius: 1000.0,
            prop_w: Vec::new(),
            spin_angle: 360.0,
            spin_steps: 16,
            spin_axis: 2,
            solid_thick: 100.0,
            edit_delta: [0.0, 0.0, 500.0],
            circle_segments: 24,
            cut_mode: false,
            cut_first: None,
            array_mode: 0,
            array_axis: 2,
            array_center: [0.0; 3],
            array_angle: 360.0,
            array_per_step: false,
            array_rotate: true,
            edit_scale: 1.5,
            edit_angle: 45.0,
            import_furniture: true,
            import_roof: true,
            import_doors: true,
            import_current: false,
            camera: None,
            cache: HashMap::new(),
            scene: None,
            texture: None,
            depth: None,
            drag: None,
            gdrag: None,
            marquee: None,
            orient_hover: None,
            keys: keys::KeyMap::default(),
            key_editor: keys::KeyEditor::default(),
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

    /// Izgara rengi ve görünürlüğü (2B ve 3B Modelleme ortak, projeyle kaydedilir).
    pub(crate) fn grid_style_ui(&mut self, ui: &mut egui::Ui, compact: bool) {
        let settings = &mut self.project.settings;
        let add = |ui: &mut egui::Ui| {
            ui.strong("Izgara rengi");
            let s = &mut *settings;
            let mut custom = s.grid_color.is_some();
            if ui.checkbox(&mut custom, "Özel renk").changed() {
                s.grid_color = custom.then_some([120, 130, 150]);
            }
            if let Some(c) = &mut s.grid_color {
                ui.color_edit_button_srgb(c);
                ui.horizontal_wrapped(|ui| {
                    for (name, rgb) in [("Gri", [128u8, 134, 146]), ("Mavi", [70, 120, 200]), ("Yeşil", [70, 160, 110]), ("Turuncu", [220, 130, 50]), ("Beyaz", [230, 232, 238]), ("Siyah", [30, 32, 38])] {
                        if ui.small_button(name).clicked() {
                            *c = rgb;
                        }
                    }
                });
            }
            ui.horizontal(|ui| {
                ui.label("Görünürlük");
                ui.add(egui::Slider::new(&mut s.grid_opacity, 0.1..=1.0));
            });
        };
        if compact {
            icons::submenu(ui, Icon::Grid, "", add);
        } else {
            ui.menu_button("Izgara rengi", add);
        }
    }

    /// Tesisat elemanını kamera hedefine, kendi montaj yüksekliğinde cisim olarak ekler.
    pub fn model_add_mep(&mut self, kind: crate::furniture::FurnitureKind) -> Option<u64> {
        self.commit();
        let c = self.modeler.camera.map_or(v3(0.0, 0.0, 0.0), |c| c.target);
        let pos = [self.snap(c.x), self.snap(c.y), self.floor_z()];
        let Some(s) = solid::house::mep_solid(&mut self.project, kind, pos) else {
            self.model_fail("Tesisat elemanı oluşturulamadı.".into());
            return None;
        };
        let id = s.id;
        self.project.solids.push(s);
        self.modeler.selected = vec![id];
        self.model_done(format!("{} eklendi. Taşımak için sürükleyin; Enter ile köşe/kenar/yüz düzenleyin.", kind.label()));
        Some(id)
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
        let count = self.modeler.array_count.clamp(2, 50);
        let step = self.modeler.array_step;
        let circular = self.modeler.array_mode == 1;
        // Dairesel dizi: kullanıcı ekseni -> dünya ekseni (Y ters), merkez Y'si ters.
        let axis = self.modeler.array_axis.min(2);
        let sign = if axis == 1 { -1.0 } else { 1.0 };
        let uc = self.modeler.array_center;
        let center = [uc[0], -uc[1], uc[2]];
        let angle = self.modeler.array_angle;
        let each = if self.modeler.array_per_step {
            angle
        } else if (angle.abs() - 360.0).abs() < 1e-9 || angle.abs() > 360.0 {
            angle.signum() * 360.0 / count as f64
        } else {
            angle / (count - 1) as f64
        };
        let rotate = self.modeler.array_rotate;
        let mut ids = self.modeler.selected.clone();
        for i in 1..count {
            for source in &selected {
                let mut s = if circular { solid::rotated_copy(source, center, axis, sign * each * i as f64, rotate) } else { source.clone() };
                s.id = self.project.new_id();
                s.name = format!("{} ({})", source.name, i + 1);
                if !circular {
                    s.pos = csg::add(s.pos, csg::mul(step, i as f64));
                }
                ids.push(s.id);
                self.project.solids.push(s);
            }
        }
        self.modeler.selected = ids;
        self.model_done(if circular { format!("Dairesel dizi oluşturuldu: {count} adet, {each:.1}° aralıkla.") } else { format!("Dizi oluşturuldu: {count} adet.") });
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
    /// Plandaki evi düzenlenebilir cisimlere çevirir.
    pub fn model_import_house(&mut self) {
        if self.project.floors.iter().all(|f| f.walls.is_empty()) {
            return self.model_fail("Aktarılacak ev yok. Önce 2B planda duvar çizin veya plan oluşturun.".into());
        }
        self.commit();
        let opt = solid::house::ImportOptions {
            furniture: self.modeler.import_furniture,
            roof: self.modeler.import_roof,
            doors_windows: self.modeler.import_doors,
            only_floor: self.modeler.import_current.then_some(self.floor),
        };
        let mut list = solid::house::house_solids(&mut self.project, &opt);
        self.project.solids.retain(|s| !s.name.starts_with(solid::house::PREFIX));
        let n = list.len();
        self.project.solids.append(&mut list);
        self.modeler.show_house = false;
        self.modeler.selected.clear();
        self.model_exit_edit();
        self.modeler.fit = true;
        self.model_done(format!("Ev {n} cisim olarak aktarıldı. Seçip taşıyabilir, Enter ile köşe/kenar/yüz düzenleyebilir, boolean uygulayabilirsiniz."));
    }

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
                    let seg = self.modeler.circle_segments.clamp(8, 96) as f64;
                    Some((0..seg as usize).map(|i| i as f64 / seg * std::f64::consts::TAU).map(|a| pt(c.x + r * a.cos(), c.y + r * a.sin())).collect())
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
        self.status = match crate::platform::write(path, text.as_bytes()) {
            Ok(()) => format!("Dışa aktarıldı: {}", path.display()),
            Err(e) => format!("Dışa aktarılamadı: {e}"),
        };
        self.modeler.message = self.status.clone();
    }

    fn model_export_dialog(&mut self, ext: &str) {
        let name = format!("{}_model.{ext}", safe_name(&self.project.name));
        if let Some(p) = crate::platform::save_dialog(&ext.to_uppercase(), &[ext], name) {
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
                for (icon, label, cmd, shape) in [
                    (Icon::MBox, "Kutu", keys::Cmd::AddBox, Shape::Box { w: 1000.0, d: 1000.0, h: 1000.0, bevel: 0.0, segments: 1 }),
                    (Icon::MCylinder, "Silindir", keys::Cmd::AddCylinder, Shape::Cylinder { r: 500.0, h: 1000.0, sides: 32, bevel: 0.0, segments: 1 }),
                    (Icon::MCone, "Koni", keys::Cmd::AddCone, Shape::Cone { r: 500.0, r_top: 0.0, h: 1000.0, sides: 32, bevel: 0.0, segments: 1 }),
                    (Icon::MSphere, "Küre", keys::Cmd::AddSphere, Shape::Sphere { r: 500.0, sides: 32 }),
                    (Icon::MRing, "Halka", keys::Cmd::AddTorus, Shape::Torus { r: 500.0, tube: 120.0, sides: 32 }),
                ] {
                    if self.tip(icons::button(ui, icon, label, "", false), cmd).clicked() {
                        self.model_add(shape);
                    }
                }
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| self.preview_controls(ui));
            ui.add_space(4.0);
            self.cad_panel(ui);
            ui.add_space(4.0);
            egui::CollapsingHeader::new("Tesisat elemanı ekle").id_salt("mep_add").default_open(false).show(ui, |ui| {
                ui.label(RichText::new("Elektrik, su, klima ve doğalgaz elemanı düzenlenebilir cisim olarak eklenir; gerçek yüksekliğinde durur.").small());
                for cat in crate::mep::CATEGORIES {
                    ui.strong(cat);
                    ui.horizontal_wrapped(|ui| {
                        for k in crate::mep::KINDS.into_iter().filter(|k| k.category() == cat) {
                            if ui.button(k.label()).clicked() {
                                self.model_add_mep(k);
                            }
                        }
                    });
                }
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if self.tip(icons::button(ui, Icon::MRaise, "Çizimden yükselt", "", false), keys::Cmd::ExtrudePlan).clicked() {
                    self.model_extrude();
                }
                self.length(ui, "Yükseklik", |a| &mut a.modeler.extrude_height, 10.0);
            });
            ui.horizontal(|ui| {
                ui.label("Çember kenar sayısı");
                ui.add(egui::DragValue::new(&mut self.modeler.circle_segments).range(8..=96));
            })
            .response
            .on_hover_text("Çizimden yükseltirken çemberin kaç kenarlı çizileceği; azaltmak yüz sayısını düşürür.");
            ui.separator();
            ui.strong("Evi modele aktar");
            ui.label(RichText::new("Duvar, döşeme, kapı/pencere, mobilya ve çatı ayrı cisimler olur; hepsi düzenlenebilir.").small());
            ui.checkbox(&mut self.modeler.import_doors, "Kapı ve pencere");
            ui.checkbox(&mut self.modeler.import_furniture, "Mobilya");
            ui.checkbox(&mut self.modeler.import_roof, "Çatı");
            ui.checkbox(&mut self.modeler.import_current, "Yalnız bu kat");
            if self.tip(icons::button(ui, Icon::MHouse, "Evi 3B modelleme cismine çevir", "", false), keys::Cmd::ImportHouse).clicked() {
                self.model_import_house();
            }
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
                if self.tip(icons::button(ui, Icon::MStl, "STL kaydet…", "", false), keys::Cmd::ExportStl).clicked() {
                    self.model_export_dialog("stl");
                }
                if self.tip(icons::button(ui, Icon::MStl, "OBJ kaydet…", "", false), keys::Cmd::ExportObj).clicked() {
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
        if self.modeler.cut_mode {
            self.modeler.cut_mode = false;
            self.modeler.cut_first = None;
            return;
        }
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
        let mut only = self.modeler.icons_only;
        ui.toggle_value(&mut only, "Yalnız ikon").on_hover_text("Açıksa düğme yazıları gizlenir; ipuçları fare üzerine gelince görünür.");
        self.modeler.icons_only = only;
        icons::set_compact(ui.ctx(), only);
        self.model_right_inner(ui);
        icons::set_compact(ui.ctx(), false);
    }

    fn model_right_inner(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            if !self.modeler.message.is_empty() {
                ui.label(RichText::new(&self.modeler.message).small().color(Color32::from_rgb(200, 120, 30)));
                ui.separator();
            }
            if self.modeler.edit.is_some() {
                self.edit_panel(ui);
                return;
            }
            let unit = self.unit();
            let ids = self.modeler.selected.clone();
            let Some(first) = ids.first().copied() else {
                ui.label(RichText::new("＋").heading()).on_hover_text("Bir cisim ekleyin veya görünümde tıklayarak seçin.");
                return;
            };
            if ids.len() == 1 {
                if let Some(s) = self.project.solids.iter_mut().find(|s| s.id == first) {
                    solid_properties(ui, unit, s);
                }
                self.solid_material_panel(ui, first);
            } else {
                ui.label(RichText::new(format!("×{}", ids.len())).strong()).on_hover_text("Birden çok cisim seçili");
            }
            ui.separator();
            group(ui, "İşlemler", true, |ui| {
            ui.vertical(|ui| {
                if self.tip(icons::button(ui, Icon::Duplicate, "Kopyala", "", false), keys::Cmd::Duplicate).clicked() {
                    self.model_duplicate();
                }
                if self.tip(icons::button(ui, Icon::Delete, "Sil", "", false), keys::Cmd::Delete).clicked() {
                    self.model_delete();
                }
                for (axis, label, cmd) in [(0, "Aynala X", keys::Cmd::MirrorX), (1, "Aynala Y", keys::Cmd::MirrorY), (2, "Aynala Z", keys::Cmd::MirrorZ)] {
                    if self.tip(icons::button(ui, Icon::MMirror, label, "", false), cmd).clicked() {
                        self.model_mirror(axis);
                    }
                }
            });
            if self.tip(icons::button_en(ui, Icon::MEdit, "Ağı düzenle: köşe / kenar / yüz (Enter)", "", false, ids.len() == 1), keys::Cmd::EditToggle).clicked() {
                self.model_enter_edit();
            }
            });
            group(ui, "Konumlandır ve hizala", true, |ui| {
            ui.vertical(|ui| {
                if self.tip(icons::button(ui, Icon::MDrop, "Zemine oturt", "", false), keys::Cmd::Drop).clicked() {
                    self.model_drop();
                }
                if self.tip(icons::button(ui, Icon::MCenter, "Merkeze al (X,Y)", "", false), keys::Cmd::Center).clicked() {
                    self.model_center();
                }
                if self.tip(icons::button(ui, Icon::MIsolate, "Yalnız bunu göster", "", false), keys::Cmd::Isolate).clicked() {
                    self.model_isolate();
                }
                if self.tip(icons::button(ui, Icon::MShowAll, "Hepsini göster", "", false), keys::Cmd::ShowAll).clicked() {
                    for s in &mut self.project.solids {
                        s.visible = true;
                    }
                }
            });
            if ids.len() >= 2 {
                lbl(ui, RichText::new("Hizala (ilk seçilene göre) · Min / Orta / Maks").small());
                for (axis, name) in [(0usize, "X"), (1, "Y"), (2, "Z")] {
                    ui.horizontal(|ui| {
                        ui.label(name);
                        for (mode, label) in [(0u8, "Min"), (1, "Orta"), (2, "Maks")] {
                            let ac = [[keys::Cmd::AlignXMin, keys::Cmd::AlignXMid, keys::Cmd::AlignXMax], [keys::Cmd::AlignYMin, keys::Cmd::AlignYMid, keys::Cmd::AlignYMax], [keys::Cmd::AlignZMin, keys::Cmd::AlignZMid, keys::Cmd::AlignZMax]][axis][mode as usize];
                            let r = ui.small_button(pick(ui, match mode { 0 => "−", 1 => "•", _ => "+" }, label));
                            if self.tip(r, ac).clicked() {
                                self.model_align(axis, mode);
                            }
                        }
                        let dc = [keys::Cmd::DistributeX, keys::Cmd::DistributeY, keys::Cmd::DistributeZ][axis];
                        if ids.len() >= 3 && self.tip(ui.small_button(pick(ui, "≡", "Eşit dağıt")), dc).clicked() {
                            self.model_distribute(axis);
                        }
                    });
                }
            }
            });
            group(ui, "Boolean", true, |ui| {
            lbl(ui, RichText::new("En az iki cisim seçin. “Çıkar” ilk seçilenden diğerlerini çıkarır.").small());
            ui.vertical(|ui| {
                for op in BoolOp::ALL {
                    let bc = match op { BoolOp::Union => keys::Cmd::BoolUnion, BoolOp::Difference => keys::Cmd::BoolSubtract, BoolOp::Intersection => keys::Cmd::BoolIntersect };
                    if self.tip(icons::button_en(ui, bool_icon(op), op.label(), "", false, ids.len() >= 2), bc).clicked() {
                        self.model_boolean(op);
                    }
                }
                let separable = self.selected_solids().first().is_some_and(|s| matches!(s.shape, Shape::Boolean { .. }));
                if self.tip(icons::button_en(ui, Icon::MSeparate, "Ayır", "", false, separable), keys::Cmd::BoolSeparate).clicked() {
                    self.model_separate();
                }
            });
            });
            group(ui, "Parçalara böl", false, |ui| {
            ui.horizontal(|ui| {
                lbl(ui, "Eksen");
                for (i, a) in ["X", "Y", "Z"].iter().enumerate() {
                    ui.selectable_value(&mut self.modeler.split_axis, i, *a);
                }
                { let c = icons::compact(ui); let d = egui::DragValue::new(&mut self.modeler.split_count).range(2..=20); ui.add(if c { d.prefix("n ") } else { d.suffix(" parça") }); }
            });
            self.length(ui, "Aradaki boşluk", |a| &mut a.modeler.split_gap, 0.0);
            if self.tip(icons::button(ui, Icon::MSplit, "Böl", "", false), keys::Cmd::Split).clicked() {
                self.model_split();
            }
            });
            group(ui, "Dizi (çoğaltarak sırala)", false, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.modeler.array_mode, 0, pick(ui, "—", "Doğrusal")).on_hover_text("Doğrusal");
                ui.selectable_value(&mut self.modeler.array_mode, 1, pick(ui, "◯", "Dairesel / açılı")).on_hover_text("Dairesel / açılı");
            });
            { let c = icons::compact(ui); let d = egui::DragValue::new(&mut self.modeler.array_count).range(2..=50); ui.add(if c { d.prefix("n ") } else { d.suffix(" adet") }); }
            if self.modeler.array_mode == 0 {
                ui.horizontal(|ui| {
                    for (i, a) in ["ΔX", "ΔY", "ΔZ"].iter().enumerate() {
                        unit_field(ui, unit, a, &mut self.modeler.array_step[i], -1e6);
                    }
                });
            } else {
                ui.horizontal(|ui| {
                    lbl(ui, "Dönme ekseni");
                    for (i, a) in ["X", "Y", "Z"].iter().enumerate() {
                        ui.selectable_value(&mut self.modeler.array_axis, i, *a);
                    }
                });
                ui.horizontal(|ui| {
                    lbl(ui, "Açı");
                    ui.add(egui::DragValue::new(&mut self.modeler.array_angle).range(-3600.0..=3600.0).suffix("°"));
                    chk(ui, &mut self.modeler.array_per_step, "her kopya arası");
                });
                                ui.horizontal(|ui| {
                    for (i, a) in ["Mx", "My", "Mz"].iter().enumerate() {
                        unit_field(ui, unit, a, &mut self.modeler.array_center[i], -1e6);
                    }
                });
                ui.horizontal(|ui| {
                    if ui.small_button(pick(ui, "0", "Merkez: orijin")).on_hover_text("Merkez: orijin").clicked() {
                        self.modeler.array_center = [0.0; 3];
                    }
                    if ui.small_button(pick(ui, "▣", "Merkez: seçim")).on_hover_text("Merkez: seçim").clicked() {
                        let sel = self.selected_solids();
                        let bs: Vec<_> = sel.iter().filter_map(|s| s.bounds()).collect();
                        if !bs.is_empty() {
                            let lo = bs.iter().fold([f64::MAX; 3], |a, b| [a[0].min(b.0[0]), a[1].min(b.0[1]), a[2].min(b.0[2])]);
                            let hi = bs.iter().fold([f64::MIN; 3], |a, b| [a[0].max(b.1[0]), a[1].max(b.1[1]), a[2].max(b.1[2])]);
                            let c = csg::mul(csg::add(lo, hi), 0.5);
                            self.modeler.array_center = [c[0], -c[1], c[2]];
                        }
                    }
                });
                chk(ui, &mut self.modeler.array_rotate, "Kopyalar da dönsün");
            }
            if self.tip(icons::button(ui, Icon::MArray, "Dizi oluştur", "", false), keys::Cmd::Array).clicked() {
                self.model_array();
            }
            });
        });
    }

    /// Sahne: zemin ızgarası (veya ev) ve cisimler; seçililer turuncu.
    fn model_scene(&mut self) -> bool {
        let key = format!(
            "{}|{:?}|{}|{}|{}|{}|{}|{}|{:?}",
            serde_json::to_string(&self.project.solids).unwrap_or_default(),
            self.modeler.selected,
            self.modeler.show_house,
            self.dark,
            self.revision,
            self.floor,
            self.modeler.wire,
            self.modeler.edges_on,
            (self.modeler.clip.on, self.modeler.clip.axis, self.modeler.clip.pos.to_bits(), self.modeler.clip.flip)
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
            // Zemin çok büyüktür; ızgara çizgileri her karede kameraya göre çizilir (sonsuz ızgara).
            const EXT: f64 = 2_000_000.0;
            s.floor_polygon(&[pt(-EXT, -EXT), pt(EXT, -EXT), pt(EXT, EXT), pt(-EXT, EXT)], z - 8.0, ground);
            let _ = line;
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
            let fins = s.poly_finishes();
            let world = s.transform(local);
            let clip = self.modeler.clip;
            for (k, poly) in world.iter().enumerate() {
                let Some(poly) = cad::clip_poly(poly, &clip) else { continue };
                let poly = &poly;
                let color = if selected { [((poly.color[0] as u32 + 255 * 2) / 3) as u8, ((poly.color[1] as u32 + 150 * 2) / 3) as u8, ((poly.color[2] as u32 + 30 * 2) / 3) as u8] } else { poly.color };
                let pts: Vec<V3> = poly.pts.iter().map(|p| v3(p[0], p[1], p[2])).collect();
                for i in 1..pts.len() - 1 {
                    tris.push([pts[0], pts[i], pts[i + 1]]);
                }
                if !wire {
                    match fins.get(k).copied().flatten() {
                        Some(f) => scene.polygon_finished(&pts, &f, &self.project, true),
                        None => scene.polygon(&pts, color, 255),
                    }
                }
            }
            if clip.on && mesh::is_closed(&mesh::triangles(&world)) {
                for q in cad::section_caps(&world, &clip) {
                    let pts: Vec<V3> = q.iter().map(|p| v3(p[0], p[1], p[2])).collect();
                    for i in 1..pts.len() - 1 {
                        tris.push([pts[0], pts[i], pts[i + 1]]);
                    }
                    if !wire {
                        scene.polygon(&pts, if self.dark { [176, 110, 100] } else { [222, 128, 112] }, 255);
                    }
                }
            }
            if self.modeler.edges_on || wire {
                let cut: Vec<Poly> = world.iter().filter_map(|p| cad::clip_poly(p, &clip)).collect();
                feature_lines(&cut, threshold, s.id, &mut lines);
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

    fn model_toolbar(&mut self, ui: &mut egui::Ui, cam: &mut Camera) {
        // Dar pencerede düğme metinleri satır kırıp sıkışmasın.
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        // Simgeler ekran genişliğine göre tek ya da iki şeride dizilir.
        ui.horizontal_wrapped(|ui| {
            for t in Tool3::ALL {
                let cmd = match t {
                    Tool3::Select => keys::Cmd::ToolSelect,
                    Tool3::Move => keys::Cmd::ToolMove,
                    Tool3::Rotate => keys::Cmd::ToolRotate,
                    Tool3::Scale => keys::Cmd::ToolScale,
                };
                if self.tip(icons::button(ui, tool3_icon(t), "", "", self.modeler.tool == t), cmd).clicked() {
                    self.modeler.tool = t;
                }
            }
            ui.separator();
            let editing = self.modeler.edit.is_some();
            if self.tip(icons::button(ui, Icon::MEdit, "", "", editing), keys::Cmd::EditToggle).clicked() {
                self.model_toggle_edit();
            }
            if editing {
                let current = self.modeler.edit.as_ref().map(|e| e.sub);
                for s in Sub::ALL {
                    if self.tip(icons::button(ui, sub_icon(s), "", "", current == Some(s)), match s { Sub::Vert => keys::Cmd::SubVert, Sub::Edge => keys::Cmd::SubEdge, Sub::Face => keys::Cmd::SubFace }).clicked() {
                        self.edit_set_sub(s);
                    }
                }
            } else {
                let r = ui.selectable_label(self.modeler.pivot_origin, "Köken");
                if r.clicked() {
                    self.modeler.pivot_origin = !self.modeler.pivot_origin;
                }
                self.tip(r, keys::Cmd::PivotOrigin);
            }
            ui.separator();
            let current = StdView::of(cam).or(if cam.ortho { None } else { Some(StdView::Persp) });
            for v in StdView::ALL {
                let vc = match v { StdView::Persp => keys::Cmd::ViewPersp, StdView::Front => keys::Cmd::ViewFront, StdView::Back => keys::Cmd::ViewBack, StdView::Left => keys::Cmd::ViewLeft, StdView::Right => keys::Cmd::ViewRight, StdView::Top => keys::Cmd::ViewTop, StdView::Bottom => keys::Cmd::ViewBottom };
                if self.tip(icons::button(ui, view_icon(v), "", "", current == Some(v)), vc).clicked() {
                    v.apply(cam);
                }
            }
            if self.tip(icons::button(ui, Icon::MOrtho, "", "", cam.ortho), keys::Cmd::ToggleOrtho).clicked() {
                cam.ortho = !cam.ortho;
            }
            if self.tip(icons::button(ui, Icon::MZoomOut, "", "", false), keys::Cmd::ZoomOut).clicked() {
                cam.dist = (cam.dist * 1.25).clamp(min_dist(cam.ortho), 300_000.0);
            }
            if self.tip(icons::button(ui, Icon::MZoomIn, "", "", false), keys::Cmd::ZoomIn).clicked() {
                cam.dist = (cam.dist / 1.25).clamp(min_dist(cam.ortho), 300_000.0);
            }
            if self.tip(icons::button(ui, Icon::Fit, "", "", false), keys::Cmd::FitAll).clicked() {
                *cam = self.fit_camera(*cam, false);
            }
            if self.tip(icons::button_en(ui, Icon::MFocus, "", "", false, !self.modeler.selected.is_empty()), keys::Cmd::FocusSelection).clicked() {
                *cam = self.fit_camera(*cam, true);
            }
            ui.separator();
            if self.tip(icons::button(ui, Icon::MShaded, "", "", !self.modeler.wire), keys::Cmd::ShadedMode).clicked() {
                self.modeler.wire = false;
            }
            if self.tip(icons::button(ui, Icon::MWire, "", "", self.modeler.wire), keys::Cmd::WireMode).clicked() {
                self.modeler.wire = true;
            }
            if self.tip(icons::button(ui, Icon::MEdges, "", "", self.modeler.edges_on), keys::Cmd::EdgesToggle).clicked() {
                self.modeler.edges_on = !self.modeler.edges_on;
            }
            for (i, (name, tip)) in [("YZ", "Sol-sağ ızgarası (X eksenine dik düzlem)"), ("XZ", "Ön-arka ızgarası (Y eksenine dik düzlem)"), ("XY", "Üst-alt (zemin) ızgarası (Z eksenine dik düzlem)")].into_iter().enumerate() {
                let on = self.modeler.grid_planes[i];
                if ui.selectable_label(on, name).on_hover_text(format!("Izgara {name}: {tip}")).clicked() {
                    self.modeler.grid_planes[i] = !on;
                }
            }
            self.grid_style_ui(ui, true);
            if icons::button(ui, Icon::Dimension, "", "", self.modeler.measure_on).on_hover_text("Ölçüm aracı: köşe/orta noktaya tıklayarak mesafe ve açı ölç (sol panel: Ölçüm, kesit ve bilgi)").clicked() {
                self.modeler.measure_on = !self.modeler.measure_on;
                self.modeler.measure_pts.clear();
            }
            if self.tip(icons::button(ui, Icon::MAxes, "", "", self.modeler.axes_on), keys::Cmd::AxesToggle).clicked() {
                self.modeler.axes_on = !self.modeler.axes_on;
            }
            ui.separator();
            if self.tip(icons::button(ui, Icon::Help, "", "", self.modeler.key_editor.open), keys::Cmd::ShortcutEditor).clicked() {
                self.modeler.key_editor.open = !self.modeler.key_editor.open;
            }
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
        let snap = if self.modeler.edit.is_some() {
            let Some((original, affected)) = self.edit_snapshot() else { return };
            GSnap::Verts { original, affected }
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
        self.model_shortcuts(ui, &mut cam);
        self.key_editor_window(ui.ctx());
        self.model_toolbar(ui, &mut cam);
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let rect = response.rect;
        self.model_scene();
        self.modeler.view_rect = Some(rect);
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
            if let Some(p) = press.filter(|_| !alt && !self.modeler.measure_on) {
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
            if let Some(mut x) = response.interact_pointer_pos().and_then(|p| view::grab_xform(&view, &grab, p, snap_step)) {
                self.modeler.snap_marker = None;
                if let (Xform::Move(d), GSnap::Objects(list), true) = (&mut x, &snap, self.project.settings.object_snap && !alt) {
                    let len = csg::len(*d);
                    let axis = (len > 1e-6).then(|| csg::mul(*d, 1.0 / len)).filter(|u| u.iter().filter(|c| c.abs() > 1e-6).count() == 1);
                    let shifts: Vec<(u64, P3)> = list.iter().filter_map(|(id, pos0, _, _)| self.project.solids.iter().find(|s| s.id == *id).map(|s| (*id, csg::sub(csg::add(*pos0, *d), s.pos)))).collect();
                    if let Some((adj, target, label)) = self.cad_object_snap(&view, &shifts, axis.is_none(), axis) {
                        *d = csg::add(*d, adj);
                        self.modeler.snap_marker = Some((target, label));
                    }
                }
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
                let (mut dx, mut dy) = (self.snap(now.0 - from.0), self.snap(now.1 - from.1));
                self.modeler.snap_marker = None;
                if self.project.settings.object_snap && !alt {
                    let shifts: Vec<(u64, P3)> = start
                        .iter()
                        .filter_map(|(id, pos)| self.project.solids.iter().find(|s| s.id == *id).map(|s| (*id, [pos[0] + dx - s.pos[0], pos[1] + dy - s.pos[1], 0.0])))
                        .collect();
                    if let Some((adj, target, label)) = self.cad_object_snap(&view, &shifts, true, None) {
                        dx += adj[0];
                        dy += adj[1];
                        self.modeler.snap_marker = Some((target, label));
                    }
                }
                for (id, pos) in start {
                    if let Some(s) = self.project.solids.iter_mut().find(|s| s.id == id) {
                        s.pos = [pos[0] + dx, pos[1] + dy, pos[2]];
                    }
                }
            }
            if response.drag_stopped() {
                self.modeler.drag = None;
                self.modeler.snap_marker = None;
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
            let scroll = ui.input(|i| i.smooth_scroll_delta.y) as f64 - 400.0 * (ui.input(|i| i.zoom_delta()) as f64).ln();
            if scroll != 0.0 {
                // İmlecin altındaki nokta yerinde kalacak şekilde yakınlaştır.
                let view_now = View { cam, rect };
                let anchor = pointer.and_then(|p| {
                    let (o, dir) = view_now.ray(p);
                    let f = view_now.fwd();
                    let t = csg::dot(csg::sub(view_now.target(), o), f) / csg::dot(dir, f);
                    Some((p, csg::add(o, csg::mul(dir, t))))
                });
                cam.dist = (cam.dist * (-scroll * 0.002).exp()).clamp(min_dist(cam.ortho), 300_000.0);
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

        // Sağ tık menüsü: altındaki cismi seçer, sonra bütün komutları listeler.
        if response.secondary_clicked() && self.modeler.edit.is_none() {
            if let Some(p) = response.interact_pointer_pos() {
                if let Some((id, _)) = pick(&self.modeler, &view, p) {
                    if !self.modeler.selected.contains(&id) {
                        self.modeler.selected = vec![id];
                    }
                }
            }
        }
        let mut menu_cam = cam;
        let mut acted = false;
        response.context_menu(|ui| acted = self.modeler_context_menu(ui, &mut menu_cam));
        if acted {
            cam = menu_cam;
            self.modeler.camera = Some(cam);
            view.cam = cam;
        }

        // Tıklama: yön göstergesi, tutamak, sonra seçim.
        if response.clicked() {
            let p = response.interact_pointer_pos();
            if let (Some(v), true) = (self.modeler.orient_hover, p.is_some()) {
                let mut c = cam;
                v.apply(&mut c);
                self.modeler.camera = Some(c);
            } else if hover_handle.is_none() {
                if let Some(p) = p {
                    if self.modeler.measure_on {
                        self.cad_measure_click(&view, p);
                    } else if self.modeler.edit.is_some() && self.modeler.cut_mode {
                        self.edit_cut_click(&view, p);
                    } else if self.modeler.edit.is_some() {
                        self.edit_click(&view, p, multi, alt, modifiers.command);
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
            let tex_key = format!("{}/{w}x{h}/{:.4}/{:.4}/{:.1}/{:.0}/{:.0}/{:.0}/{}/{:?}", b.key, cam.yaw, cam.pitch, cam.dist, cam.target.x, cam.target.y, cam.target.z, cam.ortho, self.realistic);
            if w > 16 && h > 16 && self.modeler.texture.as_ref().is_none_or(|t| t.0 != tex_key) {
                b.scene.dark_sky = dark;
                let img = if self.realistic.on { crate::preview::render(&b.scene, &cam, w, h, &self.realistic, &mut self.preview_cache) } else { render(&b.scene, &cam, w, h) };
                let color = egui::ColorImage::from_rgba_unmultiplied([img.width, img.height], &img.rgba);
                self.modeler.depth = Some((img.width, img.height, img.depth));
                self.modeler.texture = Some((tex_key, ui.ctx().load_texture("modeler", color, egui::TextureOptions::LINEAR)));
            }
        }
        if let Some((_, tex)) = &self.modeler.texture {
            painter.image(tex.id(), rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        }
        let painter = painter.with_clip_rect(rect);
        let ink = if dark { Color32::from_rgb(210, 216, 228) } else { Color32::from_rgb(30, 34, 44) };

        if self.modeler.drag.is_none() && self.modeler.gdrag.is_none() {
            self.modeler.snap_marker = None;
        }
        self.cad_overlay(&painter, &view, pointer);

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
            let depth = self.modeler.depth.as_ref();
            let tol = |d: f64| if view.cam.ortho { 0.006 * view.cam.dist / crate::renderer_3d::ORTHO_DEPTH } else { d * 0.006 };
            // `slope`: zemine yakın (ızgara) için derinlik eğimi kadar ek hoşgörü; ufuk çizgisine yakın
            // ve düşük çözünürlükte (sürüklerken) komşu piksel çok daha yakın görünür, ızgarayı silerdi.
            let visible_slope = |w: P3, slope: bool| -> bool {
                let Some((px, _)) = view.project(w) else { return false };
                let Some((dw, dh, buf)) = depth else { return true };
                let (x, y) = ((px.x - rect.min.x) / rect.width() * *dw as f32, (px.y - rect.min.y) / rect.height() * *dh as f32);
                if x < 0.0 || y < 0.0 || x >= *dw as f32 || y >= *dh as f32 {
                    return false;
                }
                let (xi, yi) = (x as usize, y as usize);
                // Çevredeki en yakın değeri kullan: ince çizgiler yüzey kenarında kalır.
                let mut best = 0.0f32;
                let mut least = f32::MAX;
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let (xx, yy) = ((xi as i32 + dx).clamp(0, *dw as i32 - 1) as usize, (yi as i32 + dy).clamp(0, *dh as i32 - 1) as usize);
                        best = best.max(buf[yy * dw + xx]);
                        least = least.min(buf[yy * dw + xx]);
                    }
                }
                let mine = view.render_depth(w);
                let own = best as f64;
                let extra = if slope { (best - least) as f64 } else { 0.0 };
                mine + tol(own) + extra >= own
            };
            let visible_at = |w: P3| visible_slope(w, false);
            let grid_visible = |w: P3| visible_slope(w, true);
            if !self.modeler.show_house {
                let fwd = view.fwd();
                for normal in 0..3 {
                    // Eksene hizalı dikgen görünümde bakılan düzlemin ızgarası kendiliğinden görünür.
                    let facing = view.cam.ortho && fwd[normal].abs() > 0.99;
                    if self.modeler.grid_planes[normal] || facing {
                        let at = if normal == 2 { self.floor_z() } else { 0.0 };
                        draw_infinite_grid(&painter, &view, normal, at, self.dark, self.project.settings.grid_color, self.project.settings.grid_opacity, &grid_visible);
                    }
                }
            }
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
                let stroke = egui::Stroke::new(if selected { 1.6_f32 } else { 1.1 }, color);
                if wire {
                    painter.line_segment([a, c], stroke);
                    continue;
                }
                // Gizli çizgi ayıklama: çizgiyi parçalara bölüp görünenleri çiz.
                let steps = (((c - a).length() / 14.0).ceil() as usize).clamp(1, 24);
                let at = |t: f64| csg::add(l.a, csg::mul(csg::sub(l.b, l.a), t));
                let mut run: Option<usize> = None;
                for k in 0..=steps {
                    let vis = k < steps && visible_at(at((k as f64 + 0.5) / steps as f64));
                    match (vis, run) {
                        (true, None) => run = Some(k),
                        (false, Some(s)) => {
                            let (p0, p1) = (a + (c - a) * (s as f32 / steps as f32), a + (c - a) * (k as f32 / steps as f32));
                            painter.line_segment([p0, p1], stroke);
                            run = None;
                        }
                        _ => {}
                    }
                }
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
    let compact = icons::compact(ui);
    ui.horizontal(|ui| {
        // Yalnız simge kipinde uzun etiketler araç ipucuna gider; kısa (ΔX, X…) etiketler kalır.
        if !compact || label.chars().count() <= 3 {
            ui.label(label);
        }
        let mut v = unit.from_mm(*mm);
        let max = unit.from_mm(1e6);
        let mut r = ui.add(egui::DragValue::new(&mut v).speed(unit.from_mm(5.0)).range(unit.from_mm(min)..=max).suffix(format!(" {}", unit.label())));
        if compact && label.chars().count() > 3 {
            r = r.on_hover_text(label);
        }
        if r.changed() {
            *mm = unit.to_mm(v);
        }
    });
}

impl EvApp {
    /// Tüm cismin rengi/dokusu (yüzün kendi malzemesi yoksa bu görünür).
    fn solid_material_panel(&mut self, ui: &mut egui::Ui, id: u64) {
        let Some(s) = self.project.solids.iter().find(|s| s.id == id) else { return };
        let own = s.finish;
        let shown = own.unwrap_or_else(|| crate::finish::Finish::new(s.color, crate::finish::Tex::Plain));
        let mut change = None;
        group(ui, "Malzeme / doku (tüm cisim)", false, |ui| {
            change = self.look_editor(ui, "solid_look", shown, own.is_some());
        });
        if let Some(change) = change {
            self.commit();
            if let Some(s) = self.project.solids.iter_mut().find(|s| s.id == id) {
                s.finish = change;
            }
            self.commit();
        }
    }
}

/// Sağ paneldeki katlanabilir araç grubu; açık/kapalı durumu hatırlanır.
/// Yalnız simge kipinde etiket gösterilmez (açıklama ilgili denetimin araç ipucundadır).
pub(super) fn lbl(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>) {
    if !icons::compact(ui) {
        ui.label(text);
    }
}

/// Bölüm başlığı (yalnız simge kipinde gizli).
pub(super) fn head(ui: &mut egui::Ui, text: &str) {
    if !icons::compact(ui) {
        ui.strong(text);
    }
}

/// Yalnız simge kipinde kısa, değilse uzun yazı.
pub(super) fn pick<'a>(ui: &egui::Ui, short: &'a str, long: &'a str) -> &'a str {
    if icons::compact(ui) { short } else { long }
}

/// Yalnız simge kipinde onay kutusu etiketsizdir; etiket araç ipucuna gider.
pub(super) fn chk(ui: &mut egui::Ui, value: &mut bool, text: &str) -> egui::Response {
    if icons::compact(ui) {
        ui.checkbox(value, "").on_hover_text(text)
    } else {
        ui.checkbox(value, text)
    }
}

/// Düğme: yalnız simge kipinde simge, değilse simge + yazı; tıklandı mı döner.
pub(super) fn ibtn(ui: &mut egui::Ui, icon: Icon, tip: &str, enabled: bool) -> bool {
    let short = tip.split([':', '(']).next().unwrap_or(tip).trim();
    icons::button_en(ui, icon, short, "", false, enabled).on_hover_text(tip).clicked()
}

fn group_icon(title: &str) -> Icon {
    match title {
        "İşlemler" | "Seçilen öğe işlemleri" => Icon::MEdit,
        "Konumlandır ve hizala" => Icon::MCenter,
        "Boolean" => Icon::MUnion,
        "Parçalara böl" => Icon::MSplit,
        "Dizi (çoğaltarak sırala)" => Icon::MArray,
        "Orantılı düzenleme" => Icon::MFocus,
        "Ağ araçları" | "Yüz araçları" | "Köşe araçları" => Icon::MEdit,
        "Spin (döndürerek yüzey)" => Icon::Rotate,
        t if t.starts_with("Multires") => Icon::MSubdivide,
        "Cisim değiştiricileri" => Icon::MMirror,
        "Seçimi dönüştür (sayısal)" => Icon::MMove,
        t if t.contains("alzeme") => Icon::MShaded,
        "Boyutlar" | "Konum / döndürme / ölçek" => Icon::Ruler,
        _ => Icon::Info,
    }
}

pub(super) fn group<R>(ui: &mut egui::Ui, title: &str, open: bool, add: impl FnOnce(&mut egui::Ui) -> R) {
    if icons::compact(ui) {
        // Başlık yerine simge: tıklayınca bölüm açılır/kapanır.
        let id = egui::Id::new(("mgroup_c", title));
        let mut is_open = ui.data_mut(|d| *d.get_persisted_mut_or_insert_with(id, || open));
        ui.separator();
        if icons::button(ui, group_icon(title), "", "", is_open).on_hover_text(title).clicked() {
            is_open = !is_open;
            ui.data_mut(|d| d.insert_persisted(id, is_open));
        }
        if is_open {
            add(ui);
        }
        return;
    }
    egui::CollapsingHeader::new(RichText::new(title).strong()).id_salt(("mgroup", title)).default_open(open).show(ui, add);
}

fn solid_properties(ui: &mut egui::Ui, unit: crate::project::Unit, s: &mut Solid) {
    ui.heading(s.shape.label());
    ui.horizontal(|ui| {
        lbl(ui, "Ad");
        ui.text_edit_singleline(&mut s.name);
    });
    ui.horizontal(|ui| {
        lbl(ui, "Renk");
        egui::color_picker::color_edit_button_srgb(ui, &mut s.color);
        for c in COLORS {
            if ui.add(egui::Button::new("  ").fill(Color32::from_rgb(c[0], c[1], c[2]))).clicked() {
                s.color = c;
            }
        }
    });
    let bevel_fields = |ui: &mut egui::Ui, bevel: &mut f64, segments: &mut u32| {
        ui.add_space(2.0);
        lbl(ui, RichText::new("Pah / yuvarlatma (bevel)").italics());
        unit_field(ui, unit, "Miktar", bevel, 0.0);
        ui.add(egui::Slider::new(segments, 1..=8).text(pick(ui, "▫", "dilim")));
        lbl(ui, RichText::new("1 dilim düz pah, fazlası yuvarlatır.").small());
    };
    group(ui, "Boyutlar", true, |ui| match &mut s.shape {
        Shape::Box { w, d, h, bevel, segments } => {
            unit_field(ui, unit, "Genişlik (X)", w, 1.0);
            unit_field(ui, unit, "Derinlik (Y)", d, 1.0);
            unit_field(ui, unit, "Yükseklik", h, 1.0);
            bevel_fields(ui, bevel, segments);
        }
        Shape::Cylinder { r, h, sides, bevel, segments } => {
            unit_field(ui, unit, "Yarıçap", r, 1.0);
            unit_field(ui, unit, "Yükseklik", h, 1.0);
            ui.add(egui::Slider::new(sides, 3..=64).text(pick(ui, "⬡", "kenar sayısı")));
            bevel_fields(ui, bevel, segments);
        }
        Shape::Cone { r, r_top, h, sides, bevel, segments } => {
            unit_field(ui, unit, "Alt yarıçap", r, 1.0);
            unit_field(ui, unit, "Üst yarıçap", r_top, 0.0);
            unit_field(ui, unit, "Yükseklik", h, 1.0);
            ui.add(egui::Slider::new(sides, 3..=64).text(pick(ui, "⬡", "kenar sayısı")));
            bevel_fields(ui, bevel, segments);
        }
        Shape::Sphere { r, sides } => {
            unit_field(ui, unit, "Yarıçap", r, 1.0);
            ui.add(egui::Slider::new(sides, 8..=48).text(pick(ui, "◯", "pürüzsüzlük")));
        }
        Shape::Torus { r, tube, sides } => {
            unit_field(ui, unit, "Halka yarıçapı", r, 10.0);
            unit_field(ui, unit, "Kesit yarıçapı", tube, 1.0);
            ui.add(egui::Slider::new(sides, 8..=64).text(pick(ui, "◯", "pürüzsüzlük")));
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
    });
    group(ui, "Konum / döndürme / ölçek", true, |ui| {
    lbl(ui, "Konum");
    unit_field(ui, unit, "X", &mut s.pos[0], -1e6);
    // Plandaki gibi Y yukarı yönde artar.
    let mut y = 0.0 - s.pos[1];
    unit_field(ui, unit, "Y", &mut y, -1e6);
    s.pos[1] = -y;
    unit_field(ui, unit, "Z (yükseklik)", &mut s.pos[2], -1e6);
    lbl(ui, "Döndürme");
    ui.horizontal(|ui| {
        for (i, a) in ["X", "Y", "Z"].iter().enumerate() {
            ui.label(*a);
            ui.add(egui::DragValue::new(&mut s.rot[i]).range(-360.0..=360.0).suffix("°"));
        }
    });
    lbl(ui, "Ölçek");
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
    });
    if let Some((lo, hi)) = s.bounds() {
        let t = mesh::triangles(&s.mesh());
        ui.label(format!("Kapladığı: {} × {} × {}", unit.format(hi[0] - lo[0]), unit.format(hi[1] - lo[1]), unit.format(hi[2] - lo[2])));
        ui.label(format!("Hacim: {:.3} m³", mesh::volume(&t).abs() / 1e9));
    }
}



/// Kameraya göre sonsuz görünen ızgara: ince ve kalın çizgiler, uzaklaştıkça solar.
/// En küçük yörünge uzaklığı: perspektifte yakın kırpma düzleminin gerisinde kalır.
fn min_dist(ortho: bool) -> f64 {
    if ortho { 50.0 } else { 150.0 }
}

/// `normal`: ızgara düzleminin normal ekseni (0=X → YZ düzlemi, 1=Y → XZ düzlemi, 2=Z → XY zemin); `z` o eksendeki konum.
/// Izgara hiçbir zaman kaybolmaz: cisimlerin arkasında kalan kısım soluk (x-ışını) çizilir.
fn draw_infinite_grid(painter: &egui::Painter, view: &View, normal: usize, z: f64, dark: bool, tint: Option<[u8; 3]>, opacity: f32, visible_at: &dyn Fn(P3) -> bool) {
    let opacity = opacity.clamp(0.05, 1.0);
    let (au, av) = match normal {
        0 => (1usize, 2usize),
        1 => (0, 2),
        _ => (0, 1),
    };
    let p3 = |a: f64, b: f64| -> P3 {
        let mut p = [0.0; 3];
        p[au] = a;
        p[av] = b;
        p[normal] = z;
        p
    };
    let ax = [au, av];
    use crate::renderer_3d::NEAR;
    let rect = view.rect;
    let ortho = view.cam.ortho;
    let focal = view.focal();
    let eye = view.eye();
    let fwd = view.fwd();
    let kz = view.k();
    let mm_local = |p: P3| -> f64 { if ortho { 1.0 / kz } else { csg::dot(csg::sub(p, eye), fwd).max(NEAR) / focal } };
    let (base, accent) = match tint {
        Some(c) => (c, [c[0].saturating_add(40), c[1].saturating_add(40), c[2].saturating_add(40)]),
        None if dark => ([170u8, 180, 200], [215u8, 225, 245]),
        None => ([95u8, 100, 112], [55u8, 60, 72]),
    };
    // Ekranın zemin üzerindeki görünen alanı.
    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
    let mut mm_near = f64::MAX;
    for iy in 0..=4 {
        for ix in 0..=4 {
            let p = egui::Pos2::new(rect.left() + rect.width() * ix as f32 / 4.0, rect.top() + rect.height() * iy as f32 / 4.0);
            let (o, d) = view.ray(p);
            let hit = (d[normal].abs() > 1e-4).then(|| (z - o[normal]) / d[normal]).filter(|t| *t > 0.0).map(|t| [o[au] + d[au] * t, o[av] + d[av] * t]);
            let q = match hit {
                Some(h) => {
                    mm_near = mm_near.min(mm_local(p3(h[0], h[1])));
                    h
                }
                None => {
                    if ortho {
                        continue;
                    }
                    let h = (d[au] * d[au] + d[av] * d[av]).sqrt().max(1e-9);
                    [eye[au] + d[au] / h * 1e8, eye[av] + d[av] / h * 1e8]
                }
            };
            for a in 0..2 {
                lo[a] = lo[a].min(q[a]);
                hi[a] = hi[a].max(q[a]);
            }
        }
    }
    if lo[0] > hi[0] || !mm_near.is_finite() {
        return;
    }
    let mm_near = mm_near.max(1e-3);
    let mut step = 10.0_f64;
    while step < mm_near * 4.0 {
        step *= 10.0;
    }
    let span = ((hi[0] - lo[0]).min(4e7)).max((hi[1] - lo[1]).min(4e7));
    let mut levels = vec![];
    let mut s = step;
    while levels.len() < 8 {
        levels.push(s);
        if s > span * 2.0 {
            break;
        }
        s *= 10.0;
    }
    let last = levels.len() - 1;
    for (li, &step) in levels.iter().enumerate() {
        let rl = if ortho { f64::INFINITY } else { step * focal / 4.0 };
        let mut r = [[0.0f64; 2]; 2];
        let mut empty = false;
        for a in 0..2 {
            r[a] = [lo[a].max(eye[ax[a]] - rl), hi[a].min(eye[ax[a]] + rl)];
            if r[a][0] >= r[a][1] {
                empty = true;
            }
        }
        if empty {
            continue;
        }
        for axis in 0..2 {
            // axis 0: x sabit (v), y boyunca; axis 1: y sabit, x boyunca.
            let (pa, ta) = (axis, 1 - axis);
            let (i0, i1) = ((r[pa][0] / step).ceil() as i64, (r[pa][1] / step).floor() as i64);
            if i1 - i0 > 1500 {
                continue;
            }
            for i in i0..=i1 {
                if li != last && i % 10 == 0 {
                    continue; // daha kaba kademe zaten çiziyor
                }
                let v = i as f64 * step;
                let origin = i == 0;
                let mk = |t: f64| -> P3 { if axis == 0 { p3(v, t) } else { p3(t, v) } };
                let (mut t0, mut t1) = (r[ta][0], r[ta][1]);
                let (mut d0, mut d1) = (0.0, 0.0);
                if !ortho {
                    d0 = csg::dot(csg::sub(mk(t0), eye), fwd);
                    d1 = csg::dot(csg::sub(mk(t1), eye), fwd);
                    let near = NEAR + 1.0;
                    if d0 < near && d1 < near {
                        continue;
                    }
                    if d0 < near {
                        let u = (near - d0) / (d1 - d0);
                        t0 += (t1 - t0) * u;
                        d0 = near;
                    } else if d1 < near {
                        let u = (near - d0) / (d1 - d0);
                        t1 = t0 + (t1 - t0) * u;
                        d1 = near;
                    }
                }
                // Derinliğe göre kademeli solma için kırılma noktaları.
                let mut us = vec![0.0f64, 1.0];
                if !ortho && (d1 - d0).abs() > 1e-9 {
                    let mut sp = 4.0;
                    while sp <= 44.0 {
                        let zc = step * focal / sp;
                        let u = (zc - d0) / (d1 - d0);
                        if u > 0.0 && u < 1.0 {
                            us.push(u);
                        }
                        sp += 4.0;
                    }
                    us.sort_by(|a, b| a.partial_cmp(b).unwrap());
                }
                for w in us.windows(2) {
                    let (ua, ub) = (w[0], w[1]);
                    if ub - ua < 1e-9 {
                        continue;
                    }
                    let (ta_, tb_) = (t0 + (t1 - t0) * ua, t0 + (t1 - t0) * ub);
                    let mid = mk((ta_ + tb_) * 0.5);
                    let sp = step / mm_local(mid);
                    let q = ((sp - 4.0) / 40.0).clamp(0.0, 1.0);
                    let a = (q * q * (3.0 - 2.0 * q)) as f32;
                    if a < 0.03 {
                        continue;
                    }
                    let (Some((p0, _)), Some((p1, _))) = (view.project(mk(ta_)), view.project(mk(tb_))) else { continue };
                    let out = |f: &dyn Fn(egui::Pos2) -> f32, lo_: f32, hi_: f32| f(p0) < lo_ && f(p1) < lo_ || f(p0) > hi_ && f(p1) > hi_;
                    if out(&|p| p.x, rect.left(), rect.right()) || out(&|p| p.y, rect.top(), rect.bottom()) {
                        continue;
                    }
                    let c = if origin { accent } else { base };
                    let col = Color32::from_rgba_unmultiplied(c[0], c[1], c[2], (a * opacity * if origin { 215.0 } else { 120.0 }) as u8);
                    let stroke = egui::Stroke::new(if origin { 1.4_f32 } else { 1.0 }, col);
                    let hidden = egui::Stroke::new(stroke.width, col.gamma_multiply(0.22));
                    let pick = |vis: bool| if vis { stroke } else { hidden };
                    // Uzun parçalar tek örnekle değil, parça parça gizlenir/gösterilir.
                    let long = (p1 - p0).length() > 60.0;
                    if !long {
                        painter.line_segment([p0, p1], pick(visible_at(mid)));
                        continue;
                    }
                    const PARTS: usize = 12;
                    for q in 0..PARTS {
                        let (ua2, ub2) = (ua + (ub - ua) * q as f64 / PARTS as f64, ua + (ub - ua) * (q + 1) as f64 / PARTS as f64);
                        let (ta2, tb2) = (t0 + (t1 - t0) * ua2, t0 + (t1 - t0) * ub2);
                        let (Some((s0, _)), Some((s1, _))) = (view.project(mk(ta2)), view.project(mk(tb2))) else { continue };
                        painter.line_segment([s0, s1], pick(visible_at(mk((ta2 + tb2) * 0.5))));
                    }
                }
            }
        }
    }
}

fn tool3_icon(t: Tool3) -> Icon {
    match t {
        Tool3::Select => Icon::Select,
        Tool3::Move => Icon::MMove,
        Tool3::Rotate => Icon::Rotate,
        Tool3::Scale => Icon::MScale,
    }
}

pub(super) fn sub_icon(s: Sub) -> Icon {
    match s {
        Sub::Vert => Icon::MVertex,
        Sub::Edge => Icon::MEdge,
        Sub::Face => Icon::MFace,
    }
}

fn view_icon(v: StdView) -> Icon {
    match v {
        StdView::Persp => Icon::MPersp,
        StdView::Front => Icon::MFront,
        StdView::Back => Icon::MBack,
        StdView::Left => Icon::MLeft,
        StdView::Right => Icon::MRight,
        StdView::Top => Icon::MTop,
        StdView::Bottom => Icon::MBottom,
    }
}

fn bool_icon(op: BoolOp) -> Icon {
    match op {
        BoolOp::Union => Icon::MUnion,
        BoolOp::Difference => Icon::MSubtract,
        BoolOp::Intersection => Icon::MIntersect,
    }
}

#[cfg(test)]
mod grid_tests {
    use super::*;
    use crate::renderer_3d::{v3, Camera};

    fn visible_lines(cam: Camera) -> usize {
        visible_lines_n(cam, 2)
    }

    fn visible_lines_n(cam: Camera, normal: usize) -> usize {
        let ctx = egui::Context::default();
        let mut n = 0;
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(900.0, 600.0));
        let out = ctx.run(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let painter = ui.painter().clone();
                let view = View { cam, rect };
                draw_infinite_grid(&painter, &view, normal, 0.0, false, None, 1.0, &|_| true);
            });
        });
        for s in &out.shapes {
            if let egui::epaint::Shape::LineSegment { stroke, .. } = &s.shape {
                if stroke.color.a() > 0 {
                    n += 1;
                }
            }
        }
        n
    }

    #[test]
    fn izgara_rengi_degisir_ve_gizli_kisim_solar_kaybolmaz() {
        let cam = Camera { target: v3(0.0, 0.0, 0.0), yaw: -0.6, pitch: 0.55, dist: 9000.0, walk: false, ortho: false };
        let run = |tint: Option<[u8; 3]>, vis: bool| {
            let ctx = egui::Context::default();
            let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(900.0, 600.0));
            let out = ctx.run(egui::RawInput { screen_rect: Some(rect), ..Default::default() }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let view = View { cam, rect };
                    draw_infinite_grid(&ui.painter().clone(), &view, 2, 0.0, false, tint, 1.0, &move |_| vis);
                });
            });
            out.shapes
                .iter()
                .filter_map(|s| if let egui::epaint::Shape::LineSegment { stroke, .. } = &s.shape { Some(stroke.color) } else { None })
                .collect::<Vec<_>>()
        };
        let shown = run(Some([200, 30, 30]), true);
        let hidden = run(Some([200, 30, 30]), false);
        assert!(!shown.is_empty() && shown.len() == hidden.len(), "gizli kısım da çizilmeli");
        assert!(shown.iter().all(|c| c.r() > c.g()), "özel renk uygulanmalı");
        let max_a = |v: &Vec<egui::Color32>| v.iter().map(|c| c.a()).max().unwrap();
        assert!(max_a(&hidden) < max_a(&shown), "gizli kısım daha soluk olmalı");
    }

    #[test]
    fn her_eksenin_kendi_izgarasi_vardir() {
        use std::f64::consts::FRAC_PI_2;
        // (yaw, pitch, bakılan düzlemin normali): üst, ön, sağ görünüm.
        for (yaw, pitch, normal) in [(0.0, FRAC_PI_2 - 1e-3, 2usize), (0.0, 0.0, 1), (FRAC_PI_2, 0.0, 0)] {
            let cam = Camera { target: v3(0.0, 0.0, 0.0), yaw, pitch, dist: 8000.0, walk: false, ortho: true };
            assert!(visible_lines_n(cam, normal) > 10, "normal={normal}");
        }
        // Perspektifte her üç düzlem de çizilebilir.
        let cam = Camera { target: v3(0.0, 0.0, 0.0), yaw: -0.6, pitch: 0.55, dist: 9000.0, walk: false, ortho: false };
        for normal in 0..3 {
            assert!(visible_lines_n(cam, normal) > 10, "perspektif normal={normal}");
        }
    }

    #[test]
    fn izgara_kamera_hareketinde_kaybolmaz() {
        let mut bad = Vec::new();
        for ortho in [false, true] {
            for &pitch in &[0.1, 0.3, 0.55, 0.85, 1.2, 1.55] {
                for &dist in &[500.0, 1500.0, 4000.0, 9000.0, 25000.0, 80000.0, 400000.0] {
                    for k in 0..24 {
                        let yaw = k as f64 * 0.27;
                        let cam = Camera { target: v3(1234.0 * k as f64, -777.0 * k as f64, 0.0), yaw, pitch, dist, walk: false, ortho };
                        if visible_lines(cam) == 0 {
                            bad.push(format!("ortho={ortho} pitch={pitch} dist={dist} yaw={yaw:.2} k={k}"));
                        }
                    }
                }
            }
        }
        for &pitch in &[-0.2, -0.05, 0.0, 0.03, 0.1, 0.4, 0.9, 1.4] {
            for &h in &[300.0, 1600.0, 6000.0] {
                for k in 0..24 {
                    let cam = Camera { target: v3(900.0 * k as f64, 500.0 * k as f64, h), yaw: k as f64 * 0.3, pitch, dist: 0.0, walk: true, ortho: false };
                    if pitch >= 0.0 && visible_lines(cam) == 0 {
                        bad.push(format!("walk pitch={pitch} h={h} k={k}"));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{} kamera durumunda ızgara yok, ör: {:?}", bad.len(), &bad[..bad.len().min(8)]);
    }
}
