//! 2B CAD tuvali: görünüm dönüşümü, çizim ve araç etkileşimleri.

use super::{EvApp, Tool};
use crate::doors_windows::{offset_for, placement_error, Opening};
use crate::edit::{self, Item, SnapKind};
use crate::export::drawing::{self, Align, DrawOptions, Prim, Rgb};
use crate::furniture::{Furniture, Glyph};
use crate::geometry::*;
use crate::project::{Dimension, Floor, Shape, ShapeKind};
use crate::renderer_3d::triangulate;
use crate::walls::{bulge_through, Wall, WallKind, EXTERIOR_T, MAX_BULGE};
use eframe::egui::{self, Color32, FontId, PointerButton, Pos2, Rect, Sense, Shape as EShape, Stroke};

/// Ekran ↔ dünya (mm) dönüşümü.
#[derive(Clone, Copy)]
pub struct Camera2D {
    pub center: Pt,
    /// mm başına ekran noktası.
    pub zoom: f64,
    pub fit_requested: bool,
}

impl Camera2D {
    pub const BASE: f64 = 0.05;
}

impl Default for Camera2D {
    fn default() -> Self {
        Self { center: pt(5000.0, 4000.0), zoom: Self::BASE, fit_requested: true }
    }
}

fn ui_shift(c: &CanvasState) -> bool {
    c.shift_down
}

enum Drag {
    Pan,
    Move { start: Pt, anchor: Pt, original: Floor },
    Endpoint { from: Pt, original: Floor },
    /// Duvarın ortasından tutup kavis verme.
    Bend { id: u64 },
    Box { start: Pt },
    /// Çizgi/dikdörtgen/çokgen/çember tutamağı.
    Shape { id: u64, handle: crate::shapeedit::Handle, original: Floor },
}

#[derive(Default)]
pub struct CanvasState {
    /// Köşe araçlarında ilk tıklanan nesne ve tıklama noktası.
    pub pending: Option<(Item, Pt)>,
    /// Yakalanmış imleç konumu (dünya).
    pub cursor: Pt,
    pub snap: SnapKind2,
    /// Araçların tıklanmış noktaları.
    pub points: Vec<Pt>,
    /// Çizim sırasında klavyeden yazılan ölçü.
    pub typed: String,
    pub ghost_rot: f64,
    pub clipboard: Vec<Item>,
    drag: Option<Drag>,
    rect: Option<Rect>,
    shift_down: bool,
    pub scale_factor: f64,
}

/// `Default` uygulayabilmek için ince sarmalayıcı.
#[derive(Clone, Copy)]
pub struct SnapKind2(pub SnapKind);
impl Default for SnapKind2 {
    fn default() -> Self {
        Self(SnapKind::None)
    }
}
impl SnapKind2 {
    pub fn label(self) -> &'static str {
        self.0.label()
    }
}

impl CanvasState {
    pub fn reset(&mut self) {
        self.pending = None;
        self.points.clear();
        self.typed.clear();
        self.drag = None;
    }
    pub fn busy(&self) -> bool {
        !self.points.is_empty() || self.drag.is_some()
    }
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }
}

struct View {
    cam: Camera2D,
    rect: Rect,
    dark: bool,
}

impl View {
    fn screen(&self, p: Pt) -> Pos2 {
        let c = self.rect.center();
        Pos2::new(c.x + ((p.x - self.cam.center.x) * self.cam.zoom) as f32, c.y + ((p.y - self.cam.center.y) * self.cam.zoom) as f32)
    }
    fn world(&self, p: Pos2) -> Pt {
        let d = p - self.rect.center();
        self.cam.center + pt(d.x as f64, d.y as f64) * (1.0 / self.cam.zoom)
    }
}

/// Çizim renkleri kâğıt (açık zemin) içindir; koyu temada parlaklık ters çevrilir,
/// renk tonu korunur. Dışa aktarılan dosyalar etkilenmez.
pub(super) fn theme_color(c: Rgb, dark: bool) -> Color32 {
    if !dark {
        return Color32::from_rgb(c[0], c[1], c[2]);
    }
    let (max, min) = (c.into_iter().max().unwrap_or(0), c.into_iter().min().unwrap_or(0));
    let l = (max as f32 + min as f32) / 510.0;
    let shift = (0.90 - 0.76 * l - l) * 255.0;
    let f = |v: u8| (v as f32 + shift).clamp(0.0, 255.0) as u8;
    Color32::from_rgb(f(c[0]), f(c[1]), f(c[2]))
}

const SELECT: Color32 = Color32::from_rgb(235, 120, 20);

fn paint_prims(painter: &egui::Painter, view: &View, prims: &[Prim]) {
    let px = (view.cam.zoom / Camera2D::BASE).sqrt().clamp(0.7, 2.0);
    let width = |w: f64| (w * 4.0 * px).clamp(0.7, 8.0) as f32;
    for prim in prims {
        match prim {
            Prim::Poly { pts, closed, fill, stroke, .. } => {
                if let Some(c) = fill {
                    let mut mesh = egui::Mesh::default();
                    for t in triangulate(pts) {
                        let base = mesh.vertices.len() as u32;
                        for p in t {
                            mesh.colored_vertex(view.screen(p), theme_color(*c, view.dark));
                        }
                        mesh.add_triangle(base, base + 1, base + 2);
                    }
                    painter.add(EShape::mesh(mesh));
                }
                if let Some((c, w)) = stroke {
                    let points: Vec<Pos2> = pts.iter().map(|p| view.screen(*p)).collect();
                    let s = Stroke::new(width(*w), theme_color(*c, view.dark));
                    painter.add(if *closed { EShape::closed_line(points, s) } else { EShape::line(points, s) });
                }
            }
            Prim::Circle { c, r, fill, stroke, .. } => {
                let center = view.screen(*c);
                let radius = (*r * view.cam.zoom) as f32;
                if let Some(f) = fill {
                    painter.circle_filled(center, radius, theme_color(*f, view.dark));
                }
                if let Some((c, w)) = stroke {
                    painter.circle_stroke(center, radius, Stroke::new(width(*w), theme_color(*c, view.dark)));
                }
            }
            Prim::Text { pos, text, size, color, align, angle, .. } => {
                // Kâğıt mm → 1:100 eşdeğeri; çok küçükse çizilmez.
                let px = ((size * 100.0 * view.cam.zoom) as f32).min(18.0);
                if px < 6.0 {
                    continue;
                }
                let galley = painter.layout_no_wrap(text.clone(), FontId::proportional(px), theme_color(*color, view.dark));
                let s = galley.size();
                let rot = egui::emath::Rot2::from_angle((*angle as f32).to_radians());
                let dx = match align {
                    Align::Left => 0.0,
                    Align::Center => -s.x / 2.0,
                    Align::Right => -s.x,
                };
                let origin = view.screen(*pos) + rot * egui::vec2(dx, -s.y / 2.0);
                painter.add(egui::epaint::TextShape::new(origin, galley, theme_color(*color, view.dark)).with_angle((*angle as f32).to_radians()));
            }
        }
    }
}

fn paint_grid(painter: &egui::Painter, view: &View, step: f64, tint: Option<[u8; 3]>, opacity: f32) {
    let mut s = step.max(1.0);
    while s * view.cam.zoom < 9.0 {
        s *= if (s / step).log10().fract().abs() < 0.01 { 5.0 } else { 2.0 };
    }
    let (min, max) = (view.world(view.rect.min), view.world(view.rect.max));
    let major = s * 10.0;
    let opacity = opacity.clamp(0.05, 1.0);
    let color = |v: f64| {
        if let Some(c) = tint {
            let (a, k) = if v.abs() < 1.0 {
                (235.0, 1.0)
            } else if (v / major - (v / major).round()).abs() < 1e-6 {
                (150.0, 1.0)
            } else {
                (70.0, 1.0)
            };
            let _ = k;
            return Color32::from_rgba_unmultiplied(c[0], c[1], c[2], (a * opacity) as u8);
        }
        let base = if v.abs() < 1.0 {
            if view.dark { Color32::from_rgb(70, 98, 138) } else { Color32::from_rgb(170, 190, 215) }
        } else if (v / major - (v / major).round()).abs() < 1e-6 {
            if view.dark { Color32::from_rgb(58, 66, 80) } else { Color32::from_rgb(205, 213, 222) }
        } else {
            if view.dark { Color32::from_rgb(38, 43, 53) } else { Color32::from_rgb(232, 236, 240) }
        };
        // Saydamlık: arka plana doğru karıştır.
        let bg = if view.dark { [24.0, 27.0, 33.0] } else { [250.0, 251.0, 252.0] };
        let m = |i: usize, b: u8| (bg[i] + (b as f32 - bg[i]) * opacity) as u8;
        Color32::from_rgb(m(0, base.r()), m(1, base.g()), m(2, base.b()))
    };
    let mut x = (min.x / s).floor() * s;
    while x <= max.x {
        let px = view.screen(pt(x, 0.0)).x;
        painter.line_segment([Pos2::new(px, view.rect.top()), Pos2::new(px, view.rect.bottom())], Stroke::new(1.0_f32, color(x)));
        x += s;
    }
    let mut y = (min.y / s).floor() * s;
    while y <= max.y {
        let py = view.screen(pt(0.0, y)).y;
        painter.line_segment([Pos2::new(view.rect.left(), py), Pos2::new(view.rect.right(), py)], Stroke::new(1.0_f32, color(y)));
        y += s;
    }
}

impl EvApp {
    /// Dünya noktasının ekrandaki yeri (tuval bir kez çizildikten sonra).
    pub fn screen_of(&self, p: Pt) -> Option<Pos2> {
        self.canvas.rect.map(|rect| View { cam: self.camera, rect, dark: self.dark }.screen(p))
    }

    fn ortho(&self, p: Pt, shift: bool) -> Pt {
        match self.canvas.points.last() {
            Some(a) if shift => {
                if (p.x - a.x).abs() > (p.y - a.y).abs() {
                    pt(p.x, a.y)
                } else {
                    pt(a.x, p.y)
                }
            }
            _ => p,
        }
    }

    /// Başlangıç noktası verilmiş, ölçü yazılabilen bir çizim sürüyor mu?
    fn accepts_size(&self) -> bool {
        matches!(self.tool, Tool::Wall | Tool::ArcWall | Tool::CircleWall | Tool::Line | Tool::Rectangle | Tool::Square | Tool::Circle | Tool::Polygon)
            && !self.canvas.points.is_empty()
    }

    /// Klavyeden yazılan ölçüyü toplar; kullanılan tuşları kısayollardan gizler.
    pub(super) fn typed_input(&mut self, ctx: &egui::Context) {
        if self.view != super::View::Plan || !self.accepts_size() {
            return;
        }
        let mut apply = false;
        let typed = &mut self.canvas.typed;
        ctx.input_mut(|i| {
            i.events.retain(|e| match e {
                egui::Event::Text(t) if !t.is_empty() && t.chars().all(|c| "0123456789.,;<@-".contains(c)) => {
                    if typed.len() < 24 {
                        typed.push_str(t);
                    }
                    false
                }
                egui::Event::Key { key, pressed: true, modifiers, .. } if !modifiers.command => {
                    use egui::Key as K;
                    match key {
                        K::Num0 | K::Num1 | K::Num2 | K::Num3 | K::Num4 | K::Num5 | K::Num6 | K::Num7 | K::Num8 | K::Num9 => false,
                        K::Backspace | K::Delete if !typed.is_empty() => {
                            typed.pop();
                            false
                        }
                        K::Escape if !typed.is_empty() => {
                            typed.clear();
                            false
                        }
                        K::Enter if !typed.is_empty() => {
                            apply = true;
                            false
                        }
                        _ => true,
                    }
                }
                _ => true,
            });
        });
        if apply {
            self.submit_typed();
        }
    }

    /// Yazılan ölçünün karşılık geldiği nokta.
    fn typed_target(&self) -> Result<Pt, String> {
        let text = self.canvas.typed.trim();
        let unit = self.unit();
        let cursor = self.canvas.cursor;
        let points = &self.canvas.points;
        let last = *points.last().ok_or("Önce bir başlangıç noktası tıklayın.")?;
        let plain = !text.contains(['@', '<', ';']);
        let value = || {
            text.replace(',', ".")
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && *v > 0.0 && *v < 1e7)
                .map(|v| unit.to_mm(v))
                .ok_or_else(|| "Geçerli bir ölçü yazın.".to_string())
        };
        let sign = |v: f64| if v < 0.0 { -1.0 } else { 1.0 };
        let (sx, sy) = (sign(cursor.x - last.x), sign(cursor.y - last.y));
        match self.tool {
            Tool::Rectangle if !text.contains(['@', '<']) => {
                let (w, h) = text.split_once(';').ok_or("Dikdörtgen için genişlik;yükseklik yazın.")?;
                let number = |s: &str| {
                    s.trim().replace(',', ".").parse::<f64>().ok().filter(|v| *v > 0.0 && *v < 1e7).map(|v| unit.to_mm(v)).ok_or("Dikdörtgen için genişlik;yükseklik yazın.".to_string())
                };
                Ok(last + pt(sx * number(w)?, sy * number(h)?))
            }
            Tool::Square if plain => {
                let s = value()?;
                Ok(last + pt(sx * s, sy * s))
            }
            // Yayın üçüncü adımında sayı yarıçaptır.
            Tool::ArcWall if points.len() == 2 && plain => {
                let (a, b) = (points[0], points[1]);
                let (chord, radius) = (a.dist(b), value()?);
                if radius < chord / 2.0 - 1.0 {
                    return Err(format!("Yarıçap en az {} olmalıdır.", unit.format(chord / 2.0)));
                }
                let normal = (b - a).norm().perp();
                let side = (cursor - a).dot(normal);
                let h = (radius * radius - chord * chord / 4.0).max(0.0).sqrt();
                // İmleç kirişten yarıçaptan uzaktaysa büyük yay seçilir.
                let sagitta = if side.abs() > radius { radius + h } else { radius - h };
                Ok(a.lerp(b, 0.5) + normal * (sign(side) * sagitta))
            }
            _ => edit::parse_coord(text, unit, Some(last), cursor),
        }
    }

    pub fn submit_typed(&mut self) {
        match self.typed_target() {
            Ok(p) => {
                self.canvas.typed.clear();
                self.click_point(p, 1.0);
            }
            Err(e) => self.status = e,
        }
    }

    fn wall_style(&self) -> (WallKind, f64) {
        let kind = self.wall_kind.unwrap_or(WallKind::Interior);
        let thickness = match self.wall_kind {
            None => self.project.settings.wall_thickness,
            Some(WallKind::Exterior) => EXTERIOR_T,
            Some(k) => k.default_thickness(),
        };
        (kind, thickness)
    }

    fn add_arc(&mut self, a: Pt, b: Pt, through: Pt) {
        let bulge = bulge_through(a, b, through);
        if bulge.abs() < 0.01 {
            self.status = "Yay için kirişten uzak bir nokta seçin.".into();
            self.canvas.points = vec![a, b];
            return;
        }
        let (kind, thickness) = self.wall_style();
        self.edit_geometry(|f, id| f.walls.push(Wall { id: id(), a, b, thickness, kind, bulge, look_a: None, look_b: None }));
        self.status = "Yay duvar eklendi.".into();
    }

    fn add_circle_wall(&mut self, center: Pt, radius: f64) {
        if radius < 300.0 {
            self.status = "Daire duvarın yarıçapı en az 30 cm olmalıdır.".into();
            return;
        }
        let (kind, thickness) = self.wall_style();
        let (a, b) = (center - pt(radius, 0.0), center + pt(radius, 0.0));
        self.edit_geometry(|f, id| {
            f.walls.push(Wall { id: id(), a, b, thickness, kind, bulge: 1.0, look_a: None, look_b: None });
            f.walls.push(Wall { id: id(), a: b, b: a, thickness, kind, bulge: 1.0, look_a: None, look_b: None });
        });
        self.status = "Daire duvar eklendi.".into();
    }

    fn add_wall(&mut self, a: Pt, b: Pt) {
        if a.dist(b) < 100.0 {
            self.status = "Duvar en az 10 cm olmalıdır.".into();
            return;
        }
        let (kind, thickness) = self.wall_style();
        self.edit_geometry(|f, id| f.walls.push(Wall { id: id(), a, b, thickness, kind, bulge: 0.0, look_a: None, look_b: None }));
    }

    fn add_shape(&mut self, kind: ShapeKind, points: Vec<Pt>) {
        let id = self.project.new_id();
        self.current_mut().shapes.push(Shape { id, kind, points });
        self.commit();
    }

    pub(super) fn finish_polygon(&mut self) {
        if self.tool == Tool::Polygon && self.canvas.points.len() >= 3 {
            let pts = std::mem::take(&mut self.canvas.points);
            self.add_shape(ShapeKind::Polygon, pts);
            self.status = "Çokgen çizildi.".into();
        } else if self.tool == Tool::Wall {
            self.canvas.points.clear();
        }
    }

    /// Etkin çizim aracına bir nokta verir (fare tıklaması veya koordinat girişi).
    /// Yuvarlat / Pah / Köşe araçlarının tıklaması.
    fn click_corner(&mut self, p: Pt, tol: f64) {
        use crate::shapeops::{self, Corner};
        let size = self.project.settings.corner_size;
        let mode = match self.tool {
            Tool::Fillet => Corner::Fillet(size),
            Tool::Chamfer => Corner::Chamfer(size),
            _ => Corner::Sharp,
        };
        let Some(item) = edit::hit_test(self.current(), p, tol) else {
            self.status = "Bir çizgi, duvar veya çokgene tıklayın.".into();
            return;
        };
        // Çokgen/dikdörtgen: köşeye tıklanır.
        if let Item::Shape(id) = item {
            let poly = self.current().shapes.iter().any(|s| s.id == id && s.kind == crate::project::ShapeKind::Polygon);
            if poly {
                if mode == Corner::Sharp {
                    self.status = "Köşe aracı iki çizgi veya duvar ister; çokgen köşesi için Yuvarlat/Pah kullanın.".into();
                    return;
                }
                let mut result = Ok(());
                self.edit_geometry(|f, _| result = shapeops::polygon_corner(f, id, Some(p), tol * 3.0, mode));
                self.status = result.map_or_else(|e| e, |()| "Köşe işlendi.".into());
                self.canvas.pending = None;
                return;
            }
        }
        match self.canvas.pending.take() {
            None => {
                self.canvas.pending = Some((item, p));
                self.status = "İkinci çizgi veya duvarı, korunacak tarafından tıklayın.".into();
            }
            Some(first) => {
                let mut result = Ok(());
                self.edit_geometry(|f, id| result = shapeops::corner(f, first, (item, p), mode, id));
                self.status = result.map_or_else(|e| e, |()| "Köşe oluşturuldu.".into());
            }
        }
    }

    pub fn click_point(&mut self, p: Pt, close_tol: f64) {
        match self.tool {
            Tool::Wall => {
                if let Some(a) = self.canvas.points.last().copied() {
                    if a.dist(p) < 1.0 {
                        self.canvas.points.clear();
                        return;
                    }
                    self.add_wall(a, p);
                }
                self.canvas.points.push(p);
            }
            Tool::CircleWall => match self.canvas.points.pop() {
                None => self.canvas.points.push(p),
                Some(center) => self.add_circle_wall(center, center.dist(p)),
            },
            Tool::ArcWall => match self.canvas.points[..] {
                [] => self.canvas.points.push(p),
                [a] => {
                    if a.dist(p) >= 100.0 {
                        self.canvas.points.push(p);
                    }
                }
                [a, b, ..] => {
                    self.canvas.points.clear();
                    self.add_arc(a, b, p);
                }
            },
            Tool::Line | Tool::Rectangle | Tool::Square | Tool::Circle => {
                let Some(a) = self.canvas.points.pop() else {
                    self.canvas.points.push(p);
                    return;
                };
                if a.dist(p) < 10.0 {
                    return;
                }
                match self.tool {
                    Tool::Line => self.add_shape(ShapeKind::Line, vec![a, p]),
                    Tool::Circle => self.add_shape(ShapeKind::Circle, vec![a, p]),
                    _ => {
                        let mut b = p;
                        if self.tool == Tool::Square {
                            let s = (p.x - a.x).abs().max((p.y - a.y).abs());
                            b = a + pt(s * (p.x - a.x).signum(), s * (p.y - a.y).signum());
                        }
                        let corners = [a, pt(b.x, a.y), b, pt(a.x, b.y)];
                        if (b.x - a.x).abs() < 100.0 || (b.y - a.y).abs() < 100.0 {
                            self.status = "Dikdörtgen kenarları en az 10 cm olmalıdır.".into();
                        } else if self.rect_as_walls {
                            let t = self.project.settings.wall_thickness;
                            self.edit_geometry(|f, id| {
                                for i in 0..4 {
                                    f.walls.push(Wall::straight(id(), corners[i], corners[(i + 1) % 4], t, WallKind::Interior));
                                }
                            });
                        } else {
                            self.add_shape(ShapeKind::Polygon, corners.to_vec());
                        }
                    }
                }
            }
            Tool::Polygon => {
                if self.canvas.points.len() >= 3 && self.canvas.points[0].dist(p) <= close_tol {
                    self.finish_polygon();
                } else if self.canvas.points.last().is_none_or(|l| l.dist(p) > 10.0) {
                    self.canvas.points.push(p);
                }
            }
            Tool::Dimension => {
                if self.canvas.points.len() < 2 {
                    if self.canvas.points.first().is_none_or(|a| a.dist(p) > 10.0) {
                        self.canvas.points.push(p);
                    }
                } else {
                    let (a, b) = (self.canvas.points[0], self.canvas.points[1]);
                    let offset = (p - a).dot((b - a).norm().perp());
                    let id = self.project.new_id();
                    self.current_mut().dims.push(Dimension { id, a, b, offset, c: None });
                    self.canvas.points.clear();
                    self.commit();
                }
            }
            Tool::Angle => {
                let n = self.canvas.points.len();
                if n < 3 {
                    if self.canvas.points.last().is_none_or(|l| l.dist(p) > 10.0) {
                        self.canvas.points.push(p);
                    }
                } else {
                    let (c, a, b) = (self.canvas.points[0], self.canvas.points[1], self.canvas.points[2]);
                    let id = self.project.new_id();
                    let offset = c.dist(p).max(150.0);
                    self.current_mut().dims.push(Dimension { id, a, b, offset, c: Some(c) });
                    self.canvas.points.clear();
                    self.status = format!("Açı: {}°", crate::export::fmt_deg(drawing::angle_between(c, a, b)));
                    self.commit();
                }
            }
            Tool::Trim => match edit::hit_test(self.current(), p, close_tol) {
                Some(item) => {
                    let mut result = Ok(());
                    self.edit_geometry(|f, id| result = edit::trim(f, item, p, id));
                    self.status = result.map_or_else(|e| e, |()| "Kesildi.".into());
                }
                None => self.status = "Kesilecek duvar veya çizgiye tıklayın.".into(),
            },
            Tool::Fillet | Tool::Chamfer | Tool::Corner => self.click_corner(p, close_tol),
            Tool::Extend => match edit::hit_test(self.current(), p, close_tol) {
                Some(item) => {
                    let mut result = Ok(());
                    self.edit_geometry(|f, _| result = edit::extend(f, item, p));
                    self.status = result.map_or_else(|e| e, |()| "Uzatıldı.".into());
                }
                None => self.status = "Uzatılacak duvar veya çizgiye tıklayın.".into(),
            },
            Tool::Opening(kind) => {
                let width = kind.defaults().0;
                let Some((wall, offset)) = edit::nearest_wall_offset(self.current(), p, width, 600.0) else {
                    self.status = format!("{}: yeterince uzun bir duvarın üzerine tıklayın.", kind.label());
                    return;
                };
                let id = self.project.new_id();
                let o = Opening::new(id, wall, offset, kind);
                let floor = self.current();
                let error = floor.wall(wall).and_then(|w| placement_error(&o, w, &floor.walls, &floor.openings));
                if let Some(e) = error {
                    self.status = format!("Yerleştirilemedi: {e}");
                } else {
                    self.current_mut().openings.push(o);
                    self.selection = vec![Item::Opening(id)];
                    self.commit();
                    self.status = format!("{} eklendi. Ölçü ve açılma yönü sağdaki Özellikler'de.", kind.label());
                }
            }
            Tool::Furniture(kind) => {
                let id = self.project.new_id();
                let (p, rot) = crate::mep::wall_snap(self.current(), kind, p).unwrap_or((p, self.canvas.ghost_rot));
                let f = Furniture::new(id, kind, p, rot);
                let clash = kind.solid() && self.current().furniture.iter().any(|g| g.kind.solid() && convex_overlap(&f.corners(), &g.corners(), 30.0));
                self.current_mut().furniture.push(f);
                self.selection = vec![Item::Furniture(id)];
                self.commit();
                self.status = if clash { format!("{} eklendi — uyarı: başka bir nesneyle çakışıyor.", kind.label()) } else { format!("{} eklendi.", kind.label()) };
            }
            Tool::Column => {
                let id = self.project.new_id();
                let h = self.project.settings.wall_height;
                let f = crate::structure::make_column(id, p, self.canvas.ghost_rot, &self.project.structure, h);
                self.current_mut().furniture.push(f);
                self.selection = vec![Item::Furniture(id)];
                self.commit();
                self.status = "Kolon eklendi. Ölçüsü sağdaki Özellikler'de değiştirilebilir.".into();
            }
            Tool::Beam => match self.canvas.points.pop() {
                None => self.canvas.points.push(p),
                Some(a) => {
                    if a.dist(p) < 300.0 {
                        self.canvas.points.push(a);
                        self.status = "Kiriş en az 30 cm olmalıdır.".into();
                        return;
                    }
                    let id = self.project.new_id();
                    let f = crate::structure::make_beam(id, a, p, &self.project.structure);
                    self.current_mut().furniture.push(f);
                    self.selection = vec![Item::Furniture(id)];
                    self.commit();
                    self.status = "Kiriş eklendi. Zincirleme çizmek için sonraki ucu tıklayın; Esc ile bitirin.".into();
                    self.canvas.points.push(p);
                }
            },
            Tool::Select | Tool::Pan => {}
        }
    }

    /// Alt çubuktaki koordinat kutusu.
    pub fn submit_coord(&mut self) {
        let text = std::mem::take(&mut self.coord_input);
        if text.trim().is_empty() {
            return;
        }
        let unit = self.unit();
        if self.tool == Tool::Select {
            if self.selection.is_empty() || !text.trim().starts_with('@') {
                self.status = "Seçimi taşımak için @dx;dy yazın; çizim için önce bir araç seçin.".into();
                return;
            }
            match edit::parse_coord(&text, unit, Some(Pt::default()), Pt::default()) {
                Ok(d) => {
                    let sel = self.selection.clone();
                    self.edit_geometry(|f, id| edit::translate(f, &sel, d, id));
                    self.status = "Seçim taşındı.".into();
                }
                Err(e) => self.status = e,
            }
            return;
        }
        match edit::parse_coord(&text, unit, self.canvas.points.last().copied(), self.canvas.cursor) {
            Ok(p) => self.click_point(p, 1.0),
            Err(e) => self.status = e,
        }
    }

    fn start_drag(&mut self, raw: Pt, tol: f64, shift: bool) {
        if self.tool == Tool::Pan {
            self.canvas.drag = Some(Drag::Pan);
            return;
        }
        if self.tool != Tool::Select {
            return;
        }
        // Tek duvar seçiliyse uç tutamaçları.
        if let [Item::Wall(id)] = self.selection[..] {
            if let Some(w) = self.current().wall(id) {
                for end in [w.a, w.b] {
                    if end.dist(raw) <= tol * 1.5 {
                        self.canvas.drag = Some(Drag::Endpoint { from: end, original: self.current().clone() });
                        return;
                    }
                }
            }
        }
        if let [Item::Wall(id)] = self.selection[..] {
            if self.current().wall(id).is_some_and(|w| w.point_at(w.length() / 2.0).dist(raw) <= tol * 1.5) {
                self.canvas.drag = Some(Drag::Bend { id });
                return;
            }
        }
        // Tek şekil seçiliyse köşe / kenar / yarıçap tutamakları.
        if let [Item::Shape(id)] = self.selection[..] {
            if let Some(s) = self.current().shapes.iter().find(|s| s.id == id) {
                if let Some((h, _)) = crate::shapeedit::handles(s).into_iter().find(|(_, p)| p.dist(raw) <= tol * 1.5) {
                    self.canvas.drag = Some(Drag::Shape { id, handle: h, original: self.current().clone() });
                    return;
                }
            }
        }
        match edit::hit_test(self.current(), raw, tol) {
            // Oda dolgusundan sürükleme kutu seçimi başlatır.
            Some(item) if !matches!(item, Item::Room(_)) => {
                if !self.selection.contains(&item) {
                    if !shift {
                        self.selection.clear();
                    }
                    self.selection.push(item);
                }
                let anchor = match item {
                    Item::Furniture(id) => self.current().furniture.iter().find(|f| f.id == id).map_or(raw, |f| f.pos),
                    Item::Wall(id) => self.current().wall(id).map_or(raw, |w| w.a),
                    _ => raw,
                };
                self.canvas.drag = Some(Drag::Move { start: raw, anchor, original: self.current().clone() });
            }
            _ => self.canvas.drag = Some(Drag::Box { start: raw }),
        }
    }

    fn update_drag(&mut self, raw: Pt, tol: f64, delta: egui::Vec2) {
        match &self.canvas.drag {
            Some(Drag::Pan) => self.camera.center = self.camera.center - pt(delta.x as f64, delta.y as f64) * (1.0 / self.camera.zoom),
            Some(Drag::Move { start, anchor, original }) => {
                let mut target = *anchor + (raw - *start);
                if self.project.settings.grid_snap {
                    target = target.snap(self.project.settings.grid_step);
                }
                let d = target - *anchor;
                let mut fl = original.clone();
                // Her karede başlangıç durumundan hesaplanır; kimlikler kalıcılaşır.
                let project = &mut self.project;
                edit::translate(&mut fl, &self.selection, d, &mut || project.new_id());
                *self.current_mut() = fl;
            }
            Some(Drag::Endpoint { from, original }) => {
                let mut fl = original.clone();
                let moving: Vec<Item> = fl.walls.iter().filter(|w| w.a.dist(*from) <= EPS || w.b.dist(*from) <= EPS).map(|w| Item::Wall(w.id)).collect();
                let (to, snap) = edit::snap(&fl, raw, &self.project.settings, tol, &moving);
                self.canvas.snap = SnapKind2(snap);
                edit::move_endpoint(&mut fl, *from, to);
                *self.current_mut() = fl;
            }
            Some(Drag::Bend { id }) => {
                let id = *id;
                let grid = self.project.settings.grid_snap.then_some(self.project.settings.grid_step / 2.0);
                let before = self.current().clone();
                if let Some(w) = self.current_mut().walls.iter_mut().find(|w| w.id == id) {
                    let chord = w.a.dist(w.b).max(1.0);
                    let mut sagitta = (raw - w.a).dot(w.dir().perp());
                    if let Some(step) = grid {
                        sagitta = (sagitta / step).round() * step;
                    }
                    w.bulge = if sagitta.abs() < tol { 0.0 } else { (2.0 * sagitta / chord).clamp(-MAX_BULGE, MAX_BULGE) };
                }
                self.keep_openings_after(&before);
            }
            Some(Drag::Shape { id, handle, original }) => {
                let (id, handle) = (*id, *handle);
                let Some(orig_shape) = original.shapes.iter().find(|s| s.id == id).cloned() else { return };
                let (mut target, snap) = edit::snap(original, raw, &self.project.settings, tol, &[Item::Shape(id)]);
                self.canvas.snap = SnapKind2(snap);
                // Shift: çizgi uçlarında yatay/dikey kısıt.
                if ui_shift(&self.canvas) {
                    if let (crate::project::ShapeKind::Line, crate::shapeedit::Handle::Vertex(i)) = (orig_shape.kind, handle) {
                        let other = orig_shape.points[1 - i];
                        target = if (target.x - other.x).abs() > (target.y - other.y).abs() { pt(target.x, other.y) } else { pt(other.x, target.y) };
                    }
                }
                let new_shape = crate::shapeedit::drag(&orig_shape, handle, target);
                let mut fl = original.clone();
                if let Some(s) = fl.shapes.iter_mut().find(|s| s.id == id) {
                    *s = new_shape;
                }
                *self.current_mut() = fl;
            }
            Some(Drag::Box { .. }) | None => {}
        }
    }

    /// Kavis değişince açıklıkları duvar boyuna sığdırır.
    pub(super) fn keep_openings_after(&mut self, before: &Floor) {
        let walls = self.current().walls.clone();
        for o in &mut self.current_mut().openings {
            let (Some(old), Some(new)) = (before.walls.iter().find(|w| w.id == o.wall), walls.iter().find(|w| w.id == o.wall)) else { continue };
            if (old.length() - new.length()).abs() > 1.0 {
                o.offset = o.offset / old.length().max(1.0) * new.length();
            }
        }
    }

    fn end_drag(&mut self, raw: Pt, shift: bool) {
        match self.canvas.drag.take() {
            Some(Drag::Bend { .. }) => {
                let before = self.committed_floor();
                let floor = self.floor;
                edit::sync_rooms(&mut self.project, floor, &before);
                self.commit();
            }
            Some(Drag::Move { original, .. } | Drag::Endpoint { original, .. }) => {
                let floor = self.floor;
                edit::sync_rooms(&mut self.project, floor, &original);
                self.commit();
            }
            Some(Drag::Shape { .. }) => {
                self.commit();
            }
            Some(Drag::Box { start }) => {
                let found = edit::items_in_rect(self.current(), start, raw);
                if !shift {
                    self.selection.clear();
                }
                for i in found {
                    if !self.selection.contains(&i) {
                        self.selection.push(i);
                    }
                }
            }
            _ => {}
        }
    }

    fn click_select(&mut self, raw: Pt, tol: f64, shift: bool) {
        let hit = edit::hit_test(self.current(), raw, tol);
        match hit {
            Some(item) if shift => {
                if let Some(i) = self.selection.iter().position(|x| *x == item) {
                    self.selection.remove(i);
                } else {
                    self.selection.push(item);
                }
            }
            Some(item) => {
                self.selection = vec![item];
                self.right_tab = super::RightTab::Properties;
            }
            None if !shift => self.selection.clear(),
            None => {}
        }
    }

    fn fit(&mut self, rect: Rect) {
        let b = self.current().bounds();
        if b.is_valid() && b.width() > 1.0 {
            self.camera.center = b.center();
            self.camera.zoom = ((rect.width() as f64 - 40.0) / (b.width() + 3500.0)).min((rect.height() as f64 - 40.0) / (b.height() + 3500.0)).clamp(0.003, 1.0);
        } else {
            self.camera.center = pt(5000.0, 4000.0);
            self.camera.zoom = Camera2D::BASE;
        }
    }

    pub(super) fn canvas_ui(&mut self, ui: &mut egui::Ui) {
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let rect = response.rect;
        self.canvas.rect = Some(rect);
        if self.camera.fit_requested && rect.width() > 50.0 {
            self.fit(rect);
            self.camera.fit_requested = false;
        }
        let shift = ui.input(|i| i.modifiers.shift);
        // Yakınlaştırma: imleç altındaki nokta sabit kalır.
        if let Some(hover) = response.hover_pos() {
            let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            let factor = (scroll as f64 * 0.0025).exp() * pinch as f64;
            if (factor - 1.0).abs() > 1e-4 {
                let before = View { cam: self.camera, rect, dark: self.dark }.world(hover);
                self.camera.zoom = (self.camera.zoom * factor).clamp(0.003, 2.0);
                let after = View { cam: self.camera, rect, dark: self.dark }.world(hover);
                self.camera.center = self.camera.center + (before - after);
            }
        }
        // Dokunmatik: iki parmakla kaydırma (yakınlaştırma yukarıda `zoom_delta` ile).
        if let Some(t) = ui.input(|i| i.multi_touch()) {
            self.camera.center = self.camera.center - pt(t.translation_delta.x as f64, t.translation_delta.y as f64) * (1.0 / self.camera.zoom);
        }
        if response.dragged_by(PointerButton::Middle) || (response.dragged_by(PointerButton::Secondary) && !self.canvas.dragging()) {
            let d = response.drag_delta();
            self.camera.center = self.camera.center - pt(d.x as f64, d.y as f64) * (1.0 / self.camera.zoom);
        }

        let view = View { cam: self.camera, rect, dark: self.dark };
        let tol = 9.0 / self.camera.zoom;
        let pointer = response.interact_pointer_pos().or_else(|| response.hover_pos());
        let mut raw = self.canvas.cursor;
        if let Some(p) = pointer {
            raw = view.world(p);
            let drawing_tool = !matches!(self.tool, Tool::Select | Tool::Pan | Tool::Trim | Tool::Extend | Tool::Fillet | Tool::Chamfer | Tool::Corner | Tool::Opening(_));
            if drawing_tool {
                let (q, k) = edit::snap(self.current(), raw, &self.project.settings, tol, &[]);
                self.canvas.cursor = self.ortho(q, shift);
                self.canvas.snap = SnapKind2(k);
            } else {
                self.canvas.cursor = raw;
                self.canvas.snap = SnapKind2(SnapKind::None);
            }
        }
        let cursor = self.canvas.cursor;

        if response.drag_started_by(PointerButton::Primary) {
            let origin = ui.input(|i| i.pointer.press_origin()).map_or(raw, |p| view.world(p));
            self.start_drag(origin, tol, shift);
        }
        self.canvas.shift_down = shift;
        if response.dragged_by(PointerButton::Primary) {
            self.update_drag(raw, tol, response.drag_delta());
        }
        if response.drag_stopped_by(PointerButton::Primary) {
            self.end_drag(raw, shift);
        }
        if response.clicked() {
            match self.tool {
                Tool::Select => self.click_select(raw, tol, shift),
                Tool::Pan => {}
                Tool::Trim | Tool::Extend | Tool::Fillet | Tool::Chamfer | Tool::Corner | Tool::Opening(_) => self.click_point(raw, tol),
                _ if !self.canvas.typed.is_empty() && self.accepts_size() => self.submit_typed(),
                _ => self.click_point(cursor, tol),
            }
        }
        if response.double_clicked() && self.tool == Tool::Polygon {
            self.finish_polygon();
        }
        // Sağ tık menüsü (çizim sürerken sağ tık çizimi bitirir/iptal eder).
        if !self.canvas.busy() {
            if response.secondary_clicked() {
                self.context_select(edit::hit_test(self.current(), raw, tol));
            }
            response.context_menu(|ui| self.plan_context_menu(ui));
        }
        if response.secondary_clicked() {
            if self.tool == Tool::Polygon {
                self.finish_polygon();
            }
            self.canvas.points.clear();
        }
        // Kütüphaneden sürükle-bırak.
        if let Some(tool) = response.dnd_release_payload::<Tool>() {
            let previous = self.tool;
            self.tool = *tool;
            if let Some(p) = ui.input(|i| i.pointer.latest_pos()) {
                self.click_point(view.world(p), tol);
            }
            self.tool = previous;
        }

        // ---------------------------------------------------------- Çizim
        painter.rect_filled(rect, 0.0, if view.dark { Color32::from_rgb(24, 27, 33) } else { Color32::from_rgb(250, 251, 252) });
        if self.project.settings.grid_visible {
            paint_grid(&painter, &view, self.project.settings.grid_step, self.project.settings.grid_color, self.project.settings.grid_opacity);
        }
        let opt = DrawOptions {
            furniture: self.layers.furniture,
            columns: self.layers.columns,
            beams: self.layers.beams,
            labels: self.layers.labels,
            room_fill: self.layers.room_fill,
            auto_dims: self.layers.dims,
            user_dims: true,
            opening_codes: false,
            unit: self.unit(),
            scale: None,
        };
        // Alt katın silueti.
        if self.floor > 0 {
            for w in &self.project.floors[self.floor - 1].walls {
                painter.line_segment([view.screen(w.a), view.screen(w.b)], Stroke::new(1.0_f32, if view.dark { Color32::from_rgb(78, 84, 96) } else { Color32::from_rgb(190, 195, 205) }));
            }
        }
        paint_prims(&painter, &view, &drawing::plan(self.current(), &self.project.textures, &opt));
        self.paint_overlay(ui, &painter, &view, raw, response.hovered() || response.dnd_hover_payload::<Tool>().is_some());

        if self.current().walls.is_empty() && self.current().shapes.is_empty() && self.canvas.points.is_empty() {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Boş kat\nSoldan “Plan oluştur”a basın veya W ile duvar çizin",
                FontId::proportional(16.0),
                if view.dark { Color32::from_rgb(140, 150, 168) } else { Color32::from_rgb(130, 140, 155) },
            );
        }
        painter.text(rect.left_top() + egui::vec2(8.0, 6.0), egui::Align2::LEFT_TOP, format!("{} · {}", self.current().name, self.tool.label()), FontId::proportional(13.0), if view.dark { Color32::from_rgb(204, 212, 224) } else { Color32::from_rgb(60, 70, 85) });
        painter.text(rect.left_bottom() + egui::vec2(8.0, -6.0), egui::Align2::LEFT_BOTTOM, self.tool.hint(), FontId::proportional(12.0), if view.dark { Color32::from_rgb(146, 156, 172) } else { Color32::from_rgb(110, 120, 135) });
    }

    fn paint_overlay(&mut self, ui: &egui::Ui, painter: &egui::Painter, view: &View, raw: Pt, hovered: bool) {
        let outline = |pts: &[Pt], closed: bool, s: Stroke| {
            let p: Vec<Pos2> = pts.iter().map(|p| view.screen(*p)).collect();
            painter.add(if closed { EShape::closed_line(p, s) } else { EShape::line(p, s) });
        };
        let floor = self.current();
        let stroke = Stroke::new(2.0_f32, SELECT);
        for item in &self.selection {
            match *item {
                Item::Wall(id) => {
                    if let Some(w) = floor.wall(id) {
                        outline(&w.polygon(0.0), true, stroke);
                        let middle = view.screen(w.point_at(w.length() / 2.0));
                        let diamond = vec![middle + egui::vec2(0.0, -7.0), middle + egui::vec2(7.0, 0.0), middle + egui::vec2(0.0, 7.0), middle + egui::vec2(-7.0, 0.0)];
                        painter.add(EShape::convex_polygon(diamond, theme_color([255, 255, 255], view.dark), stroke));
                        for end in [w.a, w.b] {
                            painter.circle(view.screen(end), 5.0, theme_color([255, 255, 255], view.dark), stroke);
                        }
                        let label = match w.radius() {
                            Some(r) => format!("{} · R {}", self.unit().format(w.length()), self.unit().format(r)),
                            None => self.unit().format(w.length()),
                        };
                        painter.text(middle - egui::vec2(0.0, 18.0), egui::Align2::CENTER_CENTER, label, FontId::proportional(13.0), SELECT);
                    }
                }
                _ => {
                    let pts = edit::item_points(floor, *item);
                    match pts.len() {
                        0 => {}
                        2 => outline(&pts, false, Stroke::new(4.0_f32, SELECT)),
                        _ => outline(&pts, true, stroke),
                    }
                    if let (Item::Shape(id), [_]) = (*item, &self.selection[..]) {
                        if let Some(s) = floor.shapes.iter().find(|s| s.id == id) {
                            let white = theme_color([255, 255, 255], view.dark);
                            for (h, p) in crate::shapeedit::handles(s) {
                                let c = view.screen(p);
                                match h {
                                    crate::shapeedit::Handle::Edge(_) => {
                                        let d = vec![c + egui::vec2(0.0, -6.0), c + egui::vec2(6.0, 0.0), c + egui::vec2(0.0, 6.0), c + egui::vec2(-6.0, 0.0)];
                                        painter.add(EShape::convex_polygon(d, white, stroke));
                                    }
                                    _ => {
                                        painter.rect(Rect::from_center_size(c, egui::vec2(10.0, 10.0)), 1.0, white, stroke, egui::StrokeKind::Inside);
                                    }
                                }
                            }
                            let unit = self.unit();
                            let (label, at) = match s.kind {
                                crate::project::ShapeKind::Line => (unit.format(s.points[0].dist(s.points[1])), s.points[0].lerp(s.points[1], 0.5)),
                                crate::project::ShapeKind::Circle => (format!("R {}", unit.format(s.points[0].dist(s.points[1]))), s.points[0]),
                                crate::project::ShapeKind::Polygon => match crate::shapeedit::rect_size(s) {
                                    Some((w, h)) => (format!("{} × {}", unit.format(w), unit.format(h)), crate::geometry::centroid(&s.points)),
                                    None => (format!("{:.2} m²", crate::geometry::area(&s.points) / 1e6), crate::geometry::centroid(&s.points)),
                                },
                            };
                            painter.text(view.screen(at) - egui::vec2(0.0, 16.0), egui::Align2::CENTER_CENTER, label, FontId::proportional(13.0), SELECT);
                        }
                    }
                }
            }
        }
        if let Some(Drag::Box { start }) = &self.canvas.drag {
            let r = Rect::from_two_pos(view.screen(*start), view.screen(raw));
            painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(40, 120, 220, 30));
            painter.rect_stroke(r, 0.0, Stroke::new(1.0_f32, Color32::from_rgb(40, 120, 220)), egui::StrokeKind::Inside);
        }
        // Ölçü yazılmışsa önizleme o ölçüyü gösterir.
        let typed_point = if self.canvas.typed.is_empty() { None } else { self.typed_target().ok() };
        let cursor = typed_point.unwrap_or(self.canvas.cursor);
        let preview = Stroke::new(1.5_f32, Color32::from_rgb(30, 130, 90));
        let pts = &self.canvas.points;
        if let Some(&last) = pts.last() {
            match self.tool {
                Tool::Wall | Tool::Line => {
                    outline(&[last, cursor], false, preview);
                    painter.text(view.screen(last.lerp(cursor, 0.5)) - egui::vec2(0.0, 12.0), egui::Align2::CENTER_CENTER, self.unit().format(last.dist(cursor)), FontId::proportional(13.0), preview.color);
                }
                Tool::Rectangle | Tool::Square => {
                    let mut b = cursor;
                    if self.tool == Tool::Square {
                        let s = (b.x - last.x).abs().max((b.y - last.y).abs());
                        b = last + pt(s * (b.x - last.x).signum(), s * (b.y - last.y).signum());
                    }
                    outline(&[last, pt(b.x, last.y), b, pt(last.x, b.y)], true, preview);
                    let size = format!("{} × {}", self.unit().format((b.x - last.x).abs()), self.unit().format((b.y - last.y).abs()));
                    painter.text(view.screen(b) + egui::vec2(12.0, 12.0), egui::Align2::LEFT_TOP, size, FontId::proportional(13.0), preview.color);
                }
                Tool::CircleWall => {
                    painter.circle_stroke(view.screen(last), (last.dist(cursor) * view.cam.zoom) as f32, preview);
                    outline(&[last, cursor], false, preview);
                    painter.text(view.screen(last.lerp(cursor, 0.5)) - egui::vec2(0.0, 12.0), egui::Align2::CENTER_CENTER, format!("R {}", self.unit().format(last.dist(cursor))), FontId::proportional(13.0), preview.color);
                }
                Tool::ArcWall => {
                    if let [a, b] = pts[..] {
                        let mut w = Wall::straight(0, a, b, 0.0, WallKind::Interior);
                        w.bulge = bulge_through(a, b, cursor);
                        outline(&w.path(), false, preview);
                        if let Some(r) = w.radius() {
                            painter.text(view.screen(cursor) - egui::vec2(0.0, 14.0), egui::Align2::CENTER_CENTER, format!("R {}", self.unit().format(r)), FontId::proportional(13.0), preview.color);
                        }
                    } else {
                        outline(&[last, cursor], false, preview);
                        painter.text(view.screen(last.lerp(cursor, 0.5)) - egui::vec2(0.0, 12.0), egui::Align2::CENTER_CENTER, self.unit().format(last.dist(cursor)), FontId::proportional(13.0), preview.color);
                    }
                }
                Tool::Circle => {
                    painter.circle_stroke(view.screen(last), (last.dist(cursor) * view.cam.zoom) as f32, preview);
                }
                Tool::Beam => {
                    if last.dist(cursor) > 1.0 {
                        let f = crate::structure::make_beam(0, last, cursor, &self.project.structure);
                        outline(&f.corners().to_vec(), true, preview);
                        painter.text(view.screen(last.lerp(cursor, 0.5)) - egui::vec2(0.0, 14.0), egui::Align2::CENTER_CENTER, self.unit().format(last.dist(cursor)), FontId::proportional(13.0), preview.color);
                    }
                }
                Tool::Polygon => {
                    let mut all = pts.clone();
                    all.push(cursor);
                    outline(&all, false, preview);
                }
                Tool::Angle => {
                    if pts.len() == 3 {
                        let mut prims = Vec::new();
                        drawing::angle_dimension(pts[0], pts[1], pts[2], pts[0].dist(cursor).max(150.0), None, &mut prims);
                        paint_prims(painter, view, &prims);
                    } else if pts.len() >= 2 {
                        outline(&[pts[1], pts[0], cursor], false, preview);
                    } else {
                        outline(&[last, cursor], false, preview);
                    }
                }
                Tool::Dimension => {
                    if pts.len() == 2 {
                        let offset = (cursor - pts[0]).dot((pts[1] - pts[0]).norm().perp());
                        let mut prims = Vec::new();
                        drawing::dimension(pts[0], pts[1], offset, self.unit(), None, &mut prims);
                        paint_prims(painter, view, &prims);
                    } else {
                        outline(&[last, cursor], false, preview);
                    }
                }
                _ => {}
            }
        }
        if self.accepts_size() {
            let unit = self.unit().label();
            let text = if !self.canvas.typed.is_empty() {
                format!("{}| {unit}   Enter: uygula", self.canvas.typed)
            } else {
                match self.tool {
                    Tool::Rectangle => format!("genişlik;yükseklik yazın ({unit})"),
                    Tool::CircleWall | Tool::Circle => format!("yarıçap yazın ({unit})"),
                    Tool::ArcWall if pts.len() == 2 => format!("yarıçap yazın ({unit})"),
                    _ => format!("boy yazın ({unit})"),
                }
            };
            let galley = painter.layout_no_wrap(text, FontId::proportional(13.0), theme_color([30, 36, 46], view.dark));
            let at = view.screen(self.canvas.cursor) + egui::vec2(16.0, 18.0);
            let at = at.min(view.rect.max - galley.size() - egui::vec2(10.0, 8.0));
            let frame = Rect::from_min_size(at, galley.size()).expand(5.0);
            painter.rect_filled(frame, 4.0, theme_color([255, 255, 255], view.dark));
            painter.rect_stroke(frame, 4.0, Stroke::new(1.0_f32, if self.canvas.typed.is_empty() { Color32::from_gray(150) } else { SELECT }), egui::StrokeKind::Middle);
            painter.galley(at, galley, Color32::PLACEHOLDER);
        }
        let dragged = egui::DragAndDrop::payload::<Tool>(ui.ctx()).map(|t| *t);
        let tool = dragged.unwrap_or(self.tool);
        if hovered {
            match tool {
                Tool::Furniture(kind) => {
                    let (at, rot) = crate::mep::wall_snap(self.current(), kind, cursor).unwrap_or((cursor, self.canvas.ghost_rot));
                    let f = Furniture::new(0, kind, at, rot);
                    for g in f.glyphs() {
                        match g {
                            Glyph::Poly(p, _) => outline(&p.into_iter().map(|p| f.world(p)).collect::<Vec<_>>(), true, preview),
                            Glyph::Line(a, b) => outline(&[f.world(a), f.world(b)], false, preview),
                            Glyph::Circle(c, r) => {
                                painter.circle_stroke(view.screen(f.world(c)), (r * view.cam.zoom) as f32, preview);
                            }
                        }
                    }
                }
                Tool::Column => {
                    let s = &self.project.structure;
                    let f = crate::structure::make_column(0, cursor, self.canvas.ghost_rot, s, 0.0);
                    outline(&f.corners().to_vec(), true, preview);
                    outline(&[f.corners()[0], f.corners()[2]], false, preview);
                    outline(&[f.corners()[1], f.corners()[3]], false, preview);
                }
                Tool::Opening(kind) => {
                    let width = kind.defaults().0;
                    if let Some((id, _)) = edit::nearest_wall_offset(floor, raw, width, 600.0) {
                        if let Some(w) = floor.wall(id) {
                            let o = Opening::new(0, id, offset_for(w, raw, width), kind);
                            let (a, b) = o.endpoints(w);
                            let bad = placement_error(&o, w, &floor.walls, &floor.openings).is_some();
                            outline(&[a, b], false, Stroke::new(6.0_f32, if bad { Color32::RED } else { Color32::from_rgb(30, 150, 90) }));
                        }
                    }
                }
                _ => {}
            }
        }
        if self.canvas.snap.0 != SnapKind::None && !matches!(self.tool, Tool::Select | Tool::Pan) && hovered {
            let c = view.screen(cursor);
            let s = Stroke::new(1.5_f32, SELECT);
            match self.canvas.snap.0 {
                SnapKind::Endpoint => {
                    painter.rect_stroke(Rect::from_center_size(c, egui::vec2(10.0, 10.0)), 0.0, s, egui::StrokeKind::Middle);
                }
                SnapKind::Midpoint => {
                    painter.add(EShape::closed_line(vec![c + egui::vec2(0.0, -6.0), c + egui::vec2(6.0, 5.0), c + egui::vec2(-6.0, 5.0)], s));
                }
                _ => {
                    painter.line_segment([c - egui::vec2(6.0, 6.0), c + egui::vec2(6.0, 6.0)], s);
                    painter.line_segment([c - egui::vec2(6.0, -6.0), c + egui::vec2(6.0, -6.0)], s);
                }
            }
        }
    }
}
