//! Pafta düzeni, raporlar ve dışa aktarma (SVG, DXF, PDF, PNG/JPG, CSV).

pub mod drawing;
pub mod dxf;
pub mod font;
pub mod pdf;
pub mod raster;
pub mod svg;

use crate::constraints::{analyze, DISCLAIMER};
use crate::cost::{compute, money, PRICE_NOTE};
use crate::geometry::{pt, Pt};
use crate::materials::takeoff;
use crate::project::{floor_name, Project, APP_NAME, PUBLISHER};
use drawing::{Align, DrawOptions, Layer, Prim, INK, WHITE};
use pdf::Page;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Paper {
    A4,
    #[default]
    A3,
    A2,
}

impl Paper {
    pub const ALL: [Paper; 3] = [Paper::A4, Paper::A3, Paper::A2];
    pub fn label(self) -> &'static str {
        match self {
            Paper::A4 => "A4",
            Paper::A3 => "A3",
            Paper::A2 => "A2",
        }
    }
    /// Yatay (genişlik, yükseklik) mm.
    pub fn size(self) -> (f64, f64) {
        match self {
            Paper::A4 => (297.0, 210.0),
            Paper::A3 => (420.0, 297.0),
            Paper::A2 => (594.0, 420.0),
        }
    }
}

pub const SCALES: [f64; 7] = [20.0, 50.0, 75.0, 100.0, 125.0, 200.0, 500.0];

#[derive(Clone, Copy, Debug)]
pub struct SheetOptions {
    pub paper: Paper,
    /// İstenen ölçek paydası; sığmazsa bir üst standart ölçek kullanılır.
    pub scale: f64,
    pub draw: DrawOptions,
}

impl SheetOptions {
    pub fn from_project(p: &Project) -> Self {
        Self { paper: Paper::A3, scale: p.settings.scale, draw: DrawOptions { unit: p.settings.unit, opening_codes: true, ..Default::default() } }
    }
}

const MARGIN: f64 = 10.0;
const TITLE_H: f64 = 26.0;

fn frame(out: &mut Vec<Prim>, w: f64, h: f64, project: &Project, sheet: &str, scale_text: &str) {
    let rect = |x0: f64, y0: f64, x1: f64, y1: f64, fill| Prim::Poly {
        pts: vec![pt(x0, y0), pt(x1, y0), pt(x1, y1), pt(x0, y1)],
        closed: true,
        fill,
        stroke: Some((INK, 0.35)),
        layer: Layer::Frame,
    };
    out.push(rect(MARGIN, MARGIN, w - MARGIN, h - MARGIN, None));
    let top = h - MARGIN - TITLE_H;
    out.push(rect(MARGIN, top, w - MARGIN, h - MARGIN, Some(WHITE)));
    let cols = [MARGIN, MARGIN + (w - 2.0 * MARGIN) * 0.40, MARGIN + (w - 2.0 * MARGIN) * 0.72, w - MARGIN];
    for x in &cols[1..3] {
        out.push(Prim::line(pt(*x, top), pt(*x, h - MARGIN), INK, 0.25, Layer::Frame));
    }
    let mut t = |x: f64, y: f64, s: String, size: f64| out.push(Prim::text(pt(x, y), s, size, INK, Align::Left, Layer::Frame));
    let client = if project.client.is_empty() { "—".to_string() } else { project.client.clone() };
    t(cols[0] + 3.0, top + 7.0, clip(&project.name, 42), 4.5);
    t(cols[0] + 3.0, top + 14.5, format!("İşveren: {}", clip(&client, 40)), 2.8);
    t(cols[0] + 3.0, top + 20.5, sheet.to_string(), 2.8);
    t(cols[1] + 3.0, top + 7.0, format!("Yayıncı: {PUBLISHER}"), 3.0);
    t(cols[1] + 3.0, top + 13.5, format!("Oluşturan: {}", clip(&project.creator, 36)), 3.0);
    t(cols[1] + 3.0, top + 20.0, format!("Yazılım: {APP_NAME}"), 2.6);
    t(cols[2] + 3.0, top + 7.0, scale_text.to_string(), 3.4);
    t(cols[2] + 3.0, top + 14.0, format!("Ölçü birimi: {}", project.settings.unit.label()), 2.8);
    t(cols[2] + 3.0, top + 20.5, "Ön tasarım — ruhsat projesi değildir".into(), 2.4);
}

fn clip(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n - 1).collect::<String>())
    }
}

/// Pafta listesi: (kat, blok). Çok bloklu planda her kat için her blok ayrı paftadır; blok 0 = tüm kat.
pub fn plan_sheets(project: &Project) -> Vec<(usize, u32)> {
    let mut out = Vec::new();
    for (i, f) in project.floors.iter().enumerate() {
        let mut blocks: Vec<u32> = f.rooms.iter().map(|r| r.block).filter(|b| *b > 0).collect();
        blocks.sort_unstable();
        blocks.dedup();
        if blocks.len() > 1 {
            out.extend(blocks.into_iter().map(|b| (i, b)));
        } else {
            out.push((i, 0));
        }
    }
    out
}

/// Katın yalnız bir bloğa ait parçası.
fn block_part(f: &crate::project::Floor, block: u32) -> crate::project::Floor {
    let mut pts = Vec::new();
    for v in f.room_views() {
        if v.room.is_some_and(|r| r.block == block) {
            pts.extend(v.face.axis.iter().copied());
        }
    }
    let mut b = crate::geometry::Bounds::of(&pts);
    if !b.is_valid() {
        return f.clone();
    }
    // Duvar kalınlığı ve dış ölçü çizgileri için pay.
    b.min = pt(b.min.x - 600.0, b.min.y - 600.0);
    b.max = pt(b.max.x + 600.0, b.max.y + 600.0);
    let mid = |a: Pt, c: Pt| (a + c) * 0.5;
    let mut out = f.clone();
    out.walls.retain(|w| b.contains(mid(w.a, w.b)));
    let kept: Vec<u64> = out.walls.iter().map(|w| w.id).collect();
    out.openings.retain(|o| kept.contains(&o.wall));
    out.rooms.retain(|r| r.block == block);
    out.furniture.retain(|x| b.contains(x.pos));
    out.shapes.retain(|s| s.points.iter().any(|p| b.contains(*p)));
    out.dims.retain(|d| b.contains(d.c.unwrap_or_else(|| mid(d.a, d.b))));
    out
}

/// Bir katın ölçekli teknik çizim paftası. Dönen ikinci değer kullanılan ölçektir.
pub fn floor_sheet(project: &Project, floor: usize, opt: &SheetOptions) -> (Page, f64) {
    sheet(project, floor, 0, opt)
}

/// Kat ve (varsa) blok paftası.
pub fn sheet(project: &Project, floor: usize, block: u32, opt: &SheetOptions) -> (Page, f64) {
    let (w, h) = opt.paper.size();
    let empty = Default::default();
    let whole = project.floors.get(floor).unwrap_or(&empty);
    let part;
    let f = if block > 0 {
        part = block_part(whole, block);
        &part
    } else {
        whole
    };
    let mut world = drawing::plan(f, &project.textures, &DrawOptions { scale: Some(opt.scale), ..opt.draw });
    let mut bb = drawing::bounds(&world);
    let area_w = w - 2.0 * MARGIN - 10.0;
    let area_h = h - 2.0 * MARGIN - TITLE_H - 10.0;
    let fits = |s: f64| bb.width() / s <= area_w && bb.height() / s <= area_h;
    let scale = if !bb.is_valid() || fits(opt.scale) {
        opt.scale
    } else {
        SCALES.into_iter().find(|s| *s > opt.scale && fits(*s)).unwrap_or(1000.0)
    };
    if (scale - opt.scale).abs() > 1e-9 {
        // Ölçek değişti: yazılar yeni ölçeğe göre yeniden sığdırılır.
        world = drawing::plan(f, &project.textures, &DrawOptions { scale: Some(scale), ..opt.draw });
        bb = drawing::bounds(&world);
    }
    let center = pt(w / 2.0, MARGIN + (h - 2.0 * MARGIN - TITLE_H) / 2.0);
    let offset = if bb.is_valid() { center - bb.center() * (1.0 / scale) } else { center };
    let mut prims: Vec<Prim> = world.iter().map(|p| p.map(1.0 / scale, offset)).collect();
    let title = if block > 0 { format!("Kat planı — {} · {} blok", floor_name(floor), crate::planner::block_letter(block)) } else { format!("Kat planı — {}", floor_name(floor)) };
    frame(&mut prims, w, h, project, &title, &format!("Ölçek 1:{scale:.0} ({})", opt.paper.label()));
    (Page { width: w, height: h, prims }, scale)
}

/// Tablo sayfaları üreten basit akış düzeni (A4 dikey).
struct Report<'a> {
    project: &'a Project,
    pages: Vec<Page>,
    y: f64,
    title: String,
}

const RW: f64 = 210.0;
const RH: f64 = 297.0;

impl<'a> Report<'a> {
    fn new(project: &'a Project) -> Self {
        Self { project, pages: Vec::new(), y: RH, title: String::new() }
    }
    fn page(&mut self) {
        let mut prims = Vec::new();
        frame(&mut prims, RW, RH, self.project, &self.title, "Rapor");
        self.pages.push(Page { width: RW, height: RH, prims });
        self.y = MARGIN + 8.0;
    }
    fn room(&mut self, need: f64) -> bool {
        if self.y + need > RH - MARGIN - TITLE_H - 3.0 {
            self.page();
            return true;
        }
        false
    }
    fn put(&mut self, x: f64, text: String, size: f64, align: Align) {
        let y = self.y;
        if let Some(p) = self.pages.last_mut() {
            p.prims.push(Prim::text(pt(x, y), text, size, INK, align, Layer::Text));
        }
    }
    fn section(&mut self, title: &str) {
        self.title = title.to_string();
        self.page();
        self.put(MARGIN + 4.0, title.to_string(), 5.0, Align::Left);
        self.y += 10.0;
    }
    /// `cols`: (x, hizalama).
    fn table(&mut self, header: &[&str], cols: &[(f64, Align)], rows: &[Vec<String>]) {
        let head = |r: &mut Report| {
            for (h, (x, a)) in header.iter().zip(cols) {
                r.put(*x, h.to_string(), 3.0, *a);
            }
            r.y += 3.0;
            let y = r.y;
            if let Some(p) = r.pages.last_mut() {
                p.prims.push(Prim::line(pt(MARGIN + 3.0, y), pt(RW - MARGIN - 3.0, y), INK, 0.3, Layer::Frame));
            }
            r.y += 4.0;
        };
        self.room(20.0);
        head(self);
        for row in rows {
            if self.room(6.0) {
                head(self);
            }
            for (v, (x, a)) in row.iter().zip(cols) {
                self.put(*x, v.clone(), 2.8, *a);
            }
            self.y += 5.4;
        }
        self.y += 3.0;
    }
    fn paragraph(&mut self, text: &str) {
        for line in wrap(text, 110) {
            self.room(5.0);
            self.put(MARGIN + 4.0, line, 2.6, Align::Left);
            self.y += 4.4;
        }
        self.y += 1.5;
    }
}

pub fn wrap(text: &str, n: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let line = lines.last_mut().expect("satır");
        if !line.is_empty() && line.chars().count() + word.chars().count() + 1 > n {
            lines.push(word.to_string());
        } else {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
    }
    lines
}

/// Kat planı raporu: oda alanları, kapı/pencere listesi, metraj, maliyet ve kontrol.
pub fn report_pages(project: &Project) -> Vec<Page> {
    let t = takeoff(project, &project.cost);
    let c = compute(&t, &project.cost);
    let mut r = Report::new(project);
    let l = MARGIN + 4.0;
    let right = RW - MARGIN - 4.0;

    r.section("Oda alanları tablosu");
    let mut rows = Vec::new();
    for (i, f) in project.floors.iter().enumerate() {
        for v in f.room_views() {
            let (material, finish) = v.room.map_or(("—", "—"), |x| (x.floor_material.label(), x.wall_finish.label()));
            rows.push(vec![floor_name(i), clip(v.name(), 30), format!("{:.2}", v.area() / 1e6), material.into(), finish.into()]);
        }
    }
    r.table(&["Kat", "Mekân", "Net m²", "Zemin", "Duvar"], &[(l, Align::Left), (l + 28.0, Align::Left), (l + 105.0, Align::Right), (l + 115.0, Align::Left), (l + 150.0, Align::Left)], &rows);
    r.paragraph(&format!("Toplam net alan (kapalı mekânlar): {:.2} m². Brüt kapalı alan: {:.2} m².", t.net_area, t.gross_area));

    r.section("Kapı ve pencere listesi");
    let rows: Vec<Vec<String>> = t
        .openings
        .iter()
        .map(|o| vec![o.code.clone(), o.floor.clone(), o.kind.label().into(), format!("{:.0} × {:.0}", o.width / 10.0, o.height / 10.0), format!("{:.0}", o.sill / 10.0)])
        .collect();
    r.table(&["Kod", "Kat", "Tür", "En × boy (cm)", "Denizlik (cm)"], &[(l, Align::Left), (l + 18.0, Align::Left), (l + 48.0, Align::Left), (l + 145.0, Align::Right), (right, Align::Right)], &rows);

    r.section("Malzeme ve yaklaşık maliyet raporu");
    let rows: Vec<Vec<String>> = c
        .lines
        .iter()
        .map(|x| vec![clip(&x.name, 48), format!("{:.1}", x.qty), x.unit.clone(), money(x.price), money(x.total)])
        .collect();
    r.table(&["Kalem", "Miktar", "Birim", "Birim fiyat (TL)", "Tutar (TL)"], &[(l, Align::Left), (l + 105.0, Align::Right), (l + 109.0, Align::Left), (l + 148.0, Align::Right), (right, Align::Right)], &rows);
    for (name, v) in [("Ara toplam", c.subtotal), ("Beklenmeyen giderler", c.contingency), ("KDV", c.vat), ("YAKLAŞIK TOPLAM", c.total)] {
        r.room(6.0);
        r.put(l + 105.0, name.into(), 3.2, Align::Left);
        r.put(right, format!("{} TL", money(v)), 3.2, Align::Right);
        r.y += 5.5;
    }
    r.y += 3.0;
    r.paragraph(PRICE_NOTE);
    for a in &t.assumptions {
        r.paragraph(&format!("• {a}"));
    }

    r.section("Proje kontrol ve uyarı raporu");
    let issues = analyze(project);
    if issues.is_empty() {
        r.paragraph("Geometrik ve işlevsel kontrollerde sorun bulunmadı.");
    }
    for i in &issues {
        r.paragraph(&format!("[{}] {} — {}", i.severity.label(), floor_name(i.floor), i.message));
    }
    r.paragraph(DISCLAIMER);
    r.pages
}

fn write(path: &Path, data: &[u8]) -> Result<(), String> {
    crate::platform::write(path, data).map_err(|e| format!("Dosya yazılamadı: {e}"))
}

/// Tüm katların ölçekli paftaları + raporlar.
pub fn export_pdf(project: &Project, opt: &SheetOptions, path: &Path) -> Result<(), String> {
    let mut pages: Vec<Page> = plan_sheets(project).into_iter().map(|(i, b)| sheet(project, i, b, opt).0).collect();
    pages.extend(report_pages(project));
    write(path, &pdf::render(&pages, &project.name, PUBLISHER))
}

pub fn export_svg(project: &Project, floor: usize, opt: &SheetOptions, path: &Path) -> Result<(), String> {
    let (page, _) = floor_sheet(project, floor, opt);
    write(path, svg::render(&page.prims, page.width, page.height, &format!("{} — {}", project.name, PUBLISHER)).as_bytes())
}

pub fn export_dxf(project: &Project, floor: usize, opt: &SheetOptions, path: &Path) -> Result<(), String> {
    let f = project.floors.get(floor).ok_or("Kat bulunamadı.")?;
    let mut world = drawing::plan(f, &project.textures, &DrawOptions { room_fill: false, ..opt.draw });
    let bb = drawing::bounds(&world);
    if bb.is_valid() {
        let at = Pt { x: bb.min.x, y: bb.max.y + 800.0 };
        world.push(Prim::text(at, format!("{} | {} | Yayıncı ve oluşturan: {PUBLISHER}", project.name, floor_name(floor)), 3.0, INK, Align::Left, Layer::Frame));
    }
    write(path, dxf::render(&world, opt.scale).as_bytes())
}

/// Pafta görüntüsü (150/300 dpi).
pub fn export_image(project: &Project, floor: usize, opt: &SheetOptions, dpi: f64, path: &Path) -> Result<(), String> {
    let (page, _) = floor_sheet(project, floor, opt);
    let pm = raster::render(&page.prims, page.width, page.height, dpi / 25.4)?;
    raster::save_rgba(path, pm.data(), pm.width(), pm.height())
}

fn csv_cell(s: &str) -> String {
    // Formül olarak yorumlanabilecek hücreleri etkisizleştir.
    let s = if s.starts_with(['=', '+', '-', '@']) { format!("'{s}") } else { s.to_string() };
    format!("\"{}\"", s.replace('"', "\"\""))
}

/// Excel'de açılan (UTF-8 BOM, `;` ayraçlı) metraj ve maliyet dosyası.
pub fn cost_csv(project: &Project) -> String {
    let t = takeoff(project, &project.cost);
    let c = compute(&t, &project.cost);
    let num = |v: f64| format!("{v:.2}").replace('.', ",");
    let mut s = String::from("\u{feff}");
    let mut row = |cells: &[String]| {
        s.push_str(&cells.iter().map(|c| csv_cell(c)).collect::<Vec<_>>().join(";"));
        s.push_str("\r\n");
    };
    row(&[format!("Proje: {}", project.name), format!("Yayıncı: {PUBLISHER}")]);
    row(&["Kategori", "Kalem", "Net miktar", "Fire dahil", "Birim", "Birim fiyat (TL)", "Tutar (TL)"].map(String::from));
    for l in &c.lines {
        row(&[l.category.into(), l.name.clone(), num(l.net_qty), num(l.qty), l.unit.clone(), num(l.price), num(l.total)]);
    }
    for (name, v) in [("Ara toplam", c.subtotal), ("Beklenmeyen giderler", c.contingency), ("KDV", c.vat), ("Yaklaşık toplam", c.total)] {
        row(&[String::new(), name.into(), String::new(), String::new(), String::new(), String::new(), num(v)]);
    }
    row(&[PRICE_NOTE.into()]);
    for a in &t.assumptions {
        row(std::slice::from_ref(a));
    }
    s
}

pub fn export_csv(project: &Project, path: &Path) -> Result<(), String> {
    write(path, cost_csv(project).as_bytes())
}

/// Derece metni: tam ise ondalıksız, değilse bir basamak.
pub(crate) fn fmt_deg(d: f64) -> String {
    if (d - d.round()).abs() < 0.05 {
        format!("{}", d.round() as i64)
    } else {
        format!("{:.1}", d).replace('.', ",")
    }
}
