//! Gömülü DejaVu Sans (Türkçe karakter desteği) ölçüleri.

use std::sync::OnceLock;
use ttf_parser::{Face, GlyphId};

pub const FONT: &[u8] = include_bytes!("../../assets/DejaVuSans.ttf");

pub fn face() -> &'static Face<'static> {
    static FACE: OnceLock<Face<'static>> = OnceLock::new();
    FACE.get_or_init(|| Face::parse(FONT, 0).expect("gömülü yazı tipi bozuk"))
}

pub fn glyph(c: char) -> GlyphId {
    face().glyph_index(c).or_else(|| face().glyph_index('?')).unwrap_or(GlyphId(0))
}

/// Em biriminde ilerleme genişliği.
pub fn advance(g: GlyphId) -> f64 {
    face().glyph_hor_advance(g).unwrap_or(0) as f64 / face().units_per_em() as f64
}

/// `size` em yüksekliğindeki metnin genişliği.
pub fn text_width(text: &str, size: f64) -> f64 {
    text.chars().map(|c| advance(glyph(c))).sum::<f64>() * size
}
