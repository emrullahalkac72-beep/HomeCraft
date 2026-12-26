//! 2B plandan 3B model üretimi ve yazılım (CPU) çizici.
//! Koordinat: x sağ, y plan aşağı yönü (ön cephe), z yukarı; birim mm.

use crate::doors_windows::OpeningKind;
use crate::furniture::FurnitureKind;
use crate::geometry::*;
use crate::materials::roofs;
use crate::project::{Project, RoofKind};
use crate::walls::{end_extension, Wall, WallKind};
use crate::finish::{self, Finish, Mips, Tex};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default)]
pub struct V3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

pub fn v3(x: f64, y: f64, z: f64) -> V3 {
    V3 { x, y, z }
}

impl V3 {
    pub fn sub(self, o: V3) -> V3 {
        v3(self.x - o.x, self.y - o.y, self.z - o.z)
    }
    pub fn add(self, o: V3) -> V3 {
        v3(self.x + o.x, self.y + o.y, self.z + o.z)
    }
    pub fn mul(self, k: f64) -> V3 {
        v3(self.x * k, self.y * k, self.z * k)
    }
    pub fn dot(self, o: V3) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn cross(self, o: V3) -> V3 {
        v3(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    pub fn norm(self) -> V3 {
        let l = self.dot(self).sqrt();
        if l < 1e-9 {
            v3(0.0, 0.0, 1.0)
        } else {
            self.mul(1.0 / l)
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Tri {
    pub p: [V3; 3],
    pub color: [u8; 3],
    /// 255 opak; daha küçükse saydam (cam).
    pub alpha: u8,
    /// Aynı yüzeye ait üçgenler (kenar çizgisi için).
    pub face: u32,
    /// `Scene::materials` sırası + 1; 0 ise dokusuz.
    pub mat: u32,
    /// `Scene::surfaces` sırası + 1; 0 ise boyanamaz.
    pub surface: u32,
}

/// Boyanabilen yüzey.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Surface {
    Floor { floor: usize, room: u64 },
    /// Odaya bakan duvar yüzü (etiketsiz bölgede `room` boştur).
    Wall { floor: usize, wall: u64, side_a: bool, room: Option<u64> },
    /// Dışarıya (veya balkon/terasa) bakan duvar yüzü.
    Facade { floor: usize, wall: u64, side_a: bool },
}

#[derive(Clone)]
pub struct Material {
    pub mips: Arc<Mips>,
    /// Desenin yüzey üzerindeki tekrar boyutu (mm).
    pub size: (f64, f64),
}

#[derive(Default, Clone)]
pub struct Scene {
    pub tris: Vec<Tri>,
    pub materials: Vec<Material>,
    pub surfaces: Vec<Surface>,
    next_face: u32,
    pub center: V3,
    pub radius: f64,
    /// Koyu tema için gece gökyüzü.
    pub dark_sky: bool,
}

pub const SLAB: f64 = 150.0;
const WALL_COLOR: [u8; 3] = [236, 232, 224];
const EXT_COLOR: [u8; 3] = [224, 208, 184];
const GLASS: [u8; 3] = [130, 190, 230];
const DOOR: [u8; 3] = [150, 105, 70];
const FRAME: [u8; 3] = [90, 90, 96];
const ROOF: [u8; 3] = [168, 82, 62];

impl Scene {
    fn face_id(&mut self) -> u32 {
        self.next_face += 1;
        self.next_face
    }
    pub fn polygon(&mut self, pts: &[V3], color: [u8; 3], alpha: u8) {
        self.painted(pts, color, alpha, 0, 0);
    }
    fn painted(&mut self, pts: &[V3], color: [u8; 3], alpha: u8, mat: u32, surface: u32) {
        let face = self.face_id();
        for i in 1..pts.len().saturating_sub(1) {
            self.tris.push(Tri { p: [pts[0], pts[i], pts[i + 1]], color, alpha, face, mat, surface });
        }
    }
    /// Görünümü malzemeye ve boyanabilir yüzeye çevirir.
    fn look(&mut self, finish: &Finish, surface: Surface, project: &Project, textures: bool) -> ([u8; 3], u32, u32) {
        let (color, mat) = self.material(finish, project, textures);
        let s = match self.surfaces.iter().position(|x| *x == surface) {
            Some(i) => i as u32 + 1,
            None => {
                self.surfaces.push(surface);
                self.surfaces.len() as u32
            }
        };
        (color, mat, s)
    }
    /// Boyanamayan yüzeyler (cisimler) için renk ve malzeme.
    pub fn material(&mut self, finish: &Finish, project: &Project, textures: bool) -> ([u8; 3], u32) {
        let mips = textures.then(|| finish::texture(finish, &project.textures)).flatten();
        let mat = mips.map_or(0, |mips| {
            let size = (finish.size.max(50.0), finish.size.max(50.0) * mips.aspect);
            match self.materials.iter().position(|m| Arc::ptr_eq(&m.mips, &mips) && m.size == size) {
                Some(i) => i as u32 + 1,
                None => {
                    self.materials.push(Material { mips, size });
                    self.materials.len() as u32
                }
            }
        });
        (finish::flat_color(finish, &project.textures), mat)
    }
    /// Malzemeli (dokulu) çokgen; boyanamaz.
    pub fn polygon_finished(&mut self, pts: &[V3], finish: &Finish, project: &Project, textures: bool) {
        let (color, mat) = self.material(finish, project, textures);
        self.painted(pts, color, 255, mat, 0);
    }
    /// Dışbükey taban çokgeninden prizma.
    pub fn prism(&mut self, base: &[Pt], z0: f64, z1: f64, color: [u8; 3], alpha: u8) {
        if z1 - z0 < 0.5 {
            return;
        }
        let n = base.len();
        let at = |p: Pt, z: f64| v3(p.x, p.y, z);
        self.polygon(&base.iter().map(|p| at(*p, z1)).collect::<Vec<_>>(), color, alpha);
        self.polygon(&base.iter().rev().map(|p| at(*p, z0)).collect::<Vec<_>>(), color, alpha);
        for i in 0..n {
            let (a, b) = (base[i], base[(i + 1) % n]);
            self.polygon(&[at(a, z0), at(b, z0), at(b, z1), at(a, z1)], color, alpha);
        }
    }
    /// İçbükey olabilen yatay yüzey (kulak kırpma).
    pub fn floor_polygon(&mut self, poly: &[Pt], z: f64, color: [u8; 3]) {
        self.floor_painted(poly, z, color, 0, 0);
    }
    fn floor_painted(&mut self, poly: &[Pt], z: f64, color: [u8; 3], mat: u32, surface: u32) {
        let face = self.face_id();
        for t in triangulate(poly) {
            self.tris.push(Tri { p: t.map(|p| v3(p.x, p.y, z)), color, alpha: 255, face, mat, surface });
        }
    }
}

/// Duvara başka duvarların bağlandığı boylar (yüz, oda değiştirebilir).
fn joints(walls: &[Wall], w: &Wall) -> Vec<f64> {
    let len = w.length();
    let mut out: Vec<f64> = walls
        .iter()
        .filter(|o| o.id != w.id && (o.kind == WallKind::Garden) == (w.kind == WallKind::Garden))
        .flat_map(|o| [(o.a, o.thickness), (o.b, o.thickness)])
        .filter_map(|(p, t)| {
            let (at, distance) = w.project(p);
            (distance <= (w.thickness + t) / 2.0 + 5.0 && at > 1.0 && at < len - 1.0).then_some(at)
        })
        .collect();
    out.sort_by(f64::total_cmp);
    out.dedup_by(|a, b| (*a - *b).abs() < 1.0);
    out
}

pub fn triangulate(poly: &[Pt]) -> Vec<[Pt; 3]> {
    let mut v: Vec<Pt> = poly.to_vec();
    if signed_area(&v) < 0.0 {
        v.reverse();
    }
    let mut out = Vec::new();
    let mut guard = 0;
    while v.len() > 3 && guard < 10_000 {
        guard += 1;
        let n = v.len();
        let ear = (0..n).find(|&i| {
            let (a, b, c) = (v[(i + n - 1) % n], v[i], v[(i + 1) % n]);
            (b - a).cross(c - b) > 0.0
                && !v.iter().any(|p| *p != a && *p != b && *p != c && point_in_polygon(*p, &[a, b, c]))
        });
        let i = ear.unwrap_or(0);
        out.push([v[(i + n - 1) % n], v[i], v[(i + 1) % n]]);
        v.remove(i);
    }
    if v.len() == 3 {
        out.push([v[0], v[1], v[2]]);
    }
    out
}

#[derive(Clone, Copy, Debug)]
pub struct SceneOptions {
    pub roof: bool,
    pub ceiling: bool,
    pub furniture: bool,
    /// Taşıyıcı sistem: kolonlar ve kirişler.
    pub columns: bool,
    pub beams: bool,
    /// 3B modelleme cisimleri.
    pub solids: bool,
    /// Dokular çizilsin (kapalıysa düz renk).
    pub textures: bool,
    /// Yalnızca bu kata kadar (dahil) göster.
    pub top_floor: usize,
}

impl Default for SceneOptions {
    fn default() -> Self {
        Self { roof: false, ceiling: false, furniture: true, columns: true, beams: true, solids: true, textures: true, top_floor: usize::MAX }
    }
}

pub fn build_scene(project: &Project, opt: &SceneOptions) -> Scene {
    let mut s = Scene::default();
    let h = project.settings.wall_height;
    let level = h + SLAB;
    let mut bb = Bounds::empty();
    for (fi, floor) in project.floors.iter().enumerate().take(opt.top_floor.saturating_add(1)) {
        let z = fi as f64 * level;
        // Döşemeler.
        let views = floor.room_views();
        for v in &views {
            match v.room {
                Some(r) => {
                    let (color, mat, surface) = s.look(&r.floor_finish(), Surface::Floor { floor: fi, room: r.id }, project, opt.textures);
                    s.floor_painted(&v.face.net, z + 2.0, color, mat, surface);
                }
                None => s.floor_polygon(&v.face.net, z + 2.0, [200, 200, 200]),
            }
            s.floor_polygon(&v.face.axis, z - 4.0, [185, 180, 172]);
            if opt.ceiling && !v.kind().outdoor() {
                s.floor_polygon(&v.face.net, z + h - 2.0, [245, 245, 242]);
            }
        }
        for w in &floor.walls {
            w.polygon(0.0).iter().for_each(|p| bb.add(*p));
            let height = w.kind.fixed_height().unwrap_or(h);
            let color = match w.kind {
                WallKind::Exterior => EXT_COLOR,
                WallKind::Garden => [176, 160, 138],
                _ => WALL_COLOR,
            };
            let slab = |s: &mut Scene, from: f64, to: f64, z0: f64, z1: f64, half: f64, color, alpha| {
                if to - from > 1.0 {
                    for q in w.quads(from, to, half) {
                        s.prism(&q, z + z0, z + z1, color, alpha);
                    }
                }
            };
            // Duvar gövdesi: her yüz, baktığı odanın görünümünü alır.
            let breaks = joints(&floor.walls, w);
            let body = |s: &mut Scene, from: f64, to: f64, z0: f64, z1: f64| {
                if to - from <= 1.0 || z1 - z0 < 0.5 {
                    return;
                }
                let mut cuts = vec![from];
                cuts.extend(breaks.iter().copied().filter(|t| *t > from + 1.0 && *t < to - 1.0));
                cuts.push(to);
                for span in cuts.windows(2) {
                    for q in w.quads(span[0], span[1], w.thickness / 2.0) {
                        let center = (q[0] + q[1] + q[2] + q[3]) * 0.25;
                        let at = |p: Pt, z: f64| v3(p.x, p.y, z);
                        let (lo, hi) = (z + z0, z + z1);
                        for i in 0..4 {
                            let (a, b) = (q[i], q[(i + 1) % 4]);
                            let face = [at(a, lo), at(b, lo), at(b, hi), at(a, hi)];
                            // 0. kenar +perp (a), 2. kenar -perp (b) yüzüdür.
                            if i % 2 == 1 {
                                s.polygon(&face, color, 255);
                                continue;
                            }
                            let side_a = i == 0;
                            let mid = (a + b) * 0.5;
                            let probe = mid + (mid - center).norm() * 60.0;
                            let room = views.iter().find(|v| point_in_polygon(probe, &v.face.axis));
                            let own = if side_a { w.look_a } else { w.look_b };
                            let (finish, surface) = match room {
                                Some(v) if !v.kind().outdoor() => {
                                    let room = v.room;
                                    let finish = own.or_else(|| room.map(|r| r.wall_look_or_default()));
                                    (finish, Surface::Wall { floor: fi, wall: w.id, side_a, room: room.map(|r| r.id) })
                                }
                                _ => (own.or(project.facade), Surface::Facade { floor: fi, wall: w.id, side_a }),
                            };
                            let finish = finish.unwrap_or_else(|| Finish::new(color, Tex::Plain));
                            let (c, mat, surface) = s.look(&finish, surface, project, opt.textures);
                            s.painted(&face, c, 255, mat, surface);
                        }
                        s.polygon(&q.map(|p| at(p, hi)), color, 255);
                        s.polygon(&[q[3], q[2], q[1], q[0]].map(|p| at(p, lo)), color, 255);
                    }
                }
            };
            let start = -end_extension(&floor.walls, w, w.a);
            let end = w.length() + end_extension(&floor.walls, w, w.b);
            if w.kind == WallKind::Railing {
                slab(&mut s, start, end, height - 60.0, height, w.thickness / 2.0, FRAME, 255);
                slab(&mut s, start, end, 80.0, height - 60.0, 12.0, GLASS, 90);
                slab(&mut s, start, end, 0.0, 80.0, w.thickness / 2.0, FRAME, 255);
                continue;
            }
            let mut holes: Vec<_> = floor.openings.iter().filter(|o| o.wall == w.id).collect();
            holes.sort_by(|a, b| a.offset.total_cmp(&b.offset));
            let mut cursor = start;
            for o in holes {
                let (from, to) = (o.offset - o.width / 2.0, o.offset + o.width / 2.0);
                body(&mut s, cursor, from, 0.0, height);
                let sill = o.sill.min(height);
                let head = (o.sill + o.height).min(height);
                body(&mut s, from, to, 0.0, sill);
                body(&mut s, from, to, head, height);
                if o.kind.is_window() {
                    let f = 50.0;
                    for (a, b, z0, z1) in [(from, to, sill, sill + f), (from, to, head - f, head), (from, from + f, sill, head), (to - f, to, sill, head), ((from + to) / 2.0 - f / 2.0, (from + to) / 2.0 + f / 2.0, sill, head)] {
                        slab(&mut s, a, b, z0, z1, 35.0, FRAME, 255);
                    }
                    slab(&mut s, from + f, to - f, sill + f, head - f, 10.0, GLASS, 90);
                } else {
                    match o.kind {
                        OpeningKind::Passage => {}
                        OpeningKind::SlidingDoor => slab(&mut s, from, (from + to) / 2.0 + 80.0, 0.0, head, 25.0, GLASS, 120),
                        OpeningKind::EntranceDoor => slab(&mut s, from + 20.0, to - 20.0, 0.0, head - 20.0, 35.0, [110, 70, 45], 255),
                        _ => {
                            // İç kapılar gezinmeye izin verecek şekilde açık çizilir.
                            for (hinge, _, open) in o.leaves(w) {
                                let dir = (open - hinge).norm().perp() * 22.0;
                                let color = if o.kind == OpeningKind::BalconyDoor { GLASS } else { DOOR };
                                let alpha = if o.kind == OpeningKind::BalconyDoor { 120 } else { 255 };
                                s.prism(&[hinge + dir, open + dir, open - dir, hinge - dir], z, z + head - 20.0, color, alpha);
                            }
                        }
                    }
                }
                cursor = to;
            }
            body(&mut s, cursor, end, 0.0, height);
        }
        for f in &floor.furniture {
            let structural = f.kind.is_stairs() || matches!(f.kind, FurnitureKind::Column | FurnitureKind::Beam);
            if !opt.furniture && !structural {
                continue;
            }
            if (f.kind == FurnitureKind::Column && !opt.columns) || (f.kind == FurnitureKind::Beam && !opt.beams) {
                continue;
            }
            // Merdiven, kolon ve kiriş kat yüksekliğine uyar.
            let mut f = f.clone();
            let mut lift = f.z;
            match f.kind {
                k if k.is_stairs() => f.h = if fi + 1 < project.floors.len() { level } else { 1.0 },
                FurnitureKind::Column => f.h = h,
                FurnitureKind::Beam => lift = h - f.h,
                _ => {}
            }
            if f.kind.is_stairs() && fi + 1 >= project.floors.len() && project.floors.len() > 1 {
                continue;
            }
            if f.kind.is_stairs() {
                let above = project.floors.get(fi + 1).is_some_and(|up| up.room_views().iter().any(|v| point_in_polygon(f.pos, &v.face.axis)));
                if project.floors.len() > 1 && !above {
                    continue;
                }
                f.h = level;
            }
            if f.kind.outdoor() {
                f.corners().iter().for_each(|p| bb.add(*p));
            }
            // Zemin kaplamasının üstündeki nesneler (park yerinde araba) kaplama kalınlığı kadar yükselir.
            if !f.kind.ground() && !structural {
                lift += floor.furniture.iter().filter(|g| g.kind.ground() && g.kind != FurnitureKind::Pool && g.hit(f.pos)).map(|g| g.h).fold(0.0, f64::max);
            }
            for (poly, z0, z1, color) in f.prisms() {
                let base: Vec<Pt> = poly.iter().map(|p| f.world(*p)).collect();
                s.prism(&base, z + lift + z0 + 3.0, z + lift + z1 + 3.0, color, 255);
            }
        }
    }
    let mut tallest = 0.0f64;
    if opt.solids {
        for solid in project.solids.iter().filter(|x| x.visible) {
            let fins = solid.poly_finishes();
            for (k, poly) in solid.mesh().into_iter().enumerate() {
                for p in &poly.pts {
                    bb.add(pt(p[0], p[1]));
                    tallest = tallest.max(p[2]);
                }
                let pts: Vec<V3> = poly.pts.iter().map(|p| v3(p[0], p[1], p[2])).collect();
                match fins.get(k).copied().flatten() {
                    Some(f) => s.polygon_finished(&pts, &f, project, opt.textures),
                    None => s.polygon(&pts, poly.color, 255),
                }
            }
        }
    }
    if !bb.is_valid() {
        bb = Bounds::of(&[pt(-5000.0, -5000.0), pt(5000.0, 5000.0)]);
    }
    if opt.roof {
        for (top, _, r) in roofs(project) {
            if r.is_valid() && opt.top_floor >= top {
                roof(&mut s, project.roof, project.roof_pitch, r, top as f64 * level + h);
            }
        }
    }
    let shown = project.floors.len().min(opt.top_floor.saturating_add(1));
    let height = (shown as f64 * level).max(tallest);
    let c = bb.center();
    s.center = v3(c.x, c.y, height * 0.35);
    s.radius = (bb.width().hypot(bb.height()).hypot(height) / 2.0).max(3000.0);
    // Zemin düzlemi.
    let g = s.radius * 1.5;
    s.floor_polygon(&[pt(c.x - g, c.y - g), pt(c.x + g, c.y - g), pt(c.x + g, c.y + g), pt(c.x - g, c.y + g)], -SLAB, [150, 172, 130]);
    s
}

fn roof(s: &mut Scene, kind: RoofKind, pitch: f64, r: Bounds, z: f64) {
    let over = 400.0;
    let (x0, y0, x1, y1) = (r.min.x - over, r.min.y - over, r.max.x + over, r.max.y + over);
    let base = [pt(x0, y0), pt(x1, y0), pt(x1, y1), pt(x0, y1)];
    if kind == RoofKind::Flat {
        s.prism(&base, z, z + 200.0, [170, 165, 158], 255);
        return;
    }
    s.prism(&base, z, z + 80.0, [190, 180, 165], 255);
    let z = z + 80.0;
    if let Some(faces) = crate::roofs::extra_roof(kind, pitch, x0, y0, x1, y1) {
        for (pts, tone) in faces {
            let color = match tone {
                crate::roofs::Tone::Roof => ROOF,
                crate::roofs::Tone::Wall => EXT_COLOR,
                crate::roofs::Tone::Glass => [150, 200, 222],
            };
            let v: Vec<V3> = pts.iter().map(|p| v3(p[0], p[1], z + p[2])).collect();
            s.polygon(&v, color, 255);
        }
        return;
    }
    let along_x = x1 - x0 >= y1 - y0;
    let half = if along_x { (y1 - y0) / 2.0 } else { (x1 - x0) / 2.0 };
    let rise = half * pitch.clamp(5.0, 60.0).to_radians().tan();
    let inset = if kind == RoofKind::Hip { half } else { 0.0 };
    let p = |x: f64, y: f64, dz: f64| v3(x, y, z + dz);
    let (r0, r1) = if along_x {
        let my = (y0 + y1) / 2.0;
        (p(x0 + inset, my, rise), p(x1 - inset, my, rise))
    } else {
        let mx = (x0 + x1) / 2.0;
        (p(mx, y0 + inset, rise), p(mx, y1 - inset, rise))
    };
    let (a, b, c, d) = (p(x0, y0, 0.0), p(x1, y0, 0.0), p(x1, y1, 0.0), p(x0, y1, 0.0));
    let gable = if kind == RoofKind::Gable { EXT_COLOR } else { ROOF };
    if along_x {
        s.polygon(&[a, b, r1, r0], ROOF, 255);
        s.polygon(&[c, d, r0, r1], ROOF, 255);
        s.polygon(&[d, a, r0], gable, 255);
        s.polygon(&[b, c, r1], gable, 255);
    } else {
        s.polygon(&[d, a, r0, r1], ROOF, 255);
        s.polygon(&[b, c, r1, r0], ROOF, 255);
        s.polygon(&[a, b, r0], gable, 255);
        s.polygon(&[c, d, r1], gable, 255);
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    /// Yörünge modunda bakılan nokta, yürüme modunda göz konumu.
    pub target: V3,
    pub yaw: f64,
    pub pitch: f64,
    pub dist: f64,
    pub walk: bool,
    /// Ortografik (paralel) izdüşüm; `dist` yakınlaştırmayı belirler.
    pub ortho: bool,
}

impl Camera {
    pub fn orbit(scene: &Scene) -> Self {
        Self { target: scene.center, yaw: -0.6, pitch: 0.85, dist: scene.radius * 2.6, walk: false, ortho: false }
    }
    pub fn forward(&self) -> V3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        // yaw=0: ön cepheden (+y) arkaya bakış; pitch>0 aşağı bakış.
        v3(sy * cp, -cy * cp, -sp)
    }
    pub fn eye(&self) -> V3 {
        if self.walk {
            self.target
        } else if self.ortho {
            self.target.sub(self.forward().mul(self.dist + ORTHO_BACK))
        } else {
            self.target.sub(self.forward().mul(self.dist))
        }
    }
    /// Yatay düzlemde ileri/yana hareket.
    pub fn step(&mut self, forward: f64, side: f64) {
        let (s, c) = self.yaw.sin_cos();
        self.target = self.target.add(v3(s * forward + c * side, -c * forward + s * side, 0.0));
    }
}

pub struct Image {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
    /// Derinlik belleği (perspektifte 1/z, ortografikte normalleştirilmiş; büyük = yakın).
    pub depth: Vec<f32>,
}

pub const NEAR: f64 = 30.0;
/// Ortografik görünümde göz, hedefin bu kadar gerisine alınır (kırpma olmasın).
pub const ORTHO_BACK: f64 = 1_000_000.0;
pub const ORTHO_DEPTH: f64 = 4_000_000.0;

struct Mapping<'a> {
    material: &'a Material,
    uv: Vec<(f64, f64)>,
    shade: f64,
}

impl Mapping<'_> {
    /// `pixel`: bu pikselin yüzeyde kapladığı genişlik (mm); küçültülmüş kopya seçilir.
    fn sample(&self, u: f64, v: f64, pixel: f64) -> [u8; 3] {
        let levels = &self.material.mips.levels;
        let texels = pixel * levels[0].w as f64 / self.material.size.0;
        let level = &levels[(texels.max(1.0).log2().round() as usize).min(levels.len() - 1)];
        let x = ((u - u.floor()) * level.w as f64) as usize;
        let y = ((v - v.floor()) * level.h as f64) as usize;
        level.px[y.min(level.h - 1) * level.w + x.min(level.w - 1)].map(|c| (c as f64 * self.shade).min(255.0) as u8)
    }
}

/// Ekran noktasındaki boyanabilir yüzey (cam ve pencereler atlanır).
pub fn pick(scene: &Scene, cam: &Camera, x: f64, y: f64, width: f64, height: f64) -> Option<Surface> {
    let f = cam.forward();
    let right = v3(0.0, 0.0, 1.0).cross(f).norm();
    let up = f.cross(right);
    let eye = cam.eye();
    let focal = height / (2.0 * (if cam.walk { 65.0f64 } else { 45.0 }.to_radians() / 2.0).tan());
    let dir = f.add(right.mul((x - width / 2.0) / focal)).add(up.mul((height / 2.0 - y) / focal));
    let mut best: Option<(f64, u32)> = None;
    for t in scene.tris.iter().filter(|t| t.alpha == 255) {
        let (e1, e2) = (t.p[1].sub(t.p[0]), t.p[2].sub(t.p[0]));
        let p = dir.cross(e2);
        let det = e1.dot(p);
        if det.abs() < 1e-9 {
            continue;
        }
        let s = eye.sub(t.p[0]);
        let u = s.dot(p) / det;
        let q = s.cross(e1);
        let v = dir.dot(q) / det;
        let dist = e2.dot(q) / det;
        if u >= 0.0 && v >= 0.0 && u + v <= 1.0 && dist > 0.0 && best.is_none_or(|b| dist < b.0) {
            best = Some((dist, t.surface));
        }
    }
    let (_, surface) = best?;
    (surface > 0).then(|| scene.surfaces[surface as usize - 1])
}

/// Z-tamponlu düz gölgeli çizim; saydam yüzeyler en sonda arkadan öne karıştırılır.
pub fn render(scene: &Scene, cam: &Camera, width: usize, height: usize) -> Image {
    let (width, height) = (width.clamp(16, 4096), height.clamp(16, 4096));
    let mut rgba = vec![0u8; width * height * 4];
    for y in 0..height {
        let t = y as f64 / height as f64;
        let c = if scene.dark_sky {
            [(20.0 + 26.0 * t) as u8, (24.0 + 30.0 * t) as u8, (34.0 + 36.0 * t) as u8, 255]
        } else {
            [(178.0 + 55.0 * t) as u8, (206.0 + 32.0 * t) as u8, (236.0 + 8.0 * t) as u8, 255]
        };
        for px in rgba[y * width * 4..(y + 1) * width * 4].chunks_exact_mut(4) {
            px.copy_from_slice(&c);
        }
    }
    let f = cam.forward();
    // Plan koordinatında y aşağı yöne arttığı için sağ = z × ileri (aksi halde görüntü aynalanır).
    let right = v3(0.0, 0.0, 1.0).cross(f).norm();
    let up = f.cross(right);
    let eye = cam.eye();
    let focal = height as f64 / (2.0 * (if cam.walk { 65.0f64 } else { 45.0 }.to_radians() / 2.0).tan());
    let ortho = cam.ortho && !cam.walk;
    let k = focal / cam.dist.max(1.0);
    let light = v3(-0.45, 0.6, 0.75).norm();

    let mut depth = vec![0.0f32; width * height]; // 1/z; büyük = yakın
    let mut ids = vec![0u32; width * height];

    let to_view = |p: V3| {
        let d = p.sub(eye);
        v3(d.dot(right), d.dot(up), d.dot(f))
    };
    // (görünüm uzayı çokgeni, renk, alfa, yüz)
    let mut transparent: Vec<(f64, Vec<V3>, [u8; 3], u8, u32)> = Vec::new();
    let mut opaque: Vec<(Vec<V3>, [u8; 3], u32, Option<Mapping>)> = Vec::new();
    for t in &scene.tris {
        let v = t.p.map(to_view);
        // Yakın düzleme göre kırp.
        let mut poly = Vec::with_capacity(4);
        for i in 0..3 {
            let (a, b) = (v[i], v[(i + 1) % 3]);
            if a.z >= NEAR {
                poly.push(a);
            }
            if (a.z >= NEAR) != (b.z >= NEAR) {
                poly.push(a.add(b.sub(a).mul((NEAR - a.z) / (b.z - a.z))));
            }
        }
        if poly.len() < 3 {
            continue;
        }
        let mut n = t.p[1].sub(t.p[0]).cross(t.p[2].sub(t.p[0])).norm();
        if n.dot(eye.sub(t.p[0])) < 0.0 {
            n = n.mul(-1.0);
        }
        let shade = 0.55 + 0.45 * n.dot(light).max(0.0) + 0.08 * n.z.max(0.0);
        let color = t.color.map(|c| (c as f64 * shade).min(255.0) as u8);
        if t.alpha < 255 {
            let z = poly.iter().map(|p| p.z).sum::<f64>() / poly.len() as f64;
            transparent.push((z, poly, color, t.alpha, t.face));
        } else {
            let mapping = (t.mat > 0).then(|| {
                let material = &scene.materials[t.mat as usize - 1];
                // Yatay yüzeyde u=x, v=y; dikey yüzeyde u bakana göre sağa, v aşağı.
                let (ua, va) = if n.z.abs() > 0.7 {
                    (v3(1.0, 0.0, 0.0), v3(0.0, 1.0, 0.0))
                } else {
                    (v3(n.y, -n.x, 0.0).norm(), v3(0.0, 0.0, -1.0))
                };
                let uv = poly
                    .iter()
                    .map(|p| {
                        let world = eye.add(right.mul(p.x)).add(up.mul(p.y)).add(f.mul(p.z));
                        (world.dot(ua) / material.size.0, world.dot(va) / material.size.1)
                    })
                    .collect();
                Mapping { material, uv, shade }
            });
            opaque.push((poly, color, t.face, mapping));
        }
    }
    let project = |p: V3| {
        if ortho {
            (width as f64 / 2.0 + p.x * k, height as f64 / 2.0 - p.y * k, ((ORTHO_DEPTH - p.z) / ORTHO_DEPTH).max(1e-6))
        } else {
            (width as f64 / 2.0 + p.x * focal / p.z, height as f64 / 2.0 - p.y * focal / p.z, 1.0 / p.z)
        }
    };
    let mut raster = |poly: &[V3], color: [u8; 3], alpha: u8, face: u32, mapping: Option<&Mapping>, rgba: &mut [u8], depth: &mut [f32]| {
        let s: Vec<_> = poly.iter().map(|p| project(*p)).collect();
        for j in 1..s.len() - 1 {
            let (a, b, c) = (s[0], s[j], s[j + 1]);
            let area = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
            if area.abs() < 1e-6 {
                continue;
            }
            let min_x = a.0.min(b.0).min(c.0).floor().max(0.0) as usize;
            let max_x = a.0.max(b.0).max(c.0).ceil().min(width as f64 - 1.0);
            let min_y = a.1.min(b.1).min(c.1).floor().max(0.0) as usize;
            let max_y = a.1.max(b.1).max(c.1).ceil().min(height as f64 - 1.0);
            if max_x < 0.0 || max_y < 0.0 {
                continue;
            }
            for y in min_y..=max_y as usize {
                let py = y as f64 + 0.5;
                for x in min_x..=max_x as usize {
                    let px = x as f64 + 0.5;
                    let w0 = ((b.0 - px) * (c.1 - py) - (b.1 - py) * (c.0 - px)) / area;
                    let w1 = ((c.0 - px) * (a.1 - py) - (c.1 - py) * (a.0 - px)) / area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < -1e-9 || w1 < -1e-9 || w2 < -1e-9 {
                        continue;
                    }
                    let z = (w0 * a.2 + w1 * b.2 + w2 * c.2) as f32;
                    let i = y * width + x;
                    if z <= depth[i] {
                        continue;
                    }
                    let out = &mut rgba[i * 4..i * 4 + 3];
                    if let Some(m) = mapping {
                        depth[i] = z;
                        ids[i] = face;
                        // Perspektif doğru ara değer: (uv/z) doğrusal değişir.
                        let (ua, ub, uc) = (m.uv[0], m.uv[j], m.uv[j + 1]);
                        let (ga, gb, gc) = if ortho { (1.0, 1.0, 1.0) } else { (a.2, b.2, c.2) };
                        let inv = w0 * ga + w1 * gb + w2 * gc;
                        let u = (w0 * ua.0 * ga + w1 * ub.0 * gb + w2 * uc.0 * gc) / inv;
                        let v = (w0 * ua.1 * ga + w1 * ub.1 * gb + w2 * uc.1 * gc) / inv;
                        out.copy_from_slice(&m.sample(u, v, if ortho { 1.0 / k } else { 1.0 / (inv * focal) }));
                    } else if alpha == 255 {
                        depth[i] = z;
                        ids[i] = face;
                        out.copy_from_slice(&color);
                    } else {
                        for (o, c) in out.iter_mut().zip(color) {
                            *o = ((c as u32 * alpha as u32 + *o as u32 * (255 - alpha as u32)) / 255) as u8;
                        }
                    }
                }
            }
        }
    };
    for (poly, color, face, mapping) in &opaque {
        raster(poly, *color, 255, *face, mapping.as_ref(), &mut rgba, &mut depth);
    }
    transparent.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, poly, color, alpha, face) in &transparent {
        raster(poly, *color, *alpha, *face, None, &mut rgba, &mut depth);
    }
    // Yüz sınırlarında hafif koyulaştırma (derinlik süreksizliği olan yerler).
    for y in 0..height - 1 {
        for x in 0..width - 1 {
            let i = y * width + x;
            for j in [i + 1, i + width] {
                if ids[i] != ids[j] && (depth[i] - depth[j]).abs() > if ortho { (0.004 * cam.dist / ORTHO_DEPTH) as f32 } else { depth[i].max(depth[j]) * 0.004 } {
                    for c in &mut rgba[i * 4..i * 4 + 3] {
                        *c = (*c as u32 * 6 / 10) as u8;
                    }
                    break;
                }
            }
        }
    }
    Image { width, height, rgba, depth }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ucgenleme_alani_korur() {
        let l = [pt(0.0, 0.0), pt(4.0, 0.0), pt(4.0, 2.0), pt(2.0, 2.0), pt(2.0, 4.0), pt(0.0, 4.0)];
        let sum: f64 = triangulate(&l).iter().map(|t| area(t)).sum();
        assert_eq!(sum, 12.0);
    }

    #[test]
    fn onden_bakista_sag_taraf_sagda_kalir() {
        let mut s = Scene::default();
        s.prism(&[pt(1000.0, -100.0), pt(1200.0, -100.0), pt(1200.0, 100.0), pt(1000.0, 100.0)], 0.0, 200.0, [255, 0, 0], 255);
        let cam = Camera { target: v3(0.0, 0.0, 100.0), yaw: 0.0, pitch: 0.1, dist: 5000.0, walk: false, ortho: false };
        let img = render(&s, &cam, 200, 150);
        let xs: Vec<usize> = img.rgba.chunks_exact(4).enumerate().filter(|(_, p)| p[0] > 100 && p[1] == 0 && p[2] == 0).map(|(i, _)| i % 200).collect();
        assert!(!xs.is_empty() && xs.iter().all(|x| *x > 100), "{:?}", xs.first());
    }

    #[test]
    fn sahne_duvar_ve_pencere_olculerini_korur() {
        use crate::doors_windows::Opening;
        use crate::walls::Wall;
        let mut p = Project::default();
        p.floors[0].walls.push(Wall { id: 1, a: pt(0.0, 0.0), b: pt(4000.0, 0.0), thickness: 200.0, kind: WallKind::Exterior, bulge: 0.0, look_a: None, look_b: None });
        p.floors[0].openings.push(Opening::new(2, 1, 2000.0, OpeningKind::Window));
        let s = build_scene(&p, &SceneOptions::default());
        let glass: Vec<V3> = s.tris.iter().filter(|t| t.alpha < 255).flat_map(|t| t.p).collect();
        let max_z = glass.iter().map(|p| p.z).fold(0.0, f64::max);
        let min_x = glass.iter().map(|p| p.x).fold(f64::MAX, f64::min);
        assert!((max_z - (900.0 + 1300.0 - 50.0)).abs() < 1.0);
        assert!((min_x - (2000.0 - 700.0 + 50.0)).abs() < 1.0);
        let img = render(&s, &Camera::orbit(&s), 200, 150);
        assert_eq!(img.rgba.len(), 200 * 150 * 4);
    }
}
