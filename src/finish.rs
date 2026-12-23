//! Yüzey görünümü: renk ve doku (hazır desenler veya kullanıcının resmi).

use crate::project::{FloorMaterial, Room, WallFinish};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Tex {
    #[default]
    Plain,
    Parquet,
    Panel,
    Tile,
    Mosaic,
    Marble,
    Brick,
    Stone,
    Concrete,
    Carpet,
    Stripes,
    Diamond,
    /// Projeye eklenen resim.
    Image(u64),
}

impl Tex {
    pub const BUILTIN: [Tex; 12] = [Self::Plain, Self::Parquet, Self::Panel, Self::Tile, Self::Mosaic, Self::Marble, Self::Brick, Self::Stone, Self::Concrete, Self::Carpet, Self::Stripes, Self::Diamond];

    pub fn label(self) -> &'static str {
        match self {
            Self::Plain => "Düz boya",
            Self::Parquet => "Parke",
            Self::Panel => "Ahşap lambri",
            Self::Tile => "Karo seramik",
            Self::Mosaic => "Mozaik",
            Self::Marble => "Mermer",
            Self::Brick => "Tuğla",
            Self::Stone => "Taş",
            Self::Concrete => "Beton / sıva",
            Self::Carpet => "Halı",
            Self::Stripes => "Çizgili kâğıt",
            Self::Diamond => "Baklava desen",
            Self::Image(_) => "Resim",
        }
    }
    /// Desen seçildiğinde önerilen renk.
    pub fn natural_color(self) -> [u8; 3] {
        match self {
            Self::Plain => [228, 212, 188],
            Self::Parquet => [214, 172, 122],
            Self::Panel => [196, 154, 110],
            Self::Tile => [218, 228, 232],
            Self::Mosaic => [150, 188, 204],
            Self::Marble => [236, 232, 224],
            Self::Brick => [184, 92, 72],
            Self::Stone => [176, 168, 154],
            Self::Concrete => [194, 194, 190],
            Self::Carpet => [172, 160, 184],
            Self::Stripes => [224, 214, 196],
            Self::Diamond => [206, 214, 196],
            Self::Image(_) => [255, 255, 255],
        }
    }
    /// Desenin bir tekrarının genişliği (mm).
    pub fn default_size(self) -> f64 {
        match self {
            Self::Plain => 1000.0,
            Self::Parquet => 1200.0,
            Self::Panel => 900.0,
            Self::Tile => 600.0,
            Self::Mosaic => 400.0,
            Self::Marble => 1500.0,
            Self::Brick => 500.0,
            Self::Stone => 1200.0,
            Self::Concrete => 1500.0,
            Self::Carpet => 800.0,
            Self::Stripes => 600.0,
            Self::Diamond => 500.0,
            Self::Image(_) => 1000.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Finish {
    /// Desen bu renkle boyanır (resimde beyaz = olduğu gibi).
    pub color: [u8; 3],
    pub texture: Tex,
    /// Desen tekrar genişliği (mm).
    pub size: f64,
}

impl Finish {
    pub fn new(color: [u8; 3], texture: Tex) -> Self {
        Self { color, texture, size: texture.default_size() }
    }
}

pub fn floor_default(material: FloorMaterial) -> Finish {
    let tex = match material {
        FloorMaterial::Parquet | FloorMaterial::Deck => Tex::Parquet,
        FloorMaterial::Ceramic => Tex::Tile,
        FloorMaterial::Marble => Tex::Marble,
        FloorMaterial::Carpet => Tex::Carpet,
        FloorMaterial::Concrete => Tex::Concrete,
    };
    Finish::new(material.color(), tex)
}

pub fn wall_default(finish: WallFinish, color: [u8; 3]) -> Finish {
    match finish {
        WallFinish::Paint => Finish::new(color, Tex::Plain),
        WallFinish::Tile => Finish { size: 300.0, ..Finish::new(color, Tex::Tile) },
        WallFinish::Wallpaper => Finish::new(color, Tex::Stripes),
        WallFinish::Wood => Finish::new([196, 154, 110], Tex::Panel),
    }
}

impl Room {
    pub fn floor_finish(&self) -> Finish {
        self.floor_look.unwrap_or_else(|| floor_default(self.floor_material))
    }
    pub fn wall_look_or_default(&self) -> Finish {
        self.wall_look.unwrap_or_else(|| wall_default(self.wall_finish, self.wall_color))
    }
}

/// Projeyle birlikte saklanan doku resmi.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CustomTexture {
    pub id: u64,
    pub name: String,
    /// JPEG, base64.
    pub data: String,
    pub width: u32,
    pub height: u32,
    pub average: [u8; 3],
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn b64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() { B64[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' });
        }
    }
    out
}

fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let (mut n, mut bits) = (0u32, 0);
    for b in s.bytes().take_while(|b| *b != b'=') {
        n = n << 6 | B64.iter().position(|x| *x == b)? as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((n >> bits) as u8);
        }
    }
    Some(out)
}

const MAX_IMAGE: u32 = 512;

impl CustomTexture {
    /// PNG/JPG dosyasını küçültüp projeye eklenebilir hale getirir; saydamlık beyaza karıştırılır.
    pub fn load(id: u64, path: &std::path::Path) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("Resim okunamadı: {e}"))?;
        let name = path.file_stem().map_or_else(|| "Resim".into(), |s| s.to_string_lossy().into_owned());
        Self::from_bytes(id, &name, &bytes)
    }

    /// Bellekteki PNG/JPG verisinden (web sürümü için).
    pub fn from_bytes(id: u64, name: &str, bytes: &[u8]) -> Result<Self, String> {
        let img = image::load_from_memory(bytes).map_err(|e| format!("Resim okunamadı (PNG veya JPG olmalı): {e}"))?;
        let img = if img.width().max(img.height()) > MAX_IMAGE { img.thumbnail(MAX_IMAGE, MAX_IMAGE) } else { img };
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        let rgb = image::RgbImage::from_fn(w, h, |x, y| {
            let p = rgba.get_pixel(x, y).0;
            let a = p[3] as u32;
            image::Rgb([0, 1, 2].map(|k| ((p[k] as u32 * a + 255 * (255 - a)) / 255) as u8))
        });
        let mut sum = [0u64; 3];
        for p in rgb.pixels() {
            for k in 0..3 {
                sum[k] += p.0[k] as u64;
            }
        }
        let mut data = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut data, 85).encode_image(&rgb).map_err(|e| format!("Resim işlenemedi: {e}"))?;
        Ok(Self { id, name: name.to_string(), data: b64_encode(&data), width: w, height: h, average: sum.map(|s| (s / (w as u64 * h as u64)) as u8) })
    }
}

/// Yüzeyin 2B planda ve dokusuz görünümde kullanılan tek rengi.
pub fn flat_color(f: &Finish, textures: &[CustomTexture]) -> [u8; 3] {
    match f.texture {
        Tex::Image(id) => textures.iter().find(|t| t.id == id).map_or(f.color, |t| mix(t.average, f.color)),
        _ => f.color,
    }
}

fn mix(a: [u8; 3], tint: [u8; 3]) -> [u8; 3] {
    [0, 1, 2].map(|k| (a[k] as u32 * tint[k] as u32 / 255) as u8)
}

pub struct Level {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[u8; 3]>,
}

/// Küçültülmüş kopyalarıyla doku; uzak yüzeyler titreşmesin diye.
pub struct Mips {
    pub levels: Vec<Level>,
    /// Yükseklik / genişlik.
    pub aspect: f64,
}

fn mips(base: Level) -> Mips {
    let aspect = base.h as f64 / base.w as f64;
    let mut levels = vec![base];
    loop {
        let l = &levels[levels.len() - 1];
        if l.w <= 4 || l.h <= 4 {
            break;
        }
        let (w, h) = (l.w / 2, l.h / 2);
        let mut px = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let q = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| l.px[(2 * y + dy) * l.w + 2 * x + dx]);
                px.push([0, 1, 2].map(|k| (q.iter().map(|c| c[k] as u32).sum::<u32>() / 4) as u8));
            }
        }
        levels.push(Level { w, h, px });
    }
    Mips { levels, aspect }
}

fn hash(x: i64, y: i64, seed: i64) -> f32 {
    let mut n = (x.wrapping_mul(374761393) ^ y.wrapping_mul(668265263) ^ seed.wrapping_mul(2246822519)) as u64;
    n = (n ^ (n >> 13)).wrapping_mul(1274126177);
    ((n ^ (n >> 16)) & 0xffff) as f32 / 65535.0
}

/// `period` hücrede kendini yineleyen yumuşak gürültü.
fn noise(u: f32, v: f32, period: i64, seed: i64) -> f32 {
    let (x, y) = (u * period as f32, v * period as f32);
    let (ix, iy) = (x.floor() as i64, y.floor() as i64);
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (fx, fy) = (s(x - ix as f32), s(y - iy as f32));
    let at = |dx: i64, dy: i64| hash((ix + dx).rem_euclid(period), (iy + dy).rem_euclid(period), seed);
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * fx;
    let bottom = at(0, 1) + (at(1, 1) - at(0, 1)) * fx;
    top + (bottom - top) * fy
}

/// (parlaklık, derz mi) — u,v ∈ [0,1).
fn pattern(tex: Tex, u: f32, v: f32) -> (f32, bool) {
    let frac = |x: f32| x - x.floor();
    match tex {
        Tex::Plain | Tex::Image(_) => (1.0, false),
        Tex::Parquet | Tex::Panel => {
            // Lambride tahtalar dikeydir.
            let (along, across, n) = if tex == Tex::Panel { (v, u, 6.0) } else { (u, v, 8.0) };
            let row = (across * n).floor() as i64;
            let shift = hash(row, 0, 3);
            let half = i64::from(frac(along + shift) >= 0.55);
            let joint = frac(along + shift) < 0.006 || (frac(along + shift) - 0.55).abs() < 0.003;
            let grain = noise(along, across * 6.0, 6, 11) * 0.08 + noise(along * 3.0, across * 12.0, 8, 5) * 0.05;
            let shade = 0.86 + hash(row, half, 7) * 0.14 + grain - 0.05;
            (if joint || frac(across * n) < 0.035 { shade * 0.72 } else { shade }, false)
        }
        Tex::Tile | Tex::Mosaic => {
            let n = if tex == Tex::Tile { 1.0 } else { 4.0 };
            let (x, y) = (u * n, v * n);
            let grout = 0.008 * n;
            if frac(x) < grout || frac(y) < grout {
                (0.72, false)
            } else {
                let base = if tex == Tex::Tile { 0.98 } else { 0.82 + hash(x as i64, y as i64, 9) * 0.18 };
                (base + noise(u, v, 12, 4) * 0.05 - 0.025, false)
            }
        }
        Tex::Marble => {
            let warp = noise(u, v, 4, 1) * 2.0 + noise(u, v, 9, 2);
            let vein = ((u + v + warp * 0.6) * std::f32::consts::TAU * 2.0).sin().abs();
            (1.0 - (1.0 - vein).powi(6) * 0.28 - noise(u, v, 24, 8) * 0.05, false)
        }
        Tex::Brick => {
            let row = (v * 6.0).floor();
            let x = u * 2.0 + if row as i64 % 2 == 0 { 0.0 } else { 0.5 };
            if frac(v * 6.0) < 0.13 || frac(x) < 0.035 {
                (1.0, true)
            } else {
                (0.82 + hash(x.floor() as i64 % 2, row as i64, 13) * 0.18 + noise(u, v, 40, 3) * 0.1 - 0.05, false)
            }
        }
        Tex::Stone => {
            let (x, y) = (u * 5.0, v * 5.0);
            let (mut d1, mut d2, mut id) = (9.0f32, 9.0f32, 0);
            for dx in -1..=1 {
                for dy in -1..=1 {
                    let (cx, cy) = (x.floor() as i64 + dx, y.floor() as i64 + dy);
                    let (wx, wy) = (cx.rem_euclid(5), cy.rem_euclid(5));
                    let (px, py) = (cx as f32 + 0.15 + hash(wx, wy, 21) * 0.7, cy as f32 + 0.15 + hash(wx, wy, 22) * 0.7);
                    let d = (x - px).hypot(y - py);
                    if d < d1 {
                        (d2, d1, id) = (d1, d, wx * 5 + wy);
                    } else if d < d2 {
                        d2 = d;
                    }
                }
            }
            if d2 - d1 < 0.07 {
                (0.6, true)
            } else {
                (0.78 + hash(id, 1, 23) * 0.22 + noise(u, v, 32, 6) * 0.1 - 0.05, false)
            }
        }
        Tex::Concrete => (0.9 + noise(u, v, 6, 31) * 0.12 + noise(u, v, 48, 32) * 0.08 - 0.06, false),
        Tex::Carpet => (0.84 + noise(u, v, 128, 41) * 0.26 + noise(u, v, 8, 42) * 0.06 - 0.08, false),
        Tex::Stripes => (if frac(u * 6.0) < 0.5 { 1.0 } else if (frac(u * 6.0) - 0.75).abs() < 0.04 { 0.96 } else { 0.87 }, false),
        Tex::Diamond => {
            let d = (frac(u * 2.0) - 0.5).abs() + (frac(v * 2.0) - 0.5).abs();
            (if (d - 0.5).abs() < 0.03 { 0.8 } else if d < 0.1 { 0.86 } else { 1.0 }, false)
        }
    }
}

const SIZE: usize = 256;

fn generate(tex: Tex, color: [u8; 3]) -> Level {
    let mut px = Vec::with_capacity(SIZE * SIZE);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (shade, joint) = pattern(tex, (x as f32 + 0.5) / SIZE as f32, (y as f32 + 0.5) / SIZE as f32);
            px.push(if joint {
                [0, 1, 2].map(|_| (205.0 * shade) as u8)
            } else {
                color.map(|c| (c as f32 * shade).clamp(0.0, 255.0) as u8)
            });
        }
    }
    Level { w: SIZE, h: SIZE, px }
}

thread_local! {
    static CACHE: RefCell<HashMap<(Tex, [u8; 3], usize), Arc<Mips>>> = RefCell::new(HashMap::new());
}

/// Görünümün dokusu; düz boya veya bulunamayan resim için `None`.
pub fn texture(f: &Finish, textures: &[CustomTexture]) -> Option<Arc<Mips>> {
    let custom = match f.texture {
        Tex::Plain => return None,
        Tex::Image(id) => Some(textures.iter().find(|t| t.id == id)?),
        _ => None,
    };
    let key = (f.texture, f.color, custom.map_or(0, |t| t.data.len()));
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(m) = cache.get(&key) {
            return Some(m.clone());
        }
        let level = match custom {
            Some(t) => {
                let img = image::load_from_memory(&b64_decode(&t.data)?).ok()?.to_rgb8();
                Level { w: img.width() as usize, h: img.height() as usize, px: img.pixels().map(|p| mix(p.0, f.color)).collect() }
            }
            None => generate(f.texture, f.color),
        };
        if cache.len() > 96 {
            cache.clear();
        }
        let m = Arc::new(mips(level));
        cache.insert(key, m.clone());
        Some(m)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_gidis_donus() {
        for n in 0..10 {
            let data: Vec<u8> = (0..n).map(|i| (i * 37 + 5) as u8).collect();
            assert_eq!(b64_decode(&b64_encode(&data)).unwrap(), data);
        }
        assert_eq!(b64_encode(b"Man"), "TWFu");
        assert_eq!(b64_encode(b"Ma"), "TWE=");
    }

    #[test]
    fn hazir_desenler_uretilir_ve_resim_yuklenir() {
        for t in Tex::BUILTIN {
            let f = Finish::new([200, 120, 80], t);
            assert_eq!(texture(&f, &[]).is_some(), t != Tex::Plain, "{}", t.label());
        }
        let path = std::env::temp_dir().join("evplani_doku.png");
        image::RgbImage::from_fn(900, 450, |x, _| image::Rgb(if x < 450 { [255, 0, 0] } else { [0, 0, 255] })).save(&path).unwrap();
        let t = CustomTexture::load(5, &path).unwrap();
        assert_eq!((t.width, t.height), (512, 256));
        let f = Finish::new([255, 255, 255], Tex::Image(5));
        let m = texture(&f, std::slice::from_ref(&t)).unwrap();
        assert!((m.aspect - 0.5).abs() < 1e-9);
        assert!(m.levels[0].px[10][0] > 240 && m.levels[0].px[500][2] > 240);
        assert!(CustomTexture::load(6, std::path::Path::new("/yok.png")).is_err());
    }
}
