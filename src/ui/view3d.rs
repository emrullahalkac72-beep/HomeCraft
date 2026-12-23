//! 3B görünüm: yazılım çiziciyi dokuya aktarır, yörünge ve yürüme kameraları.

use super::icons::Icon;
use super::{safe_name, EvApp};
use crate::geometry::{label_point, pt};
use super::Scope;
use crate::finish::{Finish, Tex};
use crate::renderer_3d::{build_scene, pick, render, v3, Camera, Scene, SceneOptions, SLAB};
use eframe::egui::{self, Color32, Key, PointerButton, Sense};

/// Tıklayarak boyama aracı.
pub struct Brush {
    pub on: bool,
    pub finish: Finish,
    pub scope: Scope,
    pub erase: bool,
}

impl Default for Brush {
    fn default() -> Self {
        Self { on: false, finish: Finish::new([228, 212, 188], Tex::Plain), scope: Scope::Room, erase: false }
    }
}

#[derive(Default)]
pub struct View3DState {
    pub options: SceneOptions,
    pub brush: Brush,
    camera: Option<Camera>,
    scene: Option<(u64, Scene)>,
    texture: Option<(String, egui::TextureHandle)>,
    dirty_options: u64,
    want_png: bool,
}


impl View3DState {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    pub fn refit(&mut self) {
        self.camera = None;
    }
}

impl EvApp {
    fn scene_key(&self) -> u64 {
        self.revision * 1000 + self.view3d.dirty_options
    }

    /// Yürüme kamerasını giriş holüne (yoksa plan ortasına) göz yüksekliğinde koyar.
    fn walk_camera(&self) -> Camera {
        let floor = self.current();
        let views = floor.room_views();
        let start = views
            .iter()
            .find(|v| v.kind() == crate::project::RoomKind::Hall)
            .or_else(|| views.first())
            .map_or_else(|| floor.bounds().center(), |v| label_point(&v.face.net));
        let start = if start.x.is_finite() { start } else { pt(0.0, 0.0) };
        let z = self.floor as f64 * (self.project.settings.wall_height + SLAB) + 1600.0;
        Camera { target: v3(start.x, start.y, z), yaw: 0.0, pitch: 0.05, dist: 0.0, walk: true, ortho: false }
    }

    /// 3B Model sağ tık menüsü: katmanlar, görünüm kipleri, boya, çatı ve dışa aktarma.
    fn model_context_menu(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(200.0);
        let mut changed = false;
        let walking = self.view3d.camera.is_some_and(|c| c.walk);
        ui.label(egui::RichText::new("Görünüm kipi").strong());
        if super::menu_item(ui, Icon::Model, "Dış görünüm", "") {
            self.view3d.camera = None;
            self.view3d.options.roof = true;
            changed = true;
        }
        if super::menu_item(ui, Icon::Model, "Kesit (çatısız)", "") {
            self.view3d.camera = None;
            self.view3d.options.roof = false;
            changed = true;
        }
        if super::menu_item(ui, Icon::Model, if walking { "Yürümeyi bırak" } else { "İç mekânda yürü" }, "") {
            if walking {
                self.view3d.camera = None;
            } else {
                self.view3d.camera = Some(self.walk_camera());
                self.view3d.options.ceiling = true;
            }
            changed = true;
        }
        ui.separator();
        ui.label(egui::RichText::new("Katmanlar").strong());
        let o = &mut self.view3d.options;
        changed |= ui.checkbox(&mut o.roof, "Çatı").changed();
        changed |= ui.checkbox(&mut o.ceiling, "Tavan").changed();
        changed |= ui.checkbox(&mut o.furniture, "Mobilya ve dış çevre").changed();
        changed |= ui.checkbox(&mut o.columns, "Kolon").changed();
        changed |= ui.checkbox(&mut o.beams, "Kiriş").changed();
        changed |= ui.checkbox(&mut o.solids, "3B modelleme cisimleri").changed();
        changed |= ui.checkbox(&mut o.textures, "Doku").changed();
        if self.project.floors.len() > 1 {
            ui.menu_button("Gösterilen katlar", |ui| {
                changed |= ui.selectable_value(&mut self.view3d.options.top_floor, usize::MAX, "Tüm katlar").changed();
                for i in 0..self.project.floors.len() {
                    changed |= ui.selectable_value(&mut self.view3d.options.top_floor, i, format!("{} ve altı", crate::project::floor_name(i))).changed();
                }
            });
        }
        ui.menu_button("Çatı türü", |ui| {
            for r in crate::project::RoofKind::ALL {
                changed |= ui.selectable_value(&mut self.project.roof, r, r.label()).changed();
            }
            ui.add(egui::DragValue::new(&mut self.project.roof_pitch).range(5.0..=55.0).suffix("° eğim"));
        });
        ui.menu_button("Duvar yüksekliği", |ui| {
            let mut h = self.project.settings.wall_height / 1000.0;
            if ui.add(egui::DragValue::new(&mut h).speed(0.02).range(2.2..=5.0).suffix(" m")).changed() {
                self.project.settings.wall_height = h * 1000.0;
                changed = true;
            }
        });
        ui.separator();
        ui.checkbox(&mut self.view3d.brush.on, "✏ Boya (duvar/zemin)");
        if self.view3d.brush.on {
            ui.menu_button("Boya kapsamı", |ui| {
                let b = &mut self.view3d.brush;
                ui.selectable_value(&mut b.scope, Scope::Single, "Tek duvar");
                ui.selectable_value(&mut b.scope, Scope::Room, "Tüm oda");
                ui.selectable_value(&mut b.scope, Scope::Floor, "Tüm kat");
                ui.checkbox(&mut b.erase, "Silgi (varsayılana döndür)");
            });
        }
        if super::menu_item(ui, Icon::Export, "Görseli kaydet…", "") {
            self.view3d.want_png = true;
        }
        if changed {
            self.view3d.dirty_options = (self.view3d.dirty_options + 1) % 1000;
        }
        self.module_switch_menu(ui);
        ui.menu_button("Düzen", |ui| self.edit_menu(ui));
        ui.menu_button("Görünüm", |ui| self.view_menu(ui));
    }

    /// Eevee benzeri önizleme denetimleri (3B Model ve 3B Modelleme ortak).
    pub(crate) fn preview_controls(&mut self, ui: &mut egui::Ui) {
        let p = &mut self.realistic;
        ui.checkbox(&mut p.on, "Gerçekçi önizleme").on_hover_text("Eevee benzeri: güneş gölgesi, ortam tıkanması, gökyüzü yansıması, cam ve filmik ton. Yazılım çizicidir; büyük sahnede yavaşlayabilir.");
        if p.on {
            ui.label("Güneş yönü");
            ui.add(egui::DragValue::new(&mut p.sun_az).range(0.0..=360.0).speed(1.0).suffix("°"));
            ui.label("yükseklik");
            ui.add(egui::DragValue::new(&mut p.sun_el).range(3.0..=88.0).speed(0.5).suffix("°"));
            ui.checkbox(&mut p.shadows, "Gölge");
            ui.checkbox(&mut p.ao, "Ortam tıkanması");
            ui.checkbox(&mut p.reflections, "Yansıma");
            ui.label("Pozlama");
            ui.add(egui::DragValue::new(&mut p.exposure).range(0.3..=3.0).speed(0.02));
        }
    }

    pub(super) fn view3d_ui(&mut self, ui: &mut egui::Ui) {
        let mut changed = false;
        let mut save_png = std::mem::take(&mut self.view3d.want_png);
        let walking = self.view3d.camera.is_some_and(|c| c.walk);
        ui.horizontal_wrapped(|ui| {
            let o = &mut self.view3d.options;
            changed |= ui.checkbox(&mut o.roof, "Çatı").changed();
            changed |= ui.checkbox(&mut o.ceiling, "Tavan").changed();
            changed |= ui.checkbox(&mut o.furniture, "Mobilya").changed();
            changed |= ui.checkbox(&mut o.columns, "Kolon").changed();
            changed |= ui.checkbox(&mut o.beams, "Kiriş").changed();
            changed |= ui.checkbox(&mut o.textures, "Doku").changed();
            if self.project.floors.len() > 1 {
                let text = if o.top_floor == usize::MAX { "Tüm katlar".to_string() } else { format!("{} ve altı", crate::project::floor_name(o.top_floor)) };
                egui::ComboBox::from_id_salt("floors3d").selected_text(text).show_ui(ui, |ui| {
                    changed |= ui.selectable_value(&mut o.top_floor, usize::MAX, "Tüm katlar").changed();
                    for i in 0..self.project.floors.len() {
                        changed |= ui.selectable_value(&mut o.top_floor, i, format!("{} ve altı", crate::project::floor_name(i))).changed();
                    }
                });
            }
            ui.separator();
            if ui.selectable_label(!walking, "Dış görünüm").clicked() {
                self.view3d.camera = None;
                self.view3d.options.roof = true;
                changed = true;
            }
            if ui.button("Kesit (çatısız)").clicked() {
                self.view3d.camera = None;
                self.view3d.options.roof = false;
                changed = true;
            }
            if ui.selectable_label(walking, "İç mekânda yürü").clicked() {
                self.view3d.camera = Some(self.walk_camera());
                self.view3d.options.ceiling = true;
                changed = true;
            }
            if ui.button("Görseli kaydet…").clicked() {
                save_png = true;
            }
            ui.separator();
            ui.toggle_value(&mut self.view3d.brush.on, "✏ Boya").on_hover_text("Duvar veya zemine tıklayarak renk ve doku verin");
        });
        if self.view3d.brush.on {
            ui.group(|ui| {
                ui.horizontal_wrapped(|ui| {
                    let b = &mut self.view3d.brush;
                    ui.selectable_value(&mut b.scope, Scope::Single, "Tek duvar").on_hover_text("Yalnız tıklanan duvar yüzü; zeminde o oda");
                    ui.selectable_value(&mut b.scope, Scope::Room, "Tüm oda").on_hover_text("Odanın tüm duvarları veya zemini; dışarıda tüm cephe");
                    ui.selectable_value(&mut b.scope, Scope::Floor, "Tüm kat").on_hover_text("Kattaki tüm odaların duvarları veya zeminleri; dışarıda tüm cephe");
                    ui.checkbox(&mut b.erase, "Silgi (varsayılana döndür)");
                });
                let finish = self.view3d.brush.finish;
                if let Some(Some(look)) = self.look_editor(ui, "brush", finish, false) {
                    self.view3d.brush.finish = look;
                    self.view3d.brush.erase = false;
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            self.preview_controls(ui);
        });
        ui.horizontal(|ui| {
            ui.label("Duvar yüksekliği");
            let mut h = self.project.settings.wall_height / 1000.0;
            if ui.add(egui::DragValue::new(&mut h).speed(0.02).range(2.2..=5.0).suffix(" m")).changed() {
                self.project.settings.wall_height = h * 1000.0;
                changed = true;
            }
            ui.label("Çatı");
            egui::ComboBox::from_id_salt("roof").selected_text(self.project.roof.label()).show_ui(ui, |ui| {
                for r in crate::project::RoofKind::ALL {
                    changed |= ui.selectable_value(&mut self.project.roof, r, r.label()).changed();
                }
            });
            ui.add(egui::DragValue::new(&mut self.project.roof_pitch).range(5.0..=55.0).suffix("° eğim"));
        });
        if changed {
            self.view3d.dirty_options = (self.view3d.dirty_options + 1) % 1000;
        }
        let key = self.scene_key();
        if self.view3d.scene.as_ref().is_none_or(|s| s.0 != key) {
            self.view3d.scene = Some((key, build_scene(&self.project, &self.view3d.options)));
        }
        let Some((_, scene)) = &mut self.view3d.scene else { return };
        scene.dark_sky = self.dark;
        let scene = &*scene;
        let mut cam = self.view3d.camera.unwrap_or_else(|| Camera::orbit(scene));

        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let rect = response.rect;
        let d = response.drag_delta();
        if response.dragged_by(PointerButton::Primary) {
            cam.yaw += d.x as f64 * 0.007;
            cam.pitch = (cam.pitch + d.y as f64 * 0.007).clamp(if cam.walk { -1.2 } else { 0.05 }, if cam.walk { 1.2 } else { 1.55 });
        } else if response.dragged_by(PointerButton::Secondary) || response.dragged_by(PointerButton::Middle) {
            let k = if cam.walk { 8.0 } else { cam.dist / rect.height().max(1.0) as f64 };
            cam.step(d.y as f64 * k, -d.x as f64 * k);
        }
        if response.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y) as f64;
            let pinch = ui.input(|i| i.zoom_delta()) as f64;
            if !cam.walk && (pinch - 1.0).abs() > 1e-4 {
                cam.dist = (cam.dist / pinch).clamp(1500.0, scene.radius * 8.0);
            }
            if cam.walk {
                cam.step(scroll * 8.0, 0.0);
            } else {
                cam.dist = (cam.dist * (-scroll * 0.002).exp()).clamp(1500.0, scene.radius * 8.0);
            }
        }
        if !ui.ctx().wants_keyboard_input() {
            let (mut f, mut s, dt) = ui.input(|i| {
                let down = |a, b| i.key_down(a) || i.key_down(b);
                (
                    f64::from(down(Key::W, Key::ArrowUp)) - f64::from(down(Key::S, Key::ArrowDown)),
                    f64::from(down(Key::D, Key::ArrowRight)) - f64::from(down(Key::A, Key::ArrowLeft)),
                    i.stable_dt.min(0.1) as f64,
                )
            });
            if cam.walk && (f != 0.0 || s != 0.0) {
                f *= 2500.0 * dt;
                s *= 2500.0 * dt;
                cam.step(f, s);
                ui.ctx().request_repaint();
            }
        }
        self.view3d.camera = Some(cam);

        // Boya: tıklanan yüzeye fırçayı uygula.
        let mut painted = None;
        if self.view3d.brush.on {
            if response.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            }
            if let Some(p) = response.clicked().then(|| response.interact_pointer_pos()).flatten() {
                let at = p - rect.min;
                painted = pick(scene, &cam, at.x as f64, at.y as f64, rect.width() as f64, rect.height() as f64).map(|s| (s, scene.surfaces.clone()));
            }
        }

        // Etkileşim sırasında yarı çözünürlük.
        let interacting = response.dragged();
        let scale = if interacting { 0.6 } else { ui.ctx().pixels_per_point().min(1.5) };
        let (w, h) = (((rect.width() * scale) as usize).min(1600), ((rect.height() * scale) as usize).min(1200));
        let tex_key = format!("{key}/{w}x{h}/{:.4}/{:.4}/{:.1}/{:.0}/{:.0}/{:.0}/{}", cam.yaw, cam.pitch, cam.dist, cam.target.x, cam.target.y, cam.target.z, cam.walk);
        let tex_key = format!("{tex_key}/{}/{:?}", self.dark, self.realistic);
        if w > 16 && h > 16 && self.view3d.texture.as_ref().is_none_or(|t| t.0 != tex_key) {
            let img = if self.realistic.on { crate::preview::render(scene, &cam, w, h, &self.realistic, &mut self.preview_cache) } else { render(scene, &cam, w, h) };
            let color = egui::ColorImage::from_rgba_unmultiplied([img.width, img.height], &img.rgba);
            self.view3d.texture = Some((tex_key, ui.ctx().load_texture("view3d", color, egui::TextureOptions::LINEAR)));
        }
        if let Some((_, tex)) = &self.view3d.texture {
            painter.image(tex.id(), rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        }
        let help = if cam.walk {
            "Sürükle: bak · W A S D / ok tuşları: yürü · Tekerlek: ilerle"
        } else {
            "Sürükle: döndür · Sağ tuş: kaydır · Tekerlek: yakınlaştır · F: sığdır"
        };
        painter.text(rect.left_bottom() + egui::vec2(8.0, -6.0), egui::Align2::LEFT_BOTTOM, help, egui::FontId::proportional(12.0), if self.dark { Color32::from_rgb(210, 216, 228) } else { Color32::BLACK });

        if let Some((surface, surfaces)) = painted {
            let b = &self.view3d.brush;
            let (look, scope) = ((!b.erase).then_some(b.finish), b.scope);
            self.paint(surface, look, scope, &surfaces);
            ui.ctx().request_repaint();
            return;
        }

        if save_png {
            let mut day = scene.clone();
            day.dark_sky = false;
            let img = if self.realistic.on { crate::preview::render(&day, &cam, 2400, 1600, &self.realistic, &mut self.preview_cache) } else { render(&day, &cam, 2400, 1600) };
            let name = format!("{}_3b.png", safe_name(&self.project.name));
            if let Some(path) = crate::platform::save_dialog("PNG", &["png", "jpg"], name) {
                self.status = match crate::export::raster::save_rgba(&path, &img.rgba, 2400, 1600) {
                    Ok(()) => format!("3B görsel kaydedildi: {}", path.display()),
                    Err(e) => e,
                };
            }
        }
        response.context_menu(|ui| self.model_context_menu(ui));
    }
}
