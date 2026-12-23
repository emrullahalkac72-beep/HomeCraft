//! ASCII DXF (AutoCAD R12). Model uzayı gerçek ölçü, birim mm, y ekseni yukarı.

use super::drawing::{Align, Layer, Prim};
use crate::geometry::{pt, Pt};
use std::fmt::Write;

fn group(s: &mut String, code: u16, value: impl std::fmt::Display) {
    let _ = writeln!(s, "{code:>3}\n{value}");
}

/// ASCII dışı karakterleri AutoCAD'in \U+XXXX biçimiyle yazar.
fn text_value(t: &str) -> String {
    t.chars()
        .map(|c| if c.is_ascii() && !c.is_control() { c.to_string() } else { format!("\\U+{:04X}", c as u32) })
        .collect()
}

fn color_index(layer: Layer) -> u8 {
    match layer {
        Layer::Room => 9,
        Layer::Wall => 7,
        Layer::Door => 1,
        Layer::Window => 5,
        Layer::Furniture => 8,
        Layer::Shape => 3,
        Layer::Dimension => 4,
        Layer::Text => 2,
        Layer::Frame => 7,
    }
}

fn line(s: &mut String, layer: Layer, a: Pt, b: Pt) {
    group(s, 0, "LINE");
    group(s, 8, layer.name());
    group(s, 10, format!("{:.3}", a.x));
    group(s, 20, format!("{:.3}", -a.y));
    group(s, 11, format!("{:.3}", b.x));
    group(s, 21, format!("{:.3}", -b.y));
}

/// `plot_scale`: yazı yüksekliği kâğıt mm × ölçek paydası.
pub fn render(world: &[Prim], plot_scale: f64) -> String {
    let mut s = String::new();
    group(&mut s, 0, "SECTION");
    group(&mut s, 2, "HEADER");
    group(&mut s, 9, "$ACADVER");
    group(&mut s, 1, "AC1009");
    group(&mut s, 9, "$INSUNITS");
    group(&mut s, 70, 4);
    group(&mut s, 0, "ENDSEC");
    group(&mut s, 0, "SECTION");
    group(&mut s, 2, "TABLES");
    group(&mut s, 0, "TABLE");
    group(&mut s, 2, "LTYPE");
    group(&mut s, 70, 1);
    group(&mut s, 0, "LTYPE");
    group(&mut s, 2, "CONTINUOUS");
    group(&mut s, 70, 0);
    group(&mut s, 3, "Solid line");
    group(&mut s, 72, 65);
    group(&mut s, 73, 0);
    group(&mut s, 40, "0.0");
    group(&mut s, 0, "ENDTAB");
    group(&mut s, 0, "TABLE");
    group(&mut s, 2, "LAYER");
    group(&mut s, 70, Layer::ALL.len());
    for l in Layer::ALL {
        group(&mut s, 0, "LAYER");
        group(&mut s, 2, l.name());
        group(&mut s, 70, 0);
        group(&mut s, 62, color_index(l));
        group(&mut s, 6, "CONTINUOUS");
    }
    group(&mut s, 0, "ENDTAB");
    group(&mut s, 0, "ENDSEC");
    group(&mut s, 0, "SECTION");
    group(&mut s, 2, "ENTITIES");
    for p in world {
        match p {
            Prim::Poly { pts, closed, stroke, fill, layer } => {
                // Oda dolguları ve açıklık maskeleri CAD'de gereksiz.
                let mask = stroke.is_none() && matches!(layer, Layer::Room | Layer::Door | Layer::Window);
                if mask && *layer != Layer::Room {
                    continue;
                }
                if stroke.is_none() && fill.is_none() {
                    continue;
                }
                let n = pts.len();
                for i in 0..n.saturating_sub(usize::from(!closed)) {
                    line(&mut s, *layer, pts[i], pts[(i + 1) % n]);
                }
            }
            Prim::Circle { c, r, layer, .. } => {
                group(&mut s, 0, "CIRCLE");
                group(&mut s, 8, layer.name());
                group(&mut s, 10, format!("{:.3}", c.x));
                group(&mut s, 20, format!("{:.3}", -c.y));
                group(&mut s, 40, format!("{r:.3}"));
            }
            Prim::Text { pos, text, size, align, angle, layer, .. } => {
                let tr_text = crate::i18n::t(text);
                let text = &tr_text;
                let h = size * plot_scale * 0.75;
                let up = pt(angle.to_radians().sin(), -angle.to_radians().cos());
                let base = *pos - up * (h * 0.5);
                group(&mut s, 0, "TEXT");
                group(&mut s, 8, layer.name());
                group(&mut s, 10, format!("{:.3}", base.x));
                group(&mut s, 20, format!("{:.3}", -base.y));
                group(&mut s, 40, format!("{h:.3}"));
                group(&mut s, 1, text_value(text));
                group(&mut s, 50, format!("{:.2}", -angle));
                let j = match align {
                    Align::Left => 0,
                    Align::Center => 1,
                    Align::Right => 2,
                };
                if j != 0 {
                    group(&mut s, 72, j);
                    group(&mut s, 11, format!("{:.3}", base.x));
                    group(&mut s, 21, format!("{:.3}", -base.y));
                }
            }
        }
    }
    group(&mut s, 0, "ENDSEC");
    group(&mut s, 0, "EOF");
    s
}
