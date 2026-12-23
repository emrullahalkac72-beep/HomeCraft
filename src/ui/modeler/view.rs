//! 3B modelleme görünümü: kamera matematiği, standart görünümler, yön göstergesi ve dönüşüm tutamaçları.

use crate::renderer_3d::{Camera, NEAR, ORTHO_BACK, ORTHO_DEPTH};
use crate::solid::{csg, P3};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use std::f64::consts::{FRAC_PI_2, PI};

/// Kullanıcı eksenleri (Y plandaki gibi yukarı artar): dünya yönleri.
pub const USER_AXES: [P3; 3] = [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]];
pub const AXIS_NAMES: [&str; 3] = ["X", "Y", "Z"];
pub const AXIS_COLORS: [Color32; 3] = [Color32::from_rgb(226, 72, 72), Color32::from_rgb(84, 190, 90), Color32::from_rgb(70, 124, 236)];
const HOT: Color32 = Color32::from_rgb(255, 214, 64);

pub fn norm(v: P3) -> P3 {
    csg::mul(v, 1.0 / csg::len(v).max(1e-12))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool3 {
    Select,
    Move,
    Rotate,
    Scale,
}

impl Tool3 {
    pub const ALL: [Tool3; 4] = [Tool3::Select, Tool3::Move, Tool3::Rotate, Tool3::Scale];
    pub fn label(self) -> &'static str {
        match self {
            Tool3::Select => "Seç",
            Tool3::Move => "Taşı",
            Tool3::Rotate => "Döndür",
            Tool3::Scale => "Ölçekle",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Tool3::Select => "Q",
            Tool3::Move => "W",
            Tool3::Rotate => "E",
            Tool3::Scale => "R",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StdView {
    Persp,
    Front,
    Back,
    Left,
    Right,
    Top,
    Bottom,
}

impl StdView {
    pub const ALL: [StdView; 7] = [StdView::Persp, StdView::Front, StdView::Back, StdView::Left, StdView::Right, StdView::Top, StdView::Bottom];
    pub fn label(self) -> &'static str {
        match self {
            StdView::Persp => "Perspektif",
            StdView::Front => "Ön",
            StdView::Back => "Arka",
            StdView::Left => "Sol",
            StdView::Right => "Sağ",
            StdView::Top => "Üst",
            StdView::Bottom => "Alt",
        }
    }
    pub fn apply(self, cam: &mut Camera) {
        let (yaw, pitch, ortho) = match self {
            StdView::Persp => (-0.6, 0.55, false),
            StdView::Front => (0.0, 0.0, true),
            StdView::Back => (PI, 0.0, true),
            StdView::Right => (-FRAC_PI_2, 0.0, true),
            StdView::Left => (FRAC_PI_2, 0.0, true),
            StdView::Top => (0.0, FRAC_PI_2 - 1e-3, true),
            StdView::Bottom => (0.0, -FRAC_PI_2 + 1e-3, true),
        };
        cam.yaw = yaw;
        cam.pitch = pitch;
        cam.ortho = ortho;
    }
    /// Kameranın şu an hangi standart görünümde olduğu.
    pub fn of(cam: &Camera) -> Option<StdView> {
        let yaw = cam.yaw.rem_euclid(2.0 * PI);
        let near = |a: f64, b: f64| (a - b).abs() < 1e-2 || (a - b - 2.0 * PI).abs() < 1e-2 || (a - b + 2.0 * PI).abs() < 1e-2;
        if cam.pitch > FRAC_PI_2 - 0.01 {
            return Some(StdView::Top);
        }
        if cam.pitch < -FRAC_PI_2 + 0.01 {
            return Some(StdView::Bottom);
        }
        if cam.pitch.abs() < 1e-2 {
            for (v, a) in [(StdView::Front, 0.0), (StdView::Back, PI), (StdView::Right, 3.0 * FRAC_PI_2), (StdView::Left, FRAC_PI_2)] {
                if near(yaw, a) {
                    return Some(v);
                }
            }
        }
        None
    }
}

#[derive(Clone, Copy)]
pub struct View {
    pub cam: Camera,
    pub rect: Rect,
}

impl View {
    pub fn fwd(&self) -> P3 {
        let f = self.cam.forward();
        [f.x, f.y, f.z]
    }
    pub fn right(&self) -> P3 {
        norm(csg::cross([0.0, 0.0, 1.0], self.fwd()))
    }
    pub fn up(&self) -> P3 {
        csg::cross(self.fwd(), self.right())
    }
    pub fn focal(&self) -> f64 {
        self.rect.height().max(1.0) as f64 / (2.0 * (45.0f64.to_radians() / 2.0).tan())
    }
    /// Ortografik görünümde piksel başına düşen büyütme.
    pub fn k(&self) -> f64 {
        self.focal() / self.cam.dist.max(1.0)
    }
    pub fn eye(&self) -> P3 {
        let e = self.cam.eye();
        [e.x, e.y, e.z]
    }
    pub fn target(&self) -> P3 {
        [self.cam.target.x, self.cam.target.y, self.cam.target.z]
    }

    /// Ekran noktasından geçen ışın: (başlangıç, birim yön).
    pub fn ray(&self, p: Pos2) -> (P3, P3) {
        let (f, right, up) = (self.fwd(), self.right(), self.up());
        let c = self.rect.center();
        let (px, py) = ((p.x - c.x) as f64, (c.y - p.y) as f64);
        if self.cam.ortho {
            let k = self.k();
            let o = csg::add(self.target(), csg::add(csg::mul(right, px / k), csg::mul(up, py / k)));
            (csg::sub(o, csg::mul(f, self.cam.dist + ORTHO_BACK)), f)
        } else {
            let focal = self.focal();
            (self.eye(), norm(csg::add(f, csg::add(csg::mul(right, px / focal), csg::mul(up, py / focal)))))
        }
    }

    /// Dünya noktasının ekran konumu ve derinliği.
    pub fn project(&self, w: P3) -> Option<(Pos2, f64)> {
        let (f, right, up) = (self.fwd(), self.right(), self.up());
        let c = self.rect.center();
        if self.cam.ortho {
            let d = csg::sub(w, self.target());
            let k = self.k();
            Some((Pos2::new(c.x + (csg::dot(d, right) * k) as f32, c.y - (csg::dot(d, up) * k) as f32), csg::dot(d, f)))
        } else {
            let d = csg::sub(w, self.eye());
            let z = csg::dot(d, f);
            if z < NEAR {
                return None;
            }
            let focal = self.focal();
            Some((Pos2::new(c.x + (csg::dot(d, right) * focal / z) as f32, c.y - (csg::dot(d, up) * focal / z) as f32), z))
        }
    }

    /// Bir noktada piksel başına dünya uzunluğu (mm).
    pub fn mm_per_px(&self, at: P3) -> f64 {
        if self.cam.ortho {
            1.0 / self.k()
        } else {
            csg::dot(csg::sub(at, self.eye()), self.fwd()).max(NEAR) / self.focal()
        }
    }

    /// Çizicinin derinlik belleğiyle aynı ölçüde derinlik.
    pub fn render_depth(&self, w: P3) -> f64 {
        if self.cam.ortho {
            let z = csg::dot(csg::sub(w, self.target()), self.fwd()) + self.cam.dist + ORTHO_BACK;
            ((ORTHO_DEPTH - z) / ORTHO_DEPTH).max(1e-6)
        } else {
            1.0 / csg::dot(csg::sub(w, self.eye()), self.fwd()).max(1.0)
        }
    }

    /// Yüzey normali kameraya bakıyor mu (yüz ön yüz mü)?
    pub fn faces_camera(&self, center: P3, normal: P3) -> bool {
        let to_eye = if self.cam.ortho { csg::mul(self.fwd(), -1.0) } else { csg::sub(self.eye(), center) };
        csg::dot(normal, to_eye) > 0.0
    }
}

pub fn seg_dist(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let l2 = ab.length_sq();
    let t = if l2 < 1e-6 { 0.0 } else { ((p - a).dot(ab) / l2).clamp(0.0, 1.0) };
    (a + ab * t - p).length()
}

// ------------------------------------------------------------------ Yön göstergesi

/// Sağ üstteki yön göstergesi. Bir eksene tıklanırsa o yönden bakan görünümü verir.
pub fn orientation_widget(painter: &egui::Painter, view: &View, center: Pos2, pointer: Option<Pos2>, dark: bool) -> Option<StdView> {
    let r = 34.0f32;
    let (right, up, f) = (view.right(), view.up(), view.fwd());
    let ink = if dark { Color32::from_rgb(210, 216, 228) } else { Color32::from_rgb(40, 44, 52) };
    painter.circle_filled(center, r + 18.0, Color32::from_rgba_unmultiplied(if dark { 20 } else { 255 }, if dark { 24 } else { 255 }, if dark { 30 } else { 255 }, 110));
    struct Item {
        screen: Pos2,
        depth: f64,
        axis: usize,
        positive: bool,
    }
    let mut items = Vec::new();
    for axis in 0..3 {
        for positive in [true, false] {
            let d = csg::mul(USER_AXES[axis], if positive { 1.0 } else { -1.0 });
            items.push(Item { screen: center + egui::vec2(csg::dot(d, right) as f32 * r, -(csg::dot(d, up) as f32) * r), depth: csg::dot(d, f), axis, positive });
        }
    }
    items.sort_by(|a, b| b.depth.total_cmp(&a.depth));
    let mut hit = None;
    for it in &items {
        let color = AXIS_COLORS[it.axis];
        let radius = if it.positive { 9.0 } else { 6.0 };
        let hovered = pointer.is_some_and(|p| (p - it.screen).length() < radius + 2.0);
        if it.positive {
            painter.line_segment([center, it.screen], Stroke::new(2.0_f32, color));
        }
        let fill = if it.positive { color } else { Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 90) };
        painter.circle_filled(it.screen, radius + if hovered { 2.0 } else { 0.0 }, if hovered { HOT } else { fill });
        if it.positive {
            painter.text(it.screen, egui::Align2::CENTER_CENTER, AXIS_NAMES[it.axis], egui::FontId::proportional(11.0), Color32::WHITE);
        }
        if hovered {
            // Kullanıcı ekseni -> dünya yönü; kamera o yönden bakar.
            let dir = csg::mul(USER_AXES[it.axis], if it.positive { 1.0 } else { -1.0 });
            hit = Some(match (it.axis, dir) {
                (2, d) if d[2] > 0.0 => StdView::Top,
                (2, _) => StdView::Bottom,
                (0, d) if d[0] > 0.0 => StdView::Right,
                (0, _) => StdView::Left,
                (_, d) if d[1] > 0.0 => StdView::Front,
                _ => StdView::Back,
            });
        }
    }
    painter.text(center + egui::vec2(0.0, r + 28.0), egui::Align2::CENTER_CENTER, if view.cam.ortho { "Ortografik" } else { "Perspektif" }, egui::FontId::proportional(11.0), ink);
    hit
}

// ------------------------------------------------------------------ Dönüşüm tutamaçları

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Handle {
    Axis(usize),
    Plane(usize),
    Ring(usize),
    Uniform,
}

#[derive(Clone, Copy)]
pub struct Gizmo {
    pub tool: Tool3,
    pub pivot: P3,
    pub dirs: [P3; 3],
    /// Dönme halkaları (çoklu seçimde yalnız Z).
    pub rings: [bool; 3],
    pub scale_axes: bool,
}

const PX: f64 = 96.0;

impl Gizmo {
    pub fn len(&self, view: &View) -> f64 {
        view.mm_per_px(self.pivot) * PX
    }
    fn tip(&self, view: &View, i: usize) -> P3 {
        csg::add(self.pivot, csg::mul(self.dirs[i], self.len(view)))
    }
    fn plane_quad(&self, view: &View, i: usize) -> [P3; 4] {
        let l = self.len(view);
        let (a, b) = (self.dirs[(i + 1) % 3], self.dirs[(i + 2) % 3]);
        let p = |s: f64, t: f64| csg::add(self.pivot, csg::add(csg::mul(a, l * s), csg::mul(b, l * t)));
        [p(0.28, 0.28), p(0.58, 0.28), p(0.58, 0.58), p(0.28, 0.58)]
    }
    fn ring_points(&self, view: &View, i: usize) -> Vec<P3> {
        let n = self.dirs[i];
        let (a, b) = basis(n);
        let r = self.len(view) * 0.85;
        (0..=64).map(|k| k as f64 / 64.0 * 2.0 * PI).map(|t| csg::add(self.pivot, csg::add(csg::mul(a, r * t.cos()), csg::mul(b, r * t.sin())))).collect()
    }

    pub fn hit(&self, view: &View, p: Pos2) -> Option<Handle> {
        let proj = |w: P3| view.project(w).map(|x| x.0);
        let origin = proj(self.pivot)?;
        let mut best: Option<(Handle, f32)> = None;
        let mut offer = |h: Handle, d: f32, limit: f32| {
            if d <= limit && best.is_none_or(|b| d < b.1) {
                best = Some((h, d));
            }
        };
        match self.tool {
            Tool3::Select => {}
            Tool3::Move => {
                for i in 0..3 {
                    let q = self.plane_quad(view, i).map(proj);
                    if let [Some(a), Some(b), Some(c), Some(d)] = q {
                        if in_quad(p, [a, b, c, d]) {
                            offer(Handle::Plane(i), 0.0, 1.0);
                        }
                    }
                    if let Some(t) = proj(self.tip(view, i)) {
                        offer(Handle::Axis(i), seg_dist(p, origin, t), 8.0);
                    }
                }
            }
            Tool3::Scale => {
                if self.scale_axes {
                    for i in 0..3 {
                        if let Some(t) = proj(self.tip(view, i)) {
                            offer(Handle::Axis(i), seg_dist(p, origin, t), 8.0);
                        }
                    }
                }
                offer(Handle::Uniform, (p - origin).length(), 11.0);
            }
            Tool3::Rotate => {
                for i in 0..3 {
                    if !self.rings[i] {
                        continue;
                    }
                    let pts: Vec<Option<Pos2>> = self.ring_points(view, i).into_iter().map(proj).collect();
                    for w in pts.windows(2) {
                        if let [Some(a), Some(b)] = w {
                            offer(Handle::Ring(i), seg_dist(p, *a, *b), 7.0);
                        }
                    }
                }
            }
        }
        best.map(|b| b.0)
    }

    pub fn draw(&self, painter: &egui::Painter, view: &View, hover: Option<Handle>, active: Option<Handle>) {
        let proj = |w: P3| view.project(w).map(|x| x.0);
        let Some(origin) = proj(self.pivot) else { return };
        let lit = |h: Handle| active == Some(h) || (active.is_none() && hover == Some(h));
        match self.tool {
            Tool3::Select => {}
            Tool3::Move | Tool3::Scale => {
                for i in 0..3 {
                    if self.tool == Tool3::Scale && !self.scale_axes {
                        continue;
                    }
                    let Some(t) = proj(self.tip(view, i)) else { continue };
                    let color = if lit(Handle::Axis(i)) { HOT } else { AXIS_COLORS[i] };
                    painter.line_segment([origin, t], Stroke::new(if lit(Handle::Axis(i)) { 4.0_f32 } else { 2.5 }, color));
                    if self.tool == Tool3::Move {
                        let d = (t - origin).normalized();
                        let n = egui::vec2(-d.y, d.x);
                        painter.add(egui::Shape::convex_polygon(vec![t + d * 14.0, t + n * 5.0, t - n * 5.0], color, Stroke::NONE));
                    } else {
                        painter.rect_filled(Rect::from_center_size(t, egui::vec2(10.0, 10.0)), 1.0, color);
                    }
                }
                if self.tool == Tool3::Move {
                    for i in 0..3 {
                        let q = self.plane_quad(view, i).map(proj);
                        if let [Some(a), Some(b), Some(c), Some(d)] = q {
                            let col = AXIS_COLORS[i];
                            let fill = if lit(Handle::Plane(i)) { Color32::from_rgba_unmultiplied(255, 214, 64, 150) } else { Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 80) };
                            painter.add(egui::Shape::convex_polygon(vec![a, b, c, d], fill, Stroke::new(1.0_f32, col)));
                        }
                    }
                } else {
                    let h = lit(Handle::Uniform);
                    painter.rect_filled(Rect::from_center_size(origin, egui::vec2(14.0, 14.0)), 2.0, if h { HOT } else { Color32::from_gray(225) });
                    painter.rect_stroke(Rect::from_center_size(origin, egui::vec2(14.0, 14.0)), 2.0, Stroke::new(1.0_f32, Color32::from_gray(60)), egui::StrokeKind::Middle);
                }
            }
            Tool3::Rotate => {
                for i in 0..3 {
                    if !self.rings[i] {
                        continue;
                    }
                    let pts: Vec<Pos2> = self.ring_points(view, i).into_iter().filter_map(proj).collect();
                    let color = if lit(Handle::Ring(i)) { HOT } else { AXIS_COLORS[i] };
                    painter.add(egui::Shape::line(pts, Stroke::new(if lit(Handle::Ring(i)) { 4.0_f32 } else { 2.5 }, color)));
                }
            }
        }
        painter.circle_filled(origin, 3.5, Color32::WHITE);
    }
}

fn in_quad(p: Pos2, q: [Pos2; 4]) -> bool {
    let mut sign = 0.0f32;
    for i in 0..4 {
        let (a, b) = (q[i], q[(i + 1) % 4]);
        let c = (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
        if c != 0.0 {
            if sign != 0.0 && c.signum() != sign {
                return false;
            }
            sign = c.signum();
        }
    }
    true
}

/// `n`ye dik iki birim vektör (a × b = n).
pub fn basis(n: P3) -> (P3, P3) {
    let helper = if n[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
    let a = norm(csg::cross(helper, n));
    let b = csg::cross(n, a);
    (a, b)
}

pub fn rodrigues(v: P3, axis: P3, angle: f64) -> P3 {
    let (s, c) = angle.sin_cos();
    let k = norm(axis);
    csg::add(csg::add(csg::mul(v, c), csg::mul(csg::cross(k, v), s)), csg::mul(k, csg::dot(k, v) * (1.0 - c)))
}

/// Sürükleme başındaki ölçümler.
#[derive(Clone, Copy)]
pub struct Grab {
    pub handle: Handle,
    pub gizmo: Gizmo,
    pub t0: f64,
    pub q0: P3,
    pub a0: f64,
    pub px0: Pos2,
    pub len: f64,
}

#[derive(Clone, Copy, Debug)]
pub enum Xform {
    Move(P3),
    Rotate(usize, P3, f64),
    /// Eksen (veya bütün eksenler), eksen yönü, çarpan.
    Scale(Option<usize>, P3, f64),
}

fn line_param(origin: P3, dir: P3, ray: (P3, P3)) -> Option<f64> {
    let (o, e) = ray;
    let w0 = csg::sub(origin, o);
    let b = csg::dot(dir, e);
    let denom = 1.0 - b * b;
    if denom.abs() < 1e-5 {
        return None;
    }
    Some((b * csg::dot(e, w0) - csg::dot(dir, w0)) / denom)
}

fn plane_hit(point: P3, normal: P3, ray: (P3, P3)) -> Option<P3> {
    let (o, e) = ray;
    let d = csg::dot(e, normal);
    if d.abs() < 0.04 {
        return None;
    }
    let s = csg::dot(csg::sub(point, o), normal) / d;
    Some(csg::add(o, csg::mul(e, s)))
}

fn plane_angle(g: &Gizmo, i: usize, q: P3) -> f64 {
    let (a, b) = basis(g.dirs[i]);
    let d = csg::sub(q, g.pivot);
    csg::dot(d, b).atan2(csg::dot(d, a))
}

pub fn begin_grab(view: &View, gizmo: &Gizmo, handle: Handle, p: Pos2) -> Grab {
    let ray = view.ray(p);
    let mut g = Grab { handle, gizmo: *gizmo, t0: 0.0, q0: gizmo.pivot, a0: 0.0, px0: p, len: gizmo.len(view) };
    match handle {
        Handle::Axis(i) => g.t0 = line_param(gizmo.pivot, gizmo.dirs[i], ray).unwrap_or(0.0),
        Handle::Plane(i) => g.q0 = plane_hit(gizmo.pivot, gizmo.dirs[i], ray).unwrap_or(gizmo.pivot),
        Handle::Ring(i) => g.a0 = plane_hit(gizmo.pivot, gizmo.dirs[i], ray).map_or(0.0, |q| plane_angle(gizmo, i, q)),
        Handle::Uniform => {}
    }
    g
}

/// Sürüklemenin şu anki dönüşümü. `snap` ızgara adımı (varsa); açılar 15° adımlanır.
pub fn grab_xform(view: &View, g: &Grab, p: Pos2, snap: Option<f64>) -> Option<Xform> {
    let ray = view.ray(p);
    let gz = &g.gizmo;
    let sn = |v: f64| snap.map_or(v, |s| (v / s).round() * s);
    match (gz.tool, g.handle) {
        (Tool3::Move, Handle::Axis(i)) => {
            let t = line_param(gz.pivot, gz.dirs[i], ray)?;
            Some(Xform::Move(csg::mul(gz.dirs[i], sn(t - g.t0))))
        }
        (Tool3::Move, Handle::Plane(i)) => {
            let q = plane_hit(gz.pivot, gz.dirs[i], ray)?;
            let d = csg::sub(q, g.q0);
            let (a, b) = (gz.dirs[(i + 1) % 3], gz.dirs[(i + 2) % 3]);
            Some(Xform::Move(csg::add(csg::mul(a, sn(csg::dot(d, a))), csg::mul(b, sn(csg::dot(d, b))))))
        }
        (Tool3::Rotate, Handle::Ring(i)) => {
            let q = plane_hit(gz.pivot, gz.dirs[i], ray)?;
            let mut d = plane_angle(gz, i, q) - g.a0;
            while d > PI {
                d -= 2.0 * PI;
            }
            while d < -PI {
                d += 2.0 * PI;
            }
            if snap.is_some() {
                let step = 15.0f64.to_radians();
                d = (d / step).round() * step;
            }
            Some(Xform::Rotate(i, gz.dirs[i], d))
        }
        (Tool3::Scale, Handle::Axis(i)) => {
            let t = line_param(gz.pivot, gz.dirs[i], ray)?;
            let t0 = if g.t0.abs() < g.len * 0.15 { g.len * 0.15 * g.t0.signum().max(0.0).max(1.0) } else { g.t0 };
            let f = (t / t0).clamp(0.02, 50.0);
            Some(Xform::Scale(Some(i), gz.dirs[i], if snap.is_some() { (f * 10.0).round() / 10.0 } else { f }.max(0.02)))
        }
        (Tool3::Scale, Handle::Uniform) => {
            let d = (p.x - g.px0.x) as f64 - (p.y - g.px0.y) as f64;
            let f = (d * 0.006).exp().clamp(0.02, 50.0);
            Some(Xform::Scale(None, [1.0, 0.0, 0.0], if snap.is_some() { (f * 10.0).round() / 10.0 } else { f }.max(0.02)))
        }
        _ => None,
    }
}

pub fn xform_label(x: &Xform, unit: crate::project::Unit) -> String {
    match x {
        Xform::Move(d) => format!("Taşı: {}", unit.format(csg::len(*d))),
        Xform::Rotate(_, _, a) => format!("Döndür: {:.1}°", a.to_degrees()),
        Xform::Scale(_, _, f) => format!("Ölçek: ×{f:.2}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer_3d::v3;

    fn view(ortho: bool) -> View {
        View { cam: Camera { target: v3(500.0, -300.0, 200.0), yaw: -0.6, pitch: 0.5, dist: 4000.0, walk: false, ortho }, rect: Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 600.0)) }
    }

    #[test]
    fn isin_ve_izdusum_tutarli() {
        for ortho in [false, true] {
            let v = view(ortho);
            let w = [1200.0, 400.0, 900.0];
            let (s, _) = v.project(w).unwrap();
            let (o, d) = v.ray(s);
            // Işın noktaya çok yakın geçmeli.
            let t = csg::dot(csg::sub(w, o), d);
            let miss = csg::len(csg::sub(w, csg::add(o, csg::mul(d, t))));
            assert!(miss < 1.0, "ortho={ortho} miss={miss}");
        }
    }

    #[test]
    fn standart_gorunumler_taninir() {
        let mut cam = view(false).cam;
        for v in [StdView::Front, StdView::Back, StdView::Left, StdView::Right, StdView::Top, StdView::Bottom] {
            v.apply(&mut cam);
            assert!(cam.ortho);
            assert_eq!(StdView::of(&cam), Some(v), "{v:?}");
        }
        StdView::Top.apply(&mut cam);
        let v = View { cam, rect: view(true).rect };
        // Üstten bakışta kullanıcı +X sağa, +Y yukarı (ekranda yukarı) gider.
        let (o, _) = v.project([0.0, 0.0, 0.0]).unwrap();
        let (x, _) = v.project([1000.0, 0.0, 0.0]).unwrap();
        let (y, _) = v.project([0.0, -1000.0, 0.0]).unwrap();
        assert!(x.x > o.x && (x.y - o.y).abs() < 1.0);
        assert!(y.y < o.y && (y.x - o.x).abs() < 1.0);
    }

    #[test]
    fn tutamak_surukleme_hesabi() {
        for ortho in [false, true] {
            let v = view(ortho);
            let g = Gizmo { tool: Tool3::Move, pivot: [0.0, 0.0, 0.0], dirs: USER_AXES, rings: [true; 3], scale_axes: true };
            let a = v.project([0.0, 0.0, 0.0]).unwrap().0;
            let tip = v.project(csg::mul(USER_AXES[0], 800.0)).unwrap().0;
            let h = g.hit(&v, a + (tip - a) * 0.5 / 1.0).unwrap_or(Handle::Uniform);
            assert!(matches!(h, Handle::Axis(0) | Handle::Plane(_)), "{h:?}");
            let grab = begin_grab(&v, &g, Handle::Axis(0), a);
            let Xform::Move(d) = grab_xform(&v, &grab, v.project([700.0, 0.0, 0.0]).unwrap().0, None).unwrap() else { panic!() };
            assert!((d[0] - 700.0).abs() < 5.0 && d[1].abs() < 1e-6 && d[2].abs() < 1e-6, "{d:?}");
            // Döndürme: Z halkası, 90°.
            let r = Gizmo { tool: Tool3::Rotate, ..g };
            let p0 = v.project([300.0, 0.0, 0.0]).unwrap().0;
            let p1 = v.project([0.0, 300.0, 0.0]).unwrap().0;
            let grab = begin_grab(&v, &r, Handle::Ring(2), p0);
            let Xform::Rotate(2, _, a) = grab_xform(&v, &grab, p1, None).unwrap() else { panic!() };
            assert!((a.abs() - FRAC_PI_2).abs() < 0.05, "{a}");
        }
    }
}
