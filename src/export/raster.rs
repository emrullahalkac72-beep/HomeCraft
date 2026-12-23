//! Kâğıt koordinatlarındaki sayfayı piksel görüntüye çevirir (PNG/JPG ve baskı önizleme).

use super::drawing::{Align, Prim, Rgb};
use super::font;
use crate::geometry::pt;
use tiny_skia::{Color, FillRule, LineCap, Paint, PathBuilder, Pixmap, Stroke, Transform};

struct Outline<'a> {
    pb: &'a mut PathBuilder,
    x: f32,
    y: f32,
    k: f32,
}

impl ttf_parser::OutlineBuilder for Outline<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.pb.move_to(self.x + x * self.k, self.y - y * self.k);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.pb.line_to(self.x + x * self.k, self.y - y * self.k);
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.pb.quad_to(self.x + a * self.k, self.y - b * self.k, self.x + x * self.k, self.y - y * self.k);
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.pb.cubic_to(self.x + a * self.k, self.y - b * self.k, self.x + c * self.k, self.y - d * self.k, self.x + x * self.k, self.y - y * self.k);
    }
    fn close(&mut self) {
        self.pb.close();
    }
}

fn paint(c: Rgb) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(c[0], c[1], c[2], 255);
    p.anti_alias = true;
    p
}

pub const MAX_PIXELS: f64 = 60e6;

/// `ppm`: kâğıt mm başına piksel.
pub fn render(page: &[Prim], width: f64, height: f64, ppm: f64) -> Result<Pixmap, String> {
    let ppm = ppm.min((MAX_PIXELS / (width * height)).sqrt());
    let (w, h) = ((width * ppm).round().max(1.0) as u32, (height * ppm).round().max(1.0) as u32);
    let mut pm = Pixmap::new(w, h).ok_or("Görüntü için bellek ayrılamadı.")?;
    pm.fill(Color::WHITE);
    let k = ppm as f32;
    let at = Transform::identity();
    let stroke_of = |w: f64| Stroke { width: (w as f32 * k).max(0.6), line_cap: LineCap::Square, ..Default::default() };
    for prim in page {
        match prim {
            Prim::Poly { pts, closed, fill, stroke, .. } => {
                if pts.len() < 2 {
                    continue;
                }
                let mut pb = PathBuilder::new();
                pb.move_to(pts[0].x as f32 * k, pts[0].y as f32 * k);
                pts[1..].iter().for_each(|p| pb.line_to(p.x as f32 * k, p.y as f32 * k));
                if *closed {
                    pb.close();
                }
                let Some(path) = pb.finish() else { continue };
                if let Some(c) = fill {
                    pm.fill_path(&path, &paint(*c), FillRule::Winding, at, None);
                }
                if let Some((c, w)) = stroke {
                    pm.stroke_path(&path, &paint(*c), &stroke_of(*w), at, None);
                }
            }
            Prim::Circle { c, r, fill, stroke, .. } => {
                let Some(path) = PathBuilder::from_circle(c.x as f32 * k, c.y as f32 * k, *r as f32 * k) else { continue };
                if let Some(c) = fill {
                    pm.fill_path(&path, &paint(*c), FillRule::Winding, at, None);
                }
                if let Some((c, w)) = stroke {
                    pm.stroke_path(&path, &paint(*c), &stroke_of(*w), at, None);
                }
            }
            Prim::Text { pos, text, size, color, align, angle, .. } => {
                let tr_text = crate::i18n::t(text);
                let text = &tr_text;
                let width = font::text_width(text, *size);
                let dx = match align {
                    Align::Left => 0.0,
                    Align::Center => -width / 2.0,
                    Align::Right => -width,
                };
                let origin = *pos + pt(dx, size * 0.35);
                let face = font::face();
                let scale = (*size * ppm) as f32 / face.units_per_em() as f32;
                let mut pb = PathBuilder::new();
                let mut x = origin.x as f32 * k;
                for ch in text.chars() {
                    let g = font::glyph(ch);
                    face.outline_glyph(g, &mut Outline { pb: &mut pb, x, y: origin.y as f32 * k, k: scale });
                    x += (font::advance(g) * size * ppm) as f32;
                }
                if let Some(path) = pb.finish() {
                    let t = Transform::from_rotate_at(*angle as f32, pos.x as f32 * k, pos.y as f32 * k);
                    pm.fill_path(&path, &paint(*color), FillRule::Winding, t, None);
                }
            }
        }
    }
    Ok(pm)
}

/// PNG veya JPG olarak kaydeder (uzantıya göre).
pub fn save_rgba(path: &std::path::Path, rgba: &[u8], w: u32, h: u32) -> Result<(), String> {
    let img = image::RgbaImage::from_raw(w, h, rgba.to_vec()).ok_or("Geçersiz görüntü boyutu.")?;
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let mut buf = Vec::new();
    let result = match ext.as_str() {
        "jpg" | "jpeg" => {
            let rgb = image::DynamicImage::ImageRgba8(img).to_rgb8();
            rgb.write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 92))
        }
        "png" => img.write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png),
        _ => return Err("Görsel uzantısı .png veya .jpg olmalıdır.".into()),
    };
    result.map_err(|e| format!("Görsel kaydedilemedi: {e}"))?;
    crate::platform::write(path, &buf).map_err(|e| format!("Görsel kaydedilemedi: {e}"))
}
