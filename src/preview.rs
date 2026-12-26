//! Eevee benzeri hızlı önizleme: yazılım (CPU) ertelenmiş gölgelendirme.
//! Güneş gölgesi (gölge haritası), ekran uzayı ortam tıkanması (SSAO), gökyüzü ışığı ve yansıması,
//! parlaklık (specular), cam, sis ve filmik ton eşleme. Gerçek zamanlı kullanım için çok işlemcili.

use crate::renderer_3d::{v3, Camera, Image, Scene, V3, NEAR, ORTHO_BACK, ORTHO_DEPTH};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub on: bool,
    /// Güneşin yönü: derece; 0 = kuzey (planda yukarı), saat yönünde artar.
    pub sun_az: f32,
    /// Güneşin ufuktan yüksekliği, derece.
    pub sun_el: f32,
    pub shadows: bool,
    pub ao: bool,
    pub reflections: bool,
    pub exposure: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self { on: false, sun_az: 135.0, sun_el: 48.0, shadows: true, ao: true, reflections: true, exposure: 1.0 }
    }
}

impl Settings {
    /// Güneşe doğru birim vektör (x sağ, y plan aşağı, z yukarı).
    pub fn sun(&self) -> V3 {
        let (az, el) = ((self.sun_az as f64).to_radians(), (self.sun_el as f64).to_radians());
        v3(el.cos() * az.sin(), -el.cos() * az.cos(), el.sin()).norm()
    }
}

/// Gölge haritaları (sahne ve güneş değişmedikçe yeniden kullanılır).
#[derive(Default)]
pub struct Cache {
    key: u64,
    sun: Option<Map>,
    top: Option<Map>,
}

struct Map {
    lr: V3,
    lu: V3,
    ld: V3,
    cx: f64,
    cy: f64,
    span: f64,
    n: usize,
    depth: Vec<f32>,
}

impl Map {
    fn build(scene: &Scene, ld: V3, n: usize) -> Map {
        let ld = ld.norm();
        let helper = if ld.z.abs() > 0.99 { v3(1.0, 0.0, 0.0) } else { v3(0.0, 0.0, 1.0) };
        let lr = helper.cross(ld).norm();
        let lu = ld.cross(lr);
        let c = scene.center;
        let span = scene.radius * 2.6;
        let mut m = Map { lr, lu, ld, cx: c.dot(lr), cy: c.dot(lu), span, n, depth: vec![-1e30; n * n] };
        for t in scene.tris.iter().filter(|t| t.alpha == 255) {
            m.raster(t.p);
        }
        m
    }

    fn to_map(&self, p: V3) -> (f64, f64, f64) {
        let k = self.n as f64 / self.span;
        ((p.dot(self.lr) - self.cx) * k + self.n as f64 / 2.0, (p.dot(self.lu) - self.cy) * k + self.n as f64 / 2.0, p.dot(self.ld))
    }

    fn raster(&mut self, p: [V3; 3]) {
        let s = p.map(|q| self.to_map(q));
        let area = (s[1].0 - s[0].0) * (s[2].1 - s[0].1) - (s[1].1 - s[0].1) * (s[2].0 - s[0].0);
        if area.abs() < 1e-9 {
            return;
        }
        let n = self.n as f64;
        let min_x = s.iter().map(|q| q.0).fold(f64::MAX, f64::min).floor().max(0.0) as usize;
        let max_x = s.iter().map(|q| q.0).fold(f64::MIN, f64::max).ceil().min(n - 1.0);
        let min_y = s.iter().map(|q| q.1).fold(f64::MAX, f64::min).floor().max(0.0) as usize;
        let max_y = s.iter().map(|q| q.1).fold(f64::MIN, f64::max).ceil().min(n - 1.0);
        if max_x < 0.0 || max_y < 0.0 {
            return;
        }
        for y in min_y..=max_y as usize {
            for x in min_x..=max_x as usize {
                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                let w0 = ((s[1].0 - px) * (s[2].1 - py) - (s[1].1 - py) * (s[2].0 - px)) / area;
                let w1 = ((s[2].0 - px) * (s[0].1 - py) - (s[2].1 - py) * (s[0].0 - px)) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < -1e-7 || w1 < -1e-7 || w2 < -1e-7 {
                    continue;
                }
                let d = (w0 * s[0].2 + w1 * s[1].2 + w2 * s[2].2) as f32;
                let i = y * self.n + x;
                if d > self.depth[i] {
                    self.depth[i] = d;
                }
            }
        }
    }

    /// 0 (tamamen gölgede) … 1 (aydınlık); 3×3 yumuşatmalı. `eps` mm.
    fn lit(&self, p: V3, eps: f64) -> f32 {
        let (x, y, d) = self.to_map(p);
        let (xi, yi) = (x.floor() as i64, y.floor() as i64);
        let mut sum = 0.0;
        let mut cnt = 0.0;
        for dy in -1..=1i64 {
            for dx in -1..=1i64 {
                let (qx, qy) = (xi + dx, yi + dy);
                cnt += 1.0;
                if qx < 0 || qy < 0 || qx >= self.n as i64 || qy >= self.n as i64 {
                    sum += 1.0;
                    continue;
                }
                if (self.depth[qy as usize * self.n + qx as usize] as f64) <= d + eps {
                    sum += 1.0;
                }
            }
        }
        sum / cnt
    }
}

struct View {
    eye: V3,
    right: V3,
    up: V3,
    f: V3,
    focal: f64,
    k: f64,
    ortho: bool,
    w: usize,
    h: usize,
}

impl View {
    fn view(&self, p: V3) -> V3 {
        let d = p.sub(self.eye);
        v3(d.dot(self.right), d.dot(self.up), d.dot(self.f))
    }
    fn project(&self, v: V3) -> (f64, f64, f64) {
        if self.ortho {
            (self.w as f64 / 2.0 + v.x * self.k, self.h as f64 / 2.0 - v.y * self.k, ((ORTHO_DEPTH - v.z) / ORTHO_DEPTH).max(1e-6))
        } else {
            (self.w as f64 / 2.0 + v.x * self.focal / v.z, self.h as f64 / 2.0 - v.y * self.focal / v.z, 1.0 / v.z)
        }
    }
    fn z_of(&self, depth: f64) -> f64 {
        if self.ortho {
            ORTHO_DEPTH * (1.0 - depth)
        } else {
            1.0 / depth
        }
    }
    fn ray(&self, x: f64, y: f64) -> V3 {
        let (u, v) = ((x + 0.5 - self.w as f64 / 2.0), (self.h as f64 / 2.0 - y - 0.5));
        if self.ortho {
            self.right.mul(u / self.k).add(self.up.mul(v / self.k))
        } else {
            self.f.add(self.right.mul(u / self.focal)).add(self.up.mul(v / self.focal))
        }
    }
    fn world(&self, x: f64, y: f64, depth: f64) -> V3 {
        let z = self.z_of(depth);
        if self.ortho {
            self.eye.add(self.ray(x, y)).add(self.f.mul(z))
        } else {
            self.eye.add(self.ray(x, y).mul(z))
        }
    }
}

type Rgb = [f32; 3];

fn lin(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn sky(dir: V3, sun: V3, dark: bool) -> Rgb {
    let up = dir.z as f32;
    let day = if up >= 0.0 { mix([0.74, 0.84, 0.96], [0.2, 0.42, 0.86], up.sqrt()) } else { mix([0.74, 0.84, 0.96], [0.36, 0.34, 0.31], (-up * 6.0).min(1.0)) };
    if dark {
        let n = if up >= 0.0 { mix([0.05, 0.06, 0.09], [0.01, 0.015, 0.04], up.sqrt()) } else { [0.02, 0.02, 0.025] };
        return n;
    }
    let s = dir.dot(sun).max(0.0) as f32;
    let glow = s.powi(16) * 0.25 + s.powi(256) * 2.0 + if s > 0.9995 { 30.0 } else { 0.0 };
    [day[0] + glow * 1.0, day[1] + glow * 0.9, day[2] + glow * 0.7]
}

fn aces(x: f32) -> f32 {
    ((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14)).clamp(0.0, 1.0)
}

fn srgb(x: f32) -> u8 {
    let v = if x <= 0.0031308 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 };
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

fn hash(x: usize, y: usize) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    (h & 0xFFFF) as f32 / 65535.0
}

fn scene_key(scene: &Scene, set: &Settings) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |v: u64| {
        h ^= v;
        h = h.wrapping_mul(0x0100_0000_01b3);
    };
    eat(scene.tris.len() as u64);
    eat(scene.radius.to_bits());
    eat(scene.center.x.to_bits() ^ scene.center.y.to_bits().rotate_left(7));
    eat((set.sun_az.to_bits() as u64) << 32 | set.sun_el.to_bits() as u64);
    for t in scene.tris.iter().step_by((scene.tris.len() / 4096).max(1)) {
        eat(t.p[0].x.to_bits() ^ t.p[1].y.to_bits().rotate_left(13) ^ t.p[2].z.to_bits().rotate_left(29));
    }
    h
}

fn par_rows<F: Fn(usize, &mut [Rgb]) + Sync>(buf: &mut [Rgb], width: usize, f: F) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).min(16);
        let rows = buf.len() / width;
        let per = rows.div_ceil(threads).max(1);
        std::thread::scope(|s| {
            for (ci, chunk) in buf.chunks_mut(per * width).enumerate() {
                let f = &f;
                s.spawn(move || {
                    for (r, row) in chunk.chunks_mut(width).enumerate() {
                        f(ci * per + r, row);
                    }
                });
            }
        });
    }
    #[cfg(target_arch = "wasm32")]
    for (y, row) in buf.chunks_mut(width).enumerate() {
        f(y, row);
    }
}

/// Eevee benzeri görüntü. Çıktı `renderer_3d::render` ile aynı biçimdedir (derinlik dahil).
pub fn render(scene: &Scene, cam: &Camera, width: usize, height: usize, set: &Settings, cache: &mut Cache) -> Image {
    let (width, height) = (width.clamp(16, 4096), height.clamp(16, 4096));
    let f = cam.forward();
    let right = v3(0.0, 0.0, 1.0).cross(f).norm();
    let up = f.cross(right);
    let focal = height as f64 / (2.0 * (if cam.walk { 65.0f64 } else { 45.0 }.to_radians() / 2.0).tan());
    let ortho = cam.ortho && !cam.walk;
    let view = View { eye: cam.eye(), right, up, f, focal, k: focal / cam.dist.max(1.0), ortho, w: width, h: height };
    let sun = set.sun();

    // Gölge haritaları.
    let key = scene_key(scene, set);
    if cache.key != key || cache.top.is_none() {
        cache.key = key;
        cache.sun = (set.shadows && sun.z > 0.02).then(|| Map::build(scene, sun, 2048));
        cache.top = Some(Map::build(scene, v3(0.0, 0.0, 1.0), 1024));
    }

    // G-tampon: derinlik ve üçgen kimliği.
    let mut depth = vec![0.0f32; width * height];
    let mut ids = vec![0u32; width * height];
    let mut normals: Vec<V3> = Vec::with_capacity(scene.tris.len());
    for t in &scene.tris {
        let mut n = t.p[1].sub(t.p[0]).cross(t.p[2].sub(t.p[0])).norm();
        if n.dot(view.eye.sub(t.p[0])) < 0.0 {
            n = n.mul(-1.0);
        }
        normals.push(n);
    }
    let mut glass: Vec<(f64, usize, Vec<V3>)> = Vec::new();
    for (ti, t) in scene.tris.iter().enumerate() {
        let v = t.p.map(|p| view.view(p));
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
        if t.alpha < 255 {
            let z = poly.iter().map(|p| p.z).sum::<f64>() / poly.len() as f64;
            glass.push((z, ti, poly));
            continue;
        }
        let s: Vec<_> = poly.iter().map(|p| view.project(*p)).collect();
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
                    if z > depth[i] {
                        depth[i] = z;
                        ids[i] = ti as u32 + 1;
                    }
                }
            }
        }
    }

    // Aydınlatma.
    let dark = false; // Gerçekçi önizleme her zaman gündüz ışığıyla çizilir (arayüz teması etkilemez).
    let sun_col: Rgb = if dark { [0.0, 0.0, 0.0] } else { let k = (set.sun_el.to_radians().sin().max(0.05)).powf(0.4) * 3.4; [1.0 * k, 0.93 * k, 0.82 * k] };
    let amb_k = if dark { 0.12 } else { 1.15 };
    let gamma_exposure = set.exposure * 0.72;
    let mut hdr = vec![[0.0f32; 3]; width * height];
    let top = cache.top.as_ref();
    let sun_map = cache.sun.as_ref();
    const KERNEL: [(f64, f64, f64); 8] = [(0.5, 0.1, 0.85), (-0.4, 0.3, 0.86), (0.1, -0.6, 0.79), (-0.3, -0.3, 0.9), (0.7, 0.4, 0.59), (-0.7, -0.1, 0.7), (0.2, 0.75, 0.63), (0.0, 0.0, 1.0)];
    let (depth_r, ids_r, normals_r) = (&depth, &ids, &normals);
    par_rows(&mut hdr, width, |y, row| {
        for (x, out) in row.iter_mut().enumerate() {
            let i = y * width + x;
            let id = ids_r[i];
            if id == 0 {
                let ray = view.ray(x as f64, y as f64);
                let dir = if ortho { view.f } else { ray.norm() };
                let mut c = sky(dir, sun, dark);
                if !dark && dir.z < 0.05 {
                    // Ufkun altında (kuşbakışı) açık bir gökyüzü degradesi.
                    let t = y as f32 / height as f32;
                    let g = [lin((178.0 + 55.0 * t) as u8), lin((206.0 + 32.0 * t) as u8), lin((236.0 + 8.0 * t) as u8)];
                    let k = ((0.05 - dir.z as f32) * 10.0).clamp(0.0, 1.0);
                    c = mix(c, [g[0] * 1.6, g[1] * 1.6, g[2] * 1.6], k);
                }
                *out = c;
                continue;
            }
            let ti = id as usize - 1;
            let t = &scene.tris[ti];
            let n = normals_r[ti];
            let d = depth_r[i] as f64;
            let p = view.world(x as f64, y as f64, d);
            let to_eye = if ortho { view.f.mul(-1.0) } else { view.eye.sub(p).norm() };
            // Albedo.
            let mut albedo = t.color.map(lin);
            if t.mat > 0 {
                let m = &scene.materials[t.mat as usize - 1];
                let (ua, va) = if n.z.abs() > 0.7 { (v3(1.0, 0.0, 0.0), v3(0.0, 1.0, 0.0)) } else { (v3(n.y, -n.x, 0.0).norm(), v3(0.0, 0.0, -1.0)) };
                let (u, v) = (p.dot(ua) / m.size.0, p.dot(va) / m.size.1);
                let pixel = if ortho { 1.0 / view.k } else { view.z_of(d) / focal };
                let levels = &m.mips.levels;
                let texels = pixel * levels[0].w as f64 / m.size.0;
                let lv = &levels[(texels.max(1.0).log2().round() as usize).min(levels.len() - 1)];
                let tx = (((u - u.floor()) * lv.w as f64) as usize).min(lv.w - 1);
                let ty = (((v - v.floor()) * lv.h as f64) as usize).min(lv.h - 1);
                albedo = lv.px[ty * lv.w + tx].map(lin);
            }
            // Gölge ve gökyüzü görünürlüğü.
            let shadow_p = p.add(n.mul(25.0));
            let sun_vis = match sun_map {
                Some(m) => m.lit(shadow_p, 12.0),
                None => 1.0,
            };
            let sky_vis = match top {
                Some(m) => 0.6 + 0.4 * m.lit(p.add(n.mul(10.0)), 180.0),
                None => 1.0,
            };
            // Ekran uzayı ortam tıkanması.
            let mut ao = 1.0f32;
            if set.ao {
                let helper = if n.z.abs() > 0.9 { v3(1.0, 0.0, 0.0) } else { v3(0.0, 0.0, 1.0) };
                let tx = helper.cross(n).norm();
                let ty = n.cross(tx);
                let rot = hash(x, y) as f64 * std::f64::consts::TAU;
                let (sr, cr) = rot.sin_cos();
                let radius = 450.0;
                let zp = view.z_of(d);
                let mut occ = 0.0;
                for (j, (kx, ky, kz)) in KERNEL.iter().enumerate() {
                    let (rx, ry) = (kx * cr - ky * sr, kx * sr + ky * cr);
                    let scale = radius * (0.25 + 0.75 * (j as f64 + 1.0) / 8.0);
                    let s = p.add(tx.mul(rx * scale)).add(ty.mul(ry * scale)).add(n.mul(kz * scale));
                    let (sx, sy, sd) = view.project(view.view(s));
                    if sx < 0.0 || sy < 0.0 || sx >= width as f64 || sy >= height as f64 || !sd.is_finite() {
                        continue;
                    }
                    let scene_d = depth_r[sy as usize * width + sx as usize] as f64;
                    if scene_d <= 0.0 {
                        continue;
                    }
                    let (zs, zc) = (view.z_of(sd), view.z_of(scene_d));
                    if zc < zs - 20.0 && zs - zc < radius * 1.6 + (zp - zs).abs() * 0.0 {
                        occ += 1.0;
                    }
                }
                ao = 1.0 - 0.6 * (occ / 8.0) as f32;
            }
            // Işık.
            let ndl = n.dot(sun).max(0.0) as f32;
            let hemi = mix([0.40, 0.37, 0.33], [0.50, 0.60, 0.85], (n.z as f32) * 0.5 + 0.5);
            let amb = [hemi[0] * amb_k * sky_vis * ao, hemi[1] * amb_k * sky_vis * ao, hemi[2] * amb_k * sky_vis * ao];
            let direct = ndl * sun_vis * (0.35 + 0.65 * ao);
            let mut col = [0.0f32; 3];
            for c in 0..3 {
                col[c] = albedo[c] * (amb[c] + sun_col[c] * direct);
            }
            // Parlaklık ve gökyüzü yansıması (Fresnel).
            if set.reflections {
                let vdotn = n.dot(to_eye).max(0.0) as f32;
                let fres = 0.04 + 0.96 * (1.0 - vdotn).powi(5);
                let r = n.mul(2.0 * n.dot(to_eye)).sub(to_eye);
                let env = sky(r, sun, dark);
                let refl = fres * 0.6 * ao * sky_vis;
                let hv = sun.add(to_eye).norm();
                let spec = n.dot(hv).max(0.0).powi(48) as f32 * 0.18 * sun_vis * ndl;
                for c in 0..3 {
                    col[c] += env[c].min(2.0) * refl + sun_col[c] * spec;
                }
            }
            *out = col;
        }
    });

    // Cam: arkadan öne karıştır.
    glass.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, ti, poly) in &glass {
        let t = &scene.tris[*ti];
        let n = normals[*ti];
        let tint = t.color.map(lin);
        let alpha = t.alpha as f32 / 255.0;
        let s: Vec<_> = poly.iter().map(|p| view.project(*p)).collect();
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
                    let to_eye = if ortho { view.f.mul(-1.0) } else { view.ray(x as f64, y as f64).norm().mul(-1.0) };
                    let vdotn = n.dot(to_eye).max(0.0) as f32;
                    let fres = 0.04 + 0.96 * (1.0 - vdotn).powi(5);
                    let r = n.mul(2.0 * n.dot(to_eye)).sub(to_eye);
                    let env = sky(r, sun, dark);
                    let spec = n.dot(sun.add(to_eye).norm()).max(0.0).powi(120) as f32 * 1.2;
                    for ch in 0..3 {
                        let lit = tint[ch] * (hdr[i][ch] * 0.15 + 0.35 * amb_k);
                        hdr[i][ch] = hdr[i][ch] * (1.0 - alpha) + lit * alpha + env[ch].min(2.5) * (fres + 0.05) * alpha + sun_col[ch] * spec * 0.1;
                    }
                }
            }
        }
    }

    // Ton eşleme, sis ve kenar yumuşatma.
    let mut rgba = vec![255u8; width * height * 4];
    let mut luma = vec![0.0f32; width * height];
    for i in 0..width * height {
        let mut c = hdr[i];
        if ids[i] != 0 && !dark {
            // Hafif atmosferik sis: uzak yüzeyler gökyüzüne karışır.
            let z = view.z_of(depth[i] as f64) as f32;
            let fog = (1.0 - (-z / (scene.radius as f32 * 14.0)).exp()).clamp(0.0, 0.5);
            c = mix(c, [0.62, 0.72, 0.86], fog);
        }
        let px = [aces(c[0] * gamma_exposure), aces(c[1] * gamma_exposure), aces(c[2] * gamma_exposure)];
        luma[i] = 0.299 * px[0] + 0.587 * px[1] + 0.114 * px[2];
        for k in 0..3 {
            rgba[i * 4 + k] = srgb(px[k]);
        }
    }
    let src = rgba.clone();
    for y in 1..height.saturating_sub(1) {
        for x in 1..width.saturating_sub(1) {
            let i = y * width + x;
            let (l, r, u, d) = (luma[i - 1], luma[i + 1], luma[i - width], luma[i + width]);
            let hi = luma[i].max(l).max(r).max(u).max(d);
            let lo = luma[i].min(l).min(r).min(u).min(d);
            if hi - lo > 0.08 + 0.12 * hi {
                for k in 0..3 {
                    let avg = (src[(i - 1) * 4 + k] as u32 + src[(i + 1) * 4 + k] as u32 + src[(i - width) * 4 + k] as u32 + src[(i + width) * 4 + k] as u32 + src[i * 4 + k] as u32 * 2) / 6;
                    rgba[i * 4 + k] = avg as u8;
                }
            }
        }
    }
    let _ = ORTHO_BACK;
    Image { width, height, rgba, depth }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::pt;

    fn scene() -> Scene {
        let mut s = Scene::default();
        s.floor_polygon(&[pt(-4000.0, -4000.0), pt(4000.0, -4000.0), pt(4000.0, 4000.0), pt(-4000.0, 4000.0)], 0.0, [200, 200, 200]);
        s.prism(&[pt(-500.0, -500.0), pt(500.0, -500.0), pt(500.0, 500.0), pt(-500.0, 500.0)], 0.0, 2000.0, [220, 80, 60], 255);
        s.center = v3(0.0, 0.0, 700.0);
        s.radius = 5000.0;
        s
    }

    #[test]
    fn onizleme_ggolge_dusurur_ve_dogru_boyutta_cikar() {
        let s = scene();
        let cam = Camera { target: s.center, yaw: 0.0, pitch: 0.9, dist: 9000.0, walk: false, ortho: false };
        let mut cache = Cache::default();
        let on = Settings { on: true, ..Settings::default() };
        let img = render(&s, &cam, 160, 120, &on, &mut cache);
        assert_eq!(img.rgba.len(), 160 * 120 * 4);
        let off = Settings { shadows: false, ao: false, ..on };
        let img2 = render(&s, &cam, 160, 120, &off, &mut Cache::default());
        // Gölge ve AO ışığı azaltmalı: toplam parlaklık daha düşük.
        let sum = |i: &Image| i.rgba.iter().step_by(4).map(|v| *v as u64).sum::<u64>();
        assert!(sum(&img) < sum(&img2), "{} {}", sum(&img), sum(&img2));
        // Derinlik tamponu dolu.
        assert!(img.depth.iter().any(|d| *d > 0.0));
    }

    #[test]
    fn gunes_yonu_birim_ve_yukarida() {
        let s = Settings::default().sun();
        assert!((s.dot(s) - 1.0).abs() < 1e-9 && s.z > 0.0);
    }
}
