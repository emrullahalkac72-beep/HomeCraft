//! Vektörel PDF 1.7 yazıcı. DejaVu Sans gömülür (Identity-H), metin aranabilir kalır.

use super::drawing::{Align, Prim, Rgb};
use super::font;
use std::collections::BTreeMap;
use std::fmt::Write;

pub struct Page {
    pub width: f64,
    pub height: f64,
    pub prims: Vec<Prim>,
}

const PT_PER_MM: f64 = 72.0 / 25.4;

fn color(c: Rgb, op: &str) -> String {
    format!("{:.3} {:.3} {:.3} {op}", c[0] as f64 / 255.0, c[1] as f64 / 255.0, c[2] as f64 / 255.0)
}

fn circle_path(s: &mut String, x: f64, y: f64, r: f64) {
    let k = 0.552_284_75 * r;
    let _ = writeln!(s, "{:.3} {:.3} m", x + r, y);
    let _ = writeln!(s, "{:.3} {:.3} {:.3} {:.3} {:.3} {:.3} c", x + r, y + k, x + k, y + r, x, y + r);
    let _ = writeln!(s, "{:.3} {:.3} {:.3} {:.3} {:.3} {:.3} c", x - k, y + r, x - r, y + k, x - r, y);
    let _ = writeln!(s, "{:.3} {:.3} {:.3} {:.3} {:.3} {:.3} c", x - r, y - k, x - k, y - r, x, y - r);
    let _ = writeln!(s, "{:.3} {:.3} {:.3} {:.3} {:.3} {:.3} c h", x + k, y - r, x + r, y - k, x + r, y);
}

fn finish_path(s: &mut String, fill: &Option<Rgb>, stroke: &Option<(Rgb, f64)>) {
    if let Some(c) = fill {
        let _ = writeln!(s, "{}", color(*c, "rg"));
    }
    if let Some((c, w)) = stroke {
        let _ = writeln!(s, "{} {:.3} w", color(*c, "RG"), w * PT_PER_MM);
    }
    s.push_str(match (fill.is_some(), stroke.is_some()) {
        (true, true) => "B\n",
        (true, false) => "f\n",
        (false, true) => "S\n",
        (false, false) => "n\n",
    });
}

fn content(page: &Page, used: &mut BTreeMap<u16, char>) -> String {
    let mut s = String::from("2 J 0 j\n");
    let x = |v: f64| v * PT_PER_MM;
    let y = |v: f64| (page.height - v) * PT_PER_MM;
    for p in &page.prims {
        match p {
            Prim::Poly { pts, closed, fill, stroke, .. } => {
                if pts.len() < 2 {
                    continue;
                }
                let _ = writeln!(s, "{:.3} {:.3} m", x(pts[0].x), y(pts[0].y));
                for p in &pts[1..] {
                    let _ = writeln!(s, "{:.3} {:.3} l", x(p.x), y(p.y));
                }
                if *closed {
                    s.push_str("h\n");
                }
                finish_path(&mut s, fill, stroke);
            }
            Prim::Circle { c, r, fill, stroke, .. } => {
                circle_path(&mut s, x(c.x), y(c.y), r * PT_PER_MM);
                finish_path(&mut s, fill, stroke);
            }
            Prim::Text { pos, text, size, color: c, align, angle, .. } => {
                let tr_text = crate::i18n::t(text);
                let text = &tr_text;
                let width = font::text_width(text, *size);
                let dx = match align {
                    Align::Left => 0.0,
                    Align::Center => -width / 2.0,
                    Align::Right => -width,
                };
                let (sin, cos) = angle.to_radians().sin_cos();
                // Kâğıt koordinatında (y aşağı) taban çizgisi başlangıcı.
                let dy = size * 0.35;
                let bx = pos.x + dx * cos - dy * sin;
                let by = pos.y + dx * sin + dy * cos;
                let hex: String = text
                    .chars()
                    .map(|ch| {
                        let g = font::glyph(ch);
                        used.entry(g.0).or_insert(ch);
                        format!("{:04X}", g.0)
                    })
                    .collect();
                let _ = writeln!(
                    s,
                    "BT /F1 {:.3} Tf {} {:.5} {:.5} {:.5} {:.5} {:.3} {:.3} Tm <{hex}> Tj ET",
                    size * PT_PER_MM,
                    color(*c, "rg"),
                    cos,
                    -sin,
                    sin,
                    cos,
                    x(bx),
                    y(by)
                );
            }
        }
    }
    s
}

fn utf16_hex(s: &str) -> String {
    s.encode_utf16().map(|u| format!("{u:04X}")).collect()
}

fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
    let z = miniz_oxide::deflate::compress_to_vec_zlib(data, 6);
    let mut out = format!("<< {dict} /Filter /FlateDecode /Length {} >>\nstream\n", z.len()).into_bytes();
    out.extend(z);
    out.extend_from_slice(b"\nendstream");
    out
}

/// `author` ve `title` belge bilgilerine yazılır.
pub fn render(pages: &[Page], title: &str, author: &str) -> Vec<u8> {
    let mut used = BTreeMap::new();
    let contents: Vec<String> = pages.iter().map(|p| content(p, &mut used)).collect();
    let face = font::face();
    let em = 1000.0 / face.units_per_em() as f64;

    // 1 Catalog, 2 Pages, 3 Type0, 4 CIDFont, 5 Descriptor, 6 FontFile, 7 ToUnicode, 8 Info, sonra sayfalar.
    let first_page = 9;
    let mut objs: Vec<Vec<u8>> = Vec::new();
    objs.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    let kids: Vec<String> = (0..pages.len()).map(|i| format!("{} 0 R", first_page + i * 2)).collect();
    objs.push(format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), pages.len()).into_bytes());
    objs.push(b"<< /Type /Font /Subtype /Type0 /BaseFont /DejaVuSans /Encoding /Identity-H /DescendantFonts [4 0 R] /ToUnicode 7 0 R >>".to_vec());
    let widths: String = used.keys().map(|g| format!("{g} [{:.0}] ", font::advance(ttf_parser::GlyphId(*g)) * 1000.0)).collect();
    objs.push(
        format!("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /DejaVuSans /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 5 0 R /CIDToGIDMap /Identity /DW 600 /W [{widths}] >>")
            .into_bytes(),
    );
    let bb = face.global_bounding_box();
    objs.push(
        format!(
            "<< /Type /FontDescriptor /FontName /DejaVuSans /Flags 32 /FontBBox [{:.0} {:.0} {:.0} {:.0}] /ItalicAngle 0 /Ascent {:.0} /Descent {:.0} /CapHeight 729 /StemV 80 /FontFile2 6 0 R >>",
            bb.x_min as f64 * em,
            bb.y_min as f64 * em,
            bb.x_max as f64 * em,
            bb.y_max as f64 * em,
            face.ascender() as f64 * em,
            face.descender() as f64 * em
        )
        .into_bytes(),
    );
    objs.push(stream(&format!("/Length1 {}", font::FONT.len()), font::FONT));
    let mut cmap = String::from("/CIDInit /ProcSet findresource begin 12 dict begin begincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Adobe-Identity-UCS def /CMapType 2 def\n1 begincodespacerange <0000> <FFFF> endcodespacerange\n");
    let entries: Vec<_> = used.iter().collect();
    for chunk in entries.chunks(100) {
        let _ = writeln!(cmap, "{} beginbfchar", chunk.len());
        for (g, c) in chunk {
            let _ = writeln!(cmap, "<{g:04X}> <{}>", utf16_hex(&c.to_string()));
        }
        cmap.push_str("endbfchar\n");
    }
    cmap.push_str("endcmap CMapName currentdict /CMap defineresource pop end end\n");
    objs.push(stream("", cmap.as_bytes()));
    objs.push(
        format!(
            "<< /Title <FEFF{}> /Author <FEFF{}> /Creator <FEFF{}> /Producer <FEFF{}> >>",
            utf16_hex(title),
            utf16_hex(author),
            utf16_hex(&format!("{} {}", crate::project::APP_NAME, crate::project::APP_VERSION)),
            utf16_hex(author)
        )
        .into_bytes(),
    );
    for (i, (p, c)) in pages.iter().zip(&contents).enumerate() {
        objs.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.3} {:.3}] /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>",
                p.width * PT_PER_MM,
                p.height * PT_PER_MM,
                first_page + i * 2 + 1
            )
            .into_bytes(),
        );
        objs.push(stream("", c.as_bytes()));
    }

    let mut out: Vec<u8> = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).bytes());
    for o in offsets {
        out.extend(format!("{o:010} 00000 n \n").bytes());
    }
    out.extend(format!("trailer\n<< /Size {} /Root 1 0 R /Info 8 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).bytes());
    out
}
