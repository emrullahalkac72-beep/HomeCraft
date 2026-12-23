//! Ölçekli SVG: birim kâğıt mm'sidir.

use super::drawing::{Align, Prim, Rgb};
use std::fmt::Write;

pub(crate) fn hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub fn render(page: &[Prim], width: f64, height: f64, title: &str) -> String {
    let mut s = String::new();
    let _ = writeln!(s, r#"<?xml version="1.0" encoding="UTF-8"?>"#);
    let _ = writeln!(s, r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}mm" height="{height}mm" viewBox="0 0 {width} {height}">"#);
    let _ = writeln!(s, "<title>{}</title>", esc(title));
    let _ = writeln!(s, r#"<rect width="100%" height="100%" fill="white"/>"#);
    let _ = writeln!(s, r#"<g font-family="DejaVu Sans, Arial, sans-serif" stroke-linecap="square">"#);
    let paint = |fill: &Option<Rgb>, stroke: &Option<(Rgb, f64)>| {
        let f = fill.map_or("none".to_string(), hex);
        match stroke {
            Some((c, w)) => format!(r#"fill="{f}" stroke="{}" stroke-width="{w}""#, hex(*c)),
            None => format!(r#"fill="{f}""#),
        }
    };
    for p in page {
        match p {
            Prim::Poly { pts, closed, fill, stroke, .. } => {
                let coords: Vec<String> = pts.iter().map(|p| format!("{:.3},{:.3}", p.x, p.y)).collect();
                let tag = if *closed { "polygon" } else { "polyline" };
                let _ = writeln!(s, r#"<{tag} points="{}" {}/>"#, coords.join(" "), paint(fill, stroke));
            }
            Prim::Circle { c, r, fill, stroke, .. } => {
                let _ = writeln!(s, r#"<circle cx="{:.3}" cy="{:.3}" r="{r:.3}" {}/>"#, c.x, c.y, paint(fill, stroke));
            }
            Prim::Text { pos, text, size, color, align, angle, .. } => {
                let tr_text = crate::i18n::t(text);
                let text = &tr_text;
                let anchor = match align {
                    Align::Left => "start",
                    Align::Center => "middle",
                    Align::Right => "end",
                };
                let rotate = if *angle != 0.0 { format!(r#" transform="rotate({angle:.2} {:.3} {:.3})""#, pos.x, pos.y) } else { String::new() };
                let _ = writeln!(
                    s,
                    r#"<text x="{:.3}" y="{:.3}" font-size="{size}" text-anchor="{anchor}" fill="{}"{rotate}>{}</text>"#,
                    pos.x,
                    pos.y + size * 0.35,
                    hex(*color),
                    esc(text)
                );
            }
        }
    }
    s.push_str("</g>\n</svg>\n");
    s
}
