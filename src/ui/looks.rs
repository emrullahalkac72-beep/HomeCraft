//! Renk ve doku düzenleyicisi ile 3B görünümdeki boya işlemi.

use super::EvApp;
use crate::finish::{CustomTexture, Finish, Tex};
use crate::renderer_3d::Surface;
use eframe::egui::{self, Color32, RichText};
use std::path::Path;

pub const SWATCHES: [[u8; 3]; 10] = [
    [244, 241, 234], [228, 212, 188], [232, 196, 152], [176, 122, 84], [184, 92, 74],
    [214, 170, 80], [134, 168, 124], [120, 160, 196], [150, 132, 170], [120, 122, 128],
];

/// Boyanın etki alanı.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Scope {
    /// Yalnız tıklanan duvar yüzü (zeminde o oda).
    Single,
    /// Odanın tüm duvarları veya zemini; cephede tüm dış duvarlar.
    #[default]
    Room,
    /// Kattaki tüm odalar; cephede tüm dış duvarlar.
    Floor,
}

fn name_of(tex: Tex, textures: &[CustomTexture]) -> String {
    match tex {
        Tex::Image(id) => textures.iter().find(|t| t.id == id).map_or_else(|| "Resim".into(), |t| format!("Resim: {}", t.name)),
        _ => tex.label().into(),
    }
}

impl EvApp {
    /// PNG/JPG dosyasını projeye doku olarak ekler.
    pub fn add_texture(&mut self, path: &Path) -> Result<Finish, String> {
        self.commit();
        let id = self.project.new_id();
        let t = CustomTexture::load(id, path)?;
        self.push_texture(id, t)
    }

    /// Bellekteki resimden doku ekler (web sürümü).
    pub fn add_texture_bytes(&mut self, name: &str, bytes: &[u8]) -> Result<Finish, String> {
        self.commit();
        let id = self.project.new_id();
        let stem = std::path::Path::new(name).file_stem().map_or_else(|| "Resim".into(), |s| s.to_string_lossy().into_owned());
        let t = CustomTexture::from_bytes(id, &stem, bytes)?;
        self.push_texture(id, t)
    }

    fn push_texture(&mut self, id: u64, t: CustomTexture) -> Result<Finish, String> {
        self.status = format!("Doku eklendi: {}", t.name);
        self.project.textures.push(t);
        self.commit();
        Ok(Finish::new([255, 255, 255], Tex::Image(id)))
    }

    /// Görünüm düzenleyicisi. Değişiklik varsa yeni değeri döndürür (`Some(None)`: varsayılana dön).
    pub(super) fn look_editor(&mut self, ui: &mut egui::Ui, salt: &str, current: Finish, overridden: bool) -> Option<Option<Finish>> {
        if self.texture_salt == salt {
            if let Some(f) = self.picked_texture.take() {
                self.texture_salt.clear();
                return Some(Some(f));
            }
        }
        let mut f = current;
        let mut load = false;
        let mut reset = false;
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt((salt, "tex")).height(420.0).selected_text(name_of(f.texture, &self.project.textures)).show_ui(ui, |ui| {
                let custom = self.project.textures.iter().map(|t| Tex::Image(t.id));
                for tex in Tex::BUILTIN.into_iter().chain(custom) {
                    if ui.selectable_label(f.texture == tex, name_of(tex, &self.project.textures)).clicked() && f.texture != tex {
                        // Düz boyada seçili renk korunur; desenler doğal rengiyle gelir.
                        if tex != Tex::Plain {
                            f.color = tex.natural_color();
                        }
                        f.texture = tex;
                        f.size = tex.default_size();
                    }
                }
            });
            if ui.button("Resim yükle…").on_hover_text("PNG veya JPG dosyasını doku yap").clicked() {
                load = true;
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            egui::color_picker::color_edit_button_srgb(ui, &mut f.color);
            for c in SWATCHES {
                let button = egui::Button::new("").fill(Color32::from_rgb(c[0], c[1], c[2])).min_size(egui::vec2(16.0, 16.0));
                if ui.add(button).clicked() {
                    f.color = c;
                }
            }
        });
        ui.horizontal(|ui| {
            if f.texture != Tex::Plain {
                ui.label("Desen boyu");
                let unit = self.unit();
                let mut v = unit.from_mm(f.size);
                let range = unit.from_mm(50.0)..=unit.from_mm(10_000.0);
                if ui.add(egui::DragValue::new(&mut v).speed(unit.from_mm(10.0)).range(range).suffix(format!(" {}", unit.label()))).changed() {
                    f.size = unit.to_mm(v);
                }
            }
            if overridden && ui.small_button("Varsayılan").clicked() {
                reset = true;
            }
        });
        if load {
            self.texture_salt = salt.to_string();
            if let Some(path) = crate::platform::pick_dialog(crate::platform::Pick::Image, "Resim", &["png", "jpg", "jpeg"]) {
                match self.add_texture(&path) {
                    Ok(loaded) => return Some(Some(loaded)),
                    Err(e) => self.status = e,
                }
            }
        }
        if reset {
            return Some(None);
        }
        (f != current).then_some(Some(f))
    }

    /// Oda özellikleri altındaki zemin ve duvar görünümü.
    pub(super) fn room_looks(&mut self, ui: &mut egui::Ui, id: u64) {
        let Some(room) = self.current().rooms.iter().find(|r| r.id == id).cloned() else { return };
        ui.separator();
        ui.strong("Zemin rengi ve dokusu");
        let floor = self.look_editor(ui, "floor_look", room.floor_finish(), room.floor_look.is_some());
        ui.separator();
        ui.strong("Duvar rengi ve dokusu");
        let wall = self.look_editor(ui, "wall_look", room.wall_look_or_default(), room.wall_look.is_some());
        ui.separator();
        let all = ui.button("Bu görünümü kattaki tüm odalara uygula").clicked();
        if let Some(r) = self.current_mut().rooms.iter_mut().find(|r| r.id == id) {
            if let Some(look) = floor {
                r.floor_look = look;
            }
            if let Some(look) = wall {
                r.wall_look = look;
                if look.is_none() {
                    r.wall_color = [240, 236, 228];
                }
            }
        }
        if all {
            let Some(source) = self.current().rooms.iter().find(|r| r.id == id).cloned() else { return };
            let (f, w) = (source.floor_finish(), source.wall_look_or_default());
            for r in &mut self.current_mut().rooms {
                (r.floor_look, r.wall_look) = (Some(f), Some(w));
            }
            self.status = "Görünüm kattaki tüm odalara uygulandı.".into();
        }
        ui.label(RichText::new("Sonucu “3B Model” görünümünde görürsünüz.").small());
    }

    /// Seçili duvarın iki yüzü.
    pub(super) fn wall_looks(&mut self, ui: &mut egui::Ui, id: u64) {
        let Some(wall) = self.current().wall(id).cloned() else { return };
        let mid = wall.length() / 2.0;
        let normal = wall.tangent_at(mid).perp();
        let mut changes = Vec::new();
        ui.separator();
        ui.strong("Duvar yüzleri");
        for side_a in [true, false] {
            let probe = wall.point_at(mid) + normal * (if side_a { 1.0 } else { -1.0 } * (wall.thickness / 2.0 + 60.0));
            let (name, inherited) = {
                let views = self.current().room_views();
                let room = views.iter().find(|v| crate::geometry::point_in_polygon(probe, &v.face.axis)).filter(|v| !v.kind().outdoor());
                match room {
                    Some(v) => (v.name().to_string(), v.room.map(|r| r.wall_look_or_default())),
                    None => ("Dış".to_string(), self.project.facade),
                }
            };
            let own = if side_a { wall.look_a } else { wall.look_b };
            ui.label(format!("{name} tarafı"));
            let shown = own.or(inherited).unwrap_or_else(|| Finish::new([236, 232, 224], Tex::Plain));
            if let Some(look) = self.look_editor(ui, if side_a { "side_a" } else { "side_b" }, shown, own.is_some()) {
                changes.push((side_a, look));
            }
            ui.add_space(4.0);
        }
        if let Some(w) = self.current_mut().walls.iter_mut().find(|w| w.id == id) {
            for (side_a, look) in changes {
                if side_a {
                    w.look_a = look;
                } else {
                    w.look_b = look;
                }
            }
        }
    }

    pub(super) fn facade_look(&mut self, ui: &mut egui::Ui) {
        ui.strong("Dış cephe rengi ve dokusu");
        let shown = self.project.facade.unwrap_or_else(|| Finish::new([224, 208, 184], Tex::Plain));
        if let Some(look) = self.look_editor(ui, "facade", shown, self.project.facade.is_some()) {
            self.project.facade = look;
        }
    }

    /// Boya fırçasını yüzeye uygular (`look` boşsa varsayılana döndürür). `surfaces` sahnedeki yüzey listesidir.
    pub fn paint(&mut self, target: Surface, look: Option<Finish>, scope: Scope, surfaces: &[Surface]) {
        self.commit();
        let side = |app: &mut EvApp, floor: usize, wall: u64, side_a: bool, look: Option<Finish>| {
            if let Some(w) = app.project.floors.get_mut(floor).and_then(|f| f.walls.iter_mut().find(|w| w.id == wall)) {
                if side_a {
                    w.look_a = look;
                } else {
                    w.look_b = look;
                }
            }
        };
        match target {
            Surface::Floor { floor, room } => {
                if let Some(f) = self.project.floors.get_mut(floor) {
                    for r in f.rooms.iter_mut().filter(|r| scope == Scope::Floor || r.id == room) {
                        r.floor_look = look;
                    }
                }
            }
            Surface::Wall { floor, wall, side_a, room } => match room.filter(|_| scope != Scope::Single) {
                Some(id) => {
                    let hit = |r: u64| scope == Scope::Floor || r == id;
                    if let Some(f) = self.project.floors.get_mut(floor) {
                        for r in f.rooms.iter_mut().filter(|r| hit(r.id)) {
                            r.wall_look = look;
                            if look.is_none() {
                                r.wall_color = [240, 236, 228];
                            }
                        }
                    }
                    // Odaya bakan yüzlerdeki özel boyalar oda boyasını örtmesin.
                    for s in surfaces {
                        if let Surface::Wall { floor: f, wall, side_a, room: Some(r) } = *s {
                            if f == floor && hit(r) {
                                side(self, f, wall, side_a, None);
                            }
                        }
                    }
                }
                None => side(self, floor, wall, side_a, look),
            },
            Surface::Facade { floor, wall, side_a } => {
                if scope == Scope::Single {
                    side(self, floor, wall, side_a, look);
                } else {
                    self.project.facade = look;
                    for s in surfaces {
                        if let Surface::Facade { floor, wall, side_a } = *s {
                            side(self, floor, wall, side_a, None);
                        }
                    }
                }
            }
        }
        self.status = if look.is_some() { "Boyandı. Ctrl+Z ile geri alabilirsiniz.".into() } else { "Varsayılan görünüme döndü.".into() };
        self.commit();
    }
}
