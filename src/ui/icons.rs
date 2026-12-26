//! Şerit ve menü simgeleri. Yazı tipine bağlı olmadan 24×24 birimlik tuvalde vektör olarak çizilir.

use super::Tool;
use eframe::egui::{self, pos2, vec2, Align2, Atom, Color32, FontId, Id, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Widget, WidgetInfo, WidgetType};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    New,
    Open,
    Save,
    SaveAs,
    Info,
    Print,
    Export,
    Exit,
    Undo,
    Redo,
    SelectAll,
    Duplicate,
    Rotate,
    Delete,
    Mirror,
    Plan,
    Model,
    Fit,
    Help,
    Sun,
    Moon,
    Grid,
    GridSnap,
    ObjectSnap,
    Ruler,
    Step,
    Thickness,
    Select,
    Pan,
    Wall,
    ArcWall,
    CircleWall,
    Line,
    Rectangle,
    Square,
    Circle,
    Polygon,
    Dimension,
    Angle,
    Trim,
    Extend,
    Fillet,
    Chamfer,
    Corner,
    Explode,
    CloseShape,
    Ai,
    MMove,
    MScale,
    MEdit,
    MBox,
    MCylinder,
    MCone,
    MSphere,
    MRing,
    MRaise,
    MHouse,
    MFocus,
    MIsolate,
    MShowAll,
    MDrop,
    MCenter,
    MUnion,
    MSubtract,
    MIntersect,
    MSeparate,
    MSplit,
    MArray,
    MExtrude,
    MInset,
    MFlip,
    MSubdivide,
    MMerge,
    MChamfer,
    MVertex,
    MEdge,
    MFace,
    MStl,
    MClear,
    MWire,
    MShaded,
    MZoomIn,
    MZoomOut,
    MPersp,
    MFront,
    MBack,
    MLeft,
    MRight,
    MTop,
    MBottom,
    MEdges,
    MAxes,
    MOrtho,
    MCollapse,
    MMirror,
    Column,
    Beam,
}

impl Icon {
    pub fn of(tool: Tool) -> Self {
        match tool {
            Tool::Select => Icon::Select,
            Tool::Pan => Icon::Pan,
            Tool::Wall => Icon::Wall,
            Tool::ArcWall => Icon::ArcWall,
            Tool::CircleWall => Icon::CircleWall,
            Tool::Line => Icon::Line,
            Tool::Rectangle => Icon::Rectangle,
            Tool::Square => Icon::Square,
            Tool::Circle => Icon::Circle,
            Tool::Polygon => Icon::Polygon,
            Tool::Dimension => Icon::Dimension,
            Tool::Angle => Icon::Angle,
            Tool::Trim => Icon::Trim,
            Tool::Extend => Icon::Extend,
            // Kapı/pencere ve mobilya araçları kitaplık panelinden seçilir.
            Tool::Column => Icon::Column,
            Tool::Beam => Icon::Beam,
            Tool::Fillet => Icon::Fillet,
            Tool::Chamfer => Icon::Chamfer,
            Tool::Corner => Icon::Corner,
            Tool::Opening(_) | Tool::Furniture(_) => Icon::Select,
        }
    }
}

/// 24×24 tuvali hedef dikdörtgene eşleyen çizim yardımcısı.
struct Pen<'a> {
    painter: &'a egui::Painter,
    origin: Pos2,
    k: f32,
    ink: Stroke,
    accent: Color32,
}

impl Pen<'_> {
    fn p(&self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x, y) * self.k
    }
    fn pts(&self, v: &[(f32, f32)]) -> Vec<Pos2> {
        v.iter().map(|&(x, y)| self.p(x, y)).collect()
    }
    fn hi(&self, w: f32) -> Stroke {
        Stroke::new(w * self.k, self.accent)
    }
    fn line(&self, v: &[(f32, f32)], s: Stroke) {
        self.painter.add(Shape::line(self.pts(v), s));
    }
    fn closed(&self, v: &[(f32, f32)], s: Stroke) {
        self.painter.add(Shape::closed_line(self.pts(v), s));
    }
    fn fill(&self, v: &[(f32, f32)], c: Color32) {
        self.painter.add(Shape::convex_polygon(self.pts(v), c, Stroke::NONE));
    }
    fn rect(&self, x0: f32, y0: f32, x1: f32, y1: f32, s: Stroke) {
        self.painter.rect_stroke(Rect::from_min_max(self.p(x0, y0), self.p(x1, y1)), self.k, s, StrokeKind::Middle);
    }
    fn block(&self, x0: f32, y0: f32, x1: f32, y1: f32, c: Color32) {
        self.painter.rect_filled(Rect::from_min_max(self.p(x0, y0), self.p(x1, y1)), 0.0, c);
    }
    fn circle(&self, x: f32, y: f32, r: f32, s: Stroke) {
        self.painter.circle_stroke(self.p(x, y), r * self.k, s);
    }
    fn dot(&self, x: f32, y: f32, r: f32) {
        self.painter.circle_filled(self.p(x, y), r * self.k, self.accent);
    }
    /// Derece cinsinden yay (ekran koordinatı: 90° aşağı).
    fn arc(&self, c: (f32, f32), r: f32, from: f32, to: f32, s: Stroke) {
        let v: Vec<(f32, f32)> = (0..=24)
            .map(|i| {
                let a = (from + (to - from) * i as f32 / 24.0).to_radians();
                (c.0 + r * a.cos(), c.1 + r * a.sin())
            })
            .collect();
        self.line(&v, s);
    }
    /// Ucu `tip` noktasında, `dir` yönünü gösteren ok başı.
    fn head(&self, tip: (f32, f32), dir: (f32, f32), c: Color32) {
        let (x, y) = tip;
        let (dx, dy) = dir;
        let back = (x - dx * 4.5, y - dy * 4.5);
        self.fill(&[tip, (back.0 - dy * 3.2, back.1 + dx * 3.2), (back.0 + dy * 3.2, back.1 - dx * 3.2)], c);
    }
    fn page(&self) {
        self.closed(&[(5.0, 2.5), (14.0, 2.5), (19.0, 7.5), (19.0, 21.5), (5.0, 21.5)], self.ink);
        self.line(&[(14.0, 2.5), (14.0, 7.5), (19.0, 7.5)], self.ink);
    }
    fn floppy(&self) {
        self.closed(&[(3.0, 3.0), (17.0, 3.0), (21.0, 7.0), (21.0, 21.0), (3.0, 21.0)], self.ink);
        self.rect(7.0, 3.0, 15.0, 8.5, self.ink);
    }
}

/// Simgeyi `rect` içine çizer; `color` ana çizgi rengidir, vurgu rengi temaya göre seçilir.
pub fn paint(ui: &Ui, rect: Rect, icon: Icon, color: Color32) {
    let side = rect.width().min(rect.height());
    let k = side / 24.0;
    let accent = if ui.visuals().dark_mode { Color32::from_rgb(255, 176, 76) } else { Color32::from_rgb(214, 112, 16) };
    let d = Pen { painter: ui.painter(), origin: rect.center() - vec2(side, side) / 2.0, k, ink: Stroke::new(1.7 * k, color), accent };
    let ink = d.ink;
    match icon {
        Icon::New => {
            d.page();
            d.line(&[(12.0, 10.5), (12.0, 18.0)], d.hi(2.0));
            d.line(&[(8.2, 14.2), (15.8, 14.2)], d.hi(2.0));
        }
        Icon::Open => {
            d.line(&[(3.0, 19.0), (3.0, 4.5), (9.0, 4.5), (11.5, 7.5), (19.0, 7.5), (19.0, 10.5)], ink);
            d.closed(&[(3.0, 19.5), (6.5, 10.5), (22.0, 10.5), (18.5, 19.5)], d.hi(1.7));
        }
        Icon::Save => {
            d.floppy();
            d.rect(7.0, 13.0, 17.0, 21.0, d.hi(1.7));
        }
        Icon::SaveAs => {
            d.floppy();
            d.line(&[(10.0, 18.5), (19.0, 9.5)], d.hi(3.0));
            d.fill(&[(7.5, 21.0), (9.0, 17.3), (11.2, 19.5)], d.accent);
        }
        Icon::Info => {
            d.circle(12.0, 12.0, 9.5, ink);
            d.dot(12.0, 7.5, 1.6);
            d.line(&[(12.0, 11.0), (12.0, 17.5)], d.hi(2.4));
        }
        Icon::Print => {
            d.rect(3.0, 9.0, 21.0, 17.0, ink);
            d.rect(7.0, 3.0, 17.0, 9.0, ink);
            d.rect(7.0, 14.0, 17.0, 21.0, d.hi(1.7));
        }
        Icon::Export => {
            d.line(&[(5.0, 10.0), (4.0, 10.0), (4.0, 21.0), (20.0, 21.0), (20.0, 10.0), (19.0, 10.0)], ink);
            d.line(&[(12.0, 16.0), (12.0, 5.0)], d.hi(2.0));
            d.head((12.0, 2.0), (0.0, -1.0), d.accent);
        }
        Icon::Exit => {
            d.line(&[(13.0, 4.0), (4.0, 4.0), (4.0, 20.0), (13.0, 20.0)], ink);
            d.line(&[(9.0, 12.0), (18.0, 12.0)], d.hi(2.0));
            d.head((22.0, 12.0), (1.0, 0.0), d.accent);
        }
        Icon::Undo => {
            d.arc((13.0, 14.0), 7.0, 180.0, 400.0, ink);
            d.head((6.0, 18.0), (0.0, 1.0), color);
        }
        Icon::Redo => {
            d.arc((11.0, 14.0), 7.0, 140.0, 360.0, ink);
            d.head((18.0, 18.0), (0.0, 1.0), color);
        }
        Icon::SelectAll => {
            for (a, b, c) in [((3.0, 8.0), (3.0, 3.0), (8.0, 3.0)), ((16.0, 3.0), (21.0, 3.0), (21.0, 8.0)), ((21.0, 16.0), (21.0, 21.0), (16.0, 21.0)), ((8.0, 21.0), (3.0, 21.0), (3.0, 16.0))] {
                d.line(&[a, b, c], ink);
            }
            d.block(8.0, 8.0, 16.0, 16.0, d.accent);
        }
        Icon::Duplicate => {
            d.line(&[(6.0, 15.0), (3.0, 15.0), (3.0, 3.0), (15.0, 3.0), (15.0, 6.0)], ink);
            d.rect(8.0, 8.0, 21.0, 21.0, d.hi(1.7));
        }
        Icon::Rotate => {
            d.arc((12.0, 12.0), 8.5, -60.0, 220.0, ink);
            d.head((17.6, 5.4), (-0.8, -0.6), color);
            d.dot(12.0, 12.0, 2.2);
        }
        Icon::Delete => {
            d.line(&[(4.0, 6.0), (20.0, 6.0)], ink);
            d.line(&[(9.0, 6.0), (9.0, 3.0), (15.0, 3.0), (15.0, 6.0)], ink);
            d.line(&[(6.0, 6.0), (7.0, 21.0), (17.0, 21.0), (18.0, 6.0)], ink);
            d.line(&[(10.0, 10.0), (10.2, 17.0)], d.hi(1.7));
            d.line(&[(14.0, 10.0), (13.8, 17.0)], d.hi(1.7));
        }
        Icon::Mirror => {
            for y in [3.0, 8.5, 14.0, 19.0] {
                d.line(&[(12.0, y), (12.0, y + 2.5)], d.hi(1.5));
            }
            d.closed(&[(9.0, 6.0), (9.0, 19.0), (2.5, 19.0)], ink);
            d.fill(&[(15.0, 6.0), (21.5, 19.0), (15.0, 19.0)], color);
        }
        Icon::Plan => {
            d.rect(3.0, 4.0, 21.0, 20.0, ink);
            d.line(&[(12.0, 4.0), (12.0, 13.0)], d.hi(1.7));
            d.line(&[(3.0, 13.0), (8.0, 13.0)], d.hi(1.7));
            d.line(&[(12.0, 13.0), (21.0, 13.0)], d.hi(1.7));
        }
        Icon::Model => {
            d.fill(&[(12.0, 2.5), (20.5, 7.0), (12.0, 11.5), (3.5, 7.0)], d.accent);
            d.closed(&[(12.0, 2.5), (20.5, 7.0), (20.5, 17.0), (12.0, 21.5), (3.5, 17.0), (3.5, 7.0)], ink);
            d.line(&[(3.5, 7.0), (12.0, 11.5), (20.5, 7.0)], ink);
            d.line(&[(12.0, 11.5), (12.0, 21.5)], ink);
        }
        Icon::Fit => {
            for (a, b, c) in [((3.0, 8.0), (3.0, 3.0), (8.0, 3.0)), ((16.0, 3.0), (21.0, 3.0), (21.0, 8.0)), ((21.0, 16.0), (21.0, 21.0), (16.0, 21.0)), ((8.0, 21.0), (3.0, 21.0), (3.0, 16.0))] {
                d.line(&[a, b, c], ink);
            }
            d.rect(7.5, 8.5, 16.5, 15.5, d.hi(1.7));
        }
        Icon::Help => {
            d.circle(12.0, 12.0, 9.5, ink);
            d.arc((12.0, 9.5), 3.0, 180.0, 405.0, d.hi(2.0));
            d.line(&[(14.1, 11.6), (12.0, 13.5), (12.0, 15.0)], d.hi(2.0));
            d.dot(12.0, 18.0, 1.4);
        }
        Icon::Sun => {
            d.circle(12.0, 12.0, 4.5, d.hi(2.0));
            for i in 0..8 {
                let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                d.line(&[(12.0 + 7.0 * c, 12.0 + 7.0 * s), (12.0 + 10.0 * c, 12.0 + 10.0 * s)], ink);
            }
        }
        Icon::Moon => {
            d.arc((12.0, 12.0), 9.0, 30.0, 300.0, ink);
            d.arc((17.0, 9.0), 7.0, 72.0, 222.0, ink);
        }
        Icon::Grid => {
            for v in [3.0, 9.0, 15.0, 21.0] {
                d.line(&[(v, 3.0), (v, 21.0)], ink);
                d.line(&[(3.0, v), (21.0, v)], ink);
            }
        }
        Icon::GridSnap => {
            for x in [4.0, 12.0, 20.0] {
                for y in [4.0, 12.0, 20.0] {
                    d.painter.circle_filled(d.p(x, y), 1.4 * d.k, color);
                }
            }
            d.circle(12.0, 12.0, 4.5, d.hi(2.0));
        }
        Icon::ObjectSnap => {
            // Mıknatıs.
            d.arc((12.0, 12.0), 7.0, 0.0, 180.0, Stroke::new(4.0 * d.k, color));
            for x in [5.0, 19.0] {
                d.line(&[(x, 12.0), (x, 7.0)], Stroke::new(4.0 * d.k, color));
                d.line(&[(x, 7.0), (x, 3.0)], d.hi(4.0));
            }
        }
        Icon::Ruler => {
            d.rect(2.0, 8.0, 22.0, 16.0, ink);
            for (x, l) in [(6.0, 3.0), (10.0, 4.5), (14.0, 3.0), (18.0, 4.5)] {
                d.line(&[(x, 8.0), (x, 8.0 + l)], d.hi(1.5));
            }
        }
        Icon::Step => {
            d.line(&[(3.0, 6.0), (3.0, 18.0)], ink);
            d.line(&[(21.0, 6.0), (21.0, 18.0)], ink);
            d.line(&[(7.0, 12.0), (17.0, 12.0)], d.hi(1.7));
            d.head((4.0, 12.0), (-1.0, 0.0), d.accent);
            d.head((20.0, 12.0), (1.0, 0.0), d.accent);
        }
        Icon::Thickness => {
            d.line(&[(3.0, 7.0), (21.0, 7.0)], ink);
            d.line(&[(3.0, 17.0), (21.0, 17.0)], ink);
            d.line(&[(12.0, 9.0), (12.0, 15.0)], d.hi(1.7));
            d.head((12.0, 7.5), (0.0, -1.0), d.accent);
            d.head((12.0, 16.5), (0.0, 1.0), d.accent);
        }
        Icon::Select => {
            let v = [(6.0, 3.0), (6.0, 19.0), (10.0, 15.5), (13.0, 21.5), (16.0, 20.0), (13.0, 14.5), (18.0, 14.0)];
            d.closed(&v, ink);
        }
        Icon::Pan => {
            d.line(&[(12.0, 5.0), (12.0, 19.0)], ink);
            d.line(&[(5.0, 12.0), (19.0, 12.0)], ink);
            for (tip, dir) in [((12.0, 2.0), (0.0, -1.0)), ((12.0, 22.0), (0.0, 1.0)), ((2.0, 12.0), (-1.0, 0.0)), ((22.0, 12.0), (1.0, 0.0))] {
                d.head(tip, dir, color);
            }
        }
        Icon::Wall => {
            // Tuğla duvar.
            d.rect(2.5, 5.0, 21.5, 19.0, ink);
            for y in [9.7, 14.3] {
                d.line(&[(2.5, y), (21.5, y)], ink);
            }
            for (x, y) in [(9.0, 5.0), (16.0, 5.0), (6.0, 9.7), (13.0, 9.7), (9.0, 14.3), (16.0, 14.3)] {
                d.line(&[(x, y), (x, y + 4.6)], d.hi(1.5));
            }
        }
        Icon::ArcWall => {
            d.arc((12.0, 20.0), 10.0, 180.0, 360.0, ink);
            d.arc((12.0, 20.0), 5.5, 180.0, 360.0, ink);
            for x in [2.0, 17.5] {
                d.line(&[(x, 20.0), (x + 4.5, 20.0)], ink);
            }
            d.dot(12.0, 10.0, 2.6);
        }
        Icon::CircleWall => {
            d.circle(12.0, 12.0, 10.0, ink);
            d.circle(12.0, 12.0, 6.0, ink);
            d.dot(12.0, 12.0, 2.0);
        }
        Icon::Line => {
            d.line(&[(5.0, 19.0), (19.0, 5.0)], ink);
            d.dot(5.0, 19.0, 2.6);
            d.dot(19.0, 5.0, 2.6);
        }
        Icon::Rectangle => {
            d.rect(3.0, 6.0, 21.0, 18.0, ink);
            d.dot(3.0, 6.0, 2.4);
            d.dot(21.0, 18.0, 2.4);
        }
        Icon::Square => {
            d.rect(4.5, 4.5, 19.5, 19.5, ink);
            d.dot(4.5, 4.5, 2.4);
            d.dot(19.5, 19.5, 2.4);
        }
        Icon::Circle => {
            d.circle(12.0, 12.0, 9.0, ink);
            d.line(&[(12.0, 12.0), (18.4, 5.6)], d.hi(1.5));
            d.dot(12.0, 12.0, 2.2);
        }
        Icon::Polygon => {
            let v = [(12.0, 3.0), (21.0, 9.7), (17.5, 20.0), (6.5, 20.0), (3.0, 9.7)];
            d.closed(&v, ink);
            for (x, y) in v {
                d.dot(x, y, 2.0);
            }
        }
        Icon::Angle => {
            d.line(&[(4.0, 19.0), (20.0, 19.0)], ink);
            d.line(&[(4.0, 19.0), (17.0, 5.0)], ink);
            d.line(&[(11.0, 19.0), (10.2, 16.0), (8.6, 13.6)], d.hi(1.6));
            d.dot(4.0, 19.0, 2.0);
        }
        Icon::Dimension => {
            d.line(&[(3.0, 5.0), (3.0, 19.0)], ink);
            d.line(&[(21.0, 5.0), (21.0, 19.0)], ink);
            d.line(&[(3.0, 14.0), (21.0, 14.0)], d.hi(1.6));
            d.head((3.5, 14.0), (-1.0, 0.0), d.accent);
            d.head((20.5, 14.0), (1.0, 0.0), d.accent);
            d.line(&[(8.0, 8.0), (16.0, 8.0)], Stroke::new(2.4 * d.k, color));
        }
        Icon::Trim => {
            // Makas.
            d.circle(6.0, 6.5, 3.0, ink);
            d.circle(6.0, 17.5, 3.0, ink);
            d.line(&[(8.5, 8.5), (21.0, 18.0)], d.hi(1.8));
            d.line(&[(8.5, 15.5), (21.0, 6.0)], d.hi(1.8));
        }
        // ---- 3B modelleme simgeleri ----
        Icon::MMove => {
            d.line(&[(12.0, 4.0), (12.0, 20.0)], ink);
            d.line(&[(4.0, 12.0), (20.0, 12.0)], ink);
            for (tip, dir) in [((12.0, 1.5), (0.0, -1.0)), ((12.0, 22.5), (0.0, 1.0)), ((1.5, 12.0), (-1.0, 0.0)), ((22.5, 12.0), (1.0, 0.0))] {
                d.head(tip, dir, d.accent);
            }
        }
        Icon::MScale => {
            d.rect(3.5, 11.0, 13.0, 20.5, ink);
            d.line(&[(10.0, 14.0), (19.5, 4.5)], d.hi(2.0));
            d.head((21.5, 2.5), (0.7, -0.7), d.accent);
            d.line(&[(15.0, 3.0), (21.0, 3.0), (21.0, 9.0)], ink);
        }
        Icon::MEdit => {
            d.closed(&[(5.0, 7.0), (15.0, 4.0), (20.0, 12.0), (9.0, 19.0)], ink);
            for (x, y) in [(5.0, 7.0), (15.0, 4.0), (20.0, 12.0), (9.0, 19.0)] {
                d.dot(x, y, 2.0);
            }
        }
        Icon::MBox => {
            d.closed(&[(12.0, 3.0), (20.0, 7.5), (20.0, 16.5), (12.0, 21.0), (4.0, 16.5), (4.0, 7.5)], ink);
            d.line(&[(4.0, 7.5), (12.0, 12.0), (20.0, 7.5)], ink);
            d.line(&[(12.0, 12.0), (12.0, 21.0)], d.hi(1.7));
        }
        Icon::MCylinder => {
            d.arc((12.0, 6.5), 7.0, 0.0, 360.0, ink);
            d.line(&[(5.0, 6.5), (5.0, 17.5)], ink);
            d.line(&[(19.0, 6.5), (19.0, 17.5)], ink);
            d.arc((12.0, 17.5), 7.0, 0.0, 180.0, d.hi(1.7));
        }
        Icon::MCone => {
            d.line(&[(12.0, 3.0), (4.5, 18.0)], ink);
            d.line(&[(12.0, 3.0), (19.5, 18.0)], ink);
            d.arc((12.0, 18.0), 7.5, 0.0, 360.0, d.hi(1.7));
        }
        Icon::MSphere => {
            d.circle(12.0, 12.0, 9.0, ink);
            d.arc((12.0, 12.0), 9.0, 20.0, 160.0, d.hi(1.5));
            d.line(&[(3.0, 12.0), (5.0, 15.0), (9.0, 17.0), (15.0, 17.0), (19.0, 15.0), (21.0, 12.0)], d.hi(1.5));
        }
        Icon::MRing => {
            d.circle(12.0, 12.0, 9.0, ink);
            d.circle(12.0, 12.0, 3.6, d.hi(1.7));
        }
        Icon::MRaise => {
            d.closed(&[(3.0, 21.0), (13.0, 21.0), (13.0, 14.0), (3.0, 14.0)], ink);
            d.line(&[(3.0, 14.0), (8.0, 9.0), (18.0, 9.0), (13.0, 14.0)], ink);
            d.line(&[(18.0, 9.0), (18.0, 16.0), (13.0, 21.0)], ink);
            d.line(&[(18.0, 7.0), (18.0, 2.5)], d.hi(2.0));
            d.head((18.0, 1.0), (0.0, -1.0), d.accent);
        }
        Icon::MHouse => {
            d.closed(&[(3.0, 12.0), (12.0, 3.5), (21.0, 12.0), (18.5, 12.0), (18.5, 20.5), (5.5, 20.5), (5.5, 12.0)], ink);
            d.rect(10.0, 14.0, 14.0, 20.5, d.hi(1.7));
        }
        Icon::MFocus => {
            d.circle(12.0, 12.0, 6.0, ink);
            d.dot(12.0, 12.0, 2.2);
            for (a, b) in [((12.0, 1.5), (12.0, 4.5)), ((12.0, 19.5), (12.0, 22.5)), ((1.5, 12.0), (4.5, 12.0)), ((19.5, 12.0), (22.5, 12.0))] {
                d.line(&[a, b], d.hi(1.8));
            }
        }
        Icon::MIsolate => {
            d.arc((12.0, 17.0), 11.0, 220.0, 320.0, ink);
            d.arc((12.0, 7.0), 11.0, 40.0, 140.0, ink);
            d.circle(12.0, 12.0, 3.0, d.hi(1.8));
        }
        Icon::MShowAll => {
            d.arc((12.0, 17.0), 11.0, 220.0, 320.0, ink);
            d.arc((12.0, 7.0), 11.0, 40.0, 140.0, ink);
            d.dot(12.0, 12.0, 3.0);
        }
        Icon::MDrop => {
            d.line(&[(3.0, 21.0), (21.0, 21.0)], ink);
            d.rect(7.0, 8.0, 17.0, 16.0, ink);
            d.line(&[(12.0, 2.0), (12.0, 6.0)], d.hi(2.0));
            d.head((12.0, 19.5), (0.0, 1.0), d.accent);
        }
        Icon::MCenter => {
            d.circle(12.0, 12.0, 8.0, ink);
            d.line(&[(12.0, 6.0), (12.0, 18.0)], d.hi(1.7));
            d.line(&[(6.0, 12.0), (18.0, 12.0)], d.hi(1.7));
        }
        Icon::MUnion => {
            d.arc((9.0, 12.0), 6.5, 90.0, 270.0, ink);
            d.arc((15.0, 12.0), 6.5, -90.0, 90.0, ink);
            d.line(&[(9.0, 5.5), (15.0, 5.5)], ink);
            d.line(&[(9.0, 18.5), (15.0, 18.5)], ink);
        }
        Icon::MSubtract => {
            d.circle(9.0, 12.0, 6.5, ink);
            d.circle(15.0, 12.0, 6.5, d.hi(1.7));
        }
        Icon::MIntersect => {
            d.circle(9.0, 12.0, 6.5, ink);
            d.circle(15.0, 12.0, 6.5, ink);
            d.arc((9.0, 12.0), 6.5, -55.0, 55.0, d.hi(2.4));
            d.arc((15.0, 12.0), 6.5, 125.0, 235.0, d.hi(2.4));
        }
        Icon::MSeparate => {
            d.rect(3.0, 7.0, 10.0, 17.0, ink);
            d.rect(14.0, 7.0, 21.0, 17.0, d.hi(1.7));
            d.line(&[(11.0, 12.0), (13.0, 12.0)], ink);
        }
        Icon::MSplit => {
            d.rect(3.0, 6.0, 21.0, 18.0, ink);
            d.line(&[(9.0, 6.0), (9.0, 18.0)], d.hi(1.7));
            d.line(&[(15.0, 6.0), (15.0, 18.0)], d.hi(1.7));
        }
        Icon::MArray => {
            for x in [2.5, 9.0, 15.5] {
                d.rect(x, 8.0, x + 6.0, 16.0, if x > 3.0 { d.hi(1.6) } else { ink });
            }
        }
        Icon::MExtrude => {
            d.closed(&[(4.0, 20.0), (14.0, 20.0), (14.0, 12.0), (4.0, 12.0)], ink);
            d.line(&[(9.0, 12.0), (9.0, 3.5)], d.hi(2.0));
            d.head((9.0, 1.5), (0.0, -1.0), d.accent);
            d.line(&[(14.0, 20.0), (20.0, 15.0), (20.0, 8.0), (14.0, 12.0)], ink);
        }
        Icon::MInset => {
            d.rect(3.0, 3.0, 21.0, 21.0, ink);
            d.rect(8.0, 8.0, 16.0, 16.0, d.hi(1.8));
        }
        Icon::MFlip => {
            d.arc((12.0, 12.0), 8.0, 200.0, 340.0, ink);
            d.head((20.0, 12.0), (0.0, 1.0), color);
            d.arc((12.0, 12.0), 8.0, 20.0, 160.0, d.hi(1.8));
            d.head((4.0, 12.0), (0.0, -1.0), d.accent);
        }
        Icon::MSubdivide => {
            d.rect(3.0, 3.0, 21.0, 21.0, ink);
            d.line(&[(12.0, 3.0), (12.0, 21.0)], d.hi(1.6));
            d.line(&[(3.0, 12.0), (21.0, 12.0)], d.hi(1.6));
        }
        Icon::MMerge => {
            d.dot(5.0, 12.0, 2.2);
            d.dot(19.0, 12.0, 2.2);
            d.line(&[(7.5, 12.0), (10.0, 12.0)], ink);
            d.line(&[(16.5, 12.0), (14.0, 12.0)], ink);
            d.head((11.0, 12.0), (1.0, 0.0), color);
            d.head((13.0, 12.0), (-1.0, 0.0), color);
        }
        Icon::MChamfer => {
            d.line(&[(4.0, 21.0), (4.0, 4.0), (21.0, 4.0)], ink);
            d.line(&[(4.0, 12.0), (12.0, 4.0)], d.hi(2.2));
            d.dot(4.0, 4.0, 1.4);
        }
        Icon::MVertex => {
            d.line(&[(4.0, 18.0), (12.0, 6.0), (20.0, 18.0)], Stroke::new(1.0 * k, color.gamma_multiply(0.5)));
            d.dot(12.0, 6.0, 3.4);
            d.circle(4.0, 18.0, 2.2, ink);
            d.circle(20.0, 18.0, 2.2, ink);
        }
        Icon::MEdge => {
            d.circle(4.5, 18.0, 2.2, ink);
            d.circle(19.5, 6.0, 2.2, ink);
            d.line(&[(6.0, 16.5), (18.0, 7.5)], d.hi(3.0));
        }
        Icon::MFace => {
            d.fill(&[(5.0, 17.0), (9.0, 5.0), (20.0, 8.0), (17.0, 19.0)], Color32::from_rgba_unmultiplied(d.accent.r(), d.accent.g(), d.accent.b(), 110));
            d.closed(&[(5.0, 17.0), (9.0, 5.0), (20.0, 8.0), (17.0, 19.0)], ink);
        }
        Icon::MStl => {
            d.page();
            d.line(&[(9.0, 14.0), (15.0, 14.0)], d.hi(2.0));
            d.line(&[(9.0, 18.0), (15.0, 18.0)], d.hi(2.0));
        }
        Icon::MClear => {
            d.rect(3.5, 3.5, 20.5, 20.5, Stroke::new(1.3 * k, color.gamma_multiply(0.6)));
            d.line(&[(8.0, 8.0), (16.0, 16.0)], d.hi(2.0));
            d.line(&[(16.0, 8.0), (8.0, 16.0)], d.hi(2.0));
        }
        Icon::MWire => {
            d.closed(&[(12.0, 3.0), (20.0, 7.5), (20.0, 16.5), (12.0, 21.0), (4.0, 16.5), (4.0, 7.5)], ink);
            d.line(&[(4.0, 7.5), (12.0, 12.0), (20.0, 7.5)], ink);
            d.line(&[(12.0, 12.0), (12.0, 21.0)], ink);
        }
        Icon::MShaded => {
            d.fill(&[(12.0, 12.0), (20.0, 7.5), (20.0, 16.5), (12.0, 21.0)], color.gamma_multiply(0.55));
            d.fill(&[(12.0, 12.0), (12.0, 21.0), (4.0, 16.5), (4.0, 7.5)], color.gamma_multiply(0.3));
            d.closed(&[(12.0, 3.0), (20.0, 7.5), (20.0, 16.5), (12.0, 21.0), (4.0, 16.5), (4.0, 7.5)], ink);
            d.line(&[(4.0, 7.5), (12.0, 12.0), (20.0, 7.5)], ink);
        }
        Icon::MZoomIn | Icon::MZoomOut => {
            d.circle(10.0, 10.0, 6.5, ink);
            d.line(&[(15.0, 15.0), (21.0, 21.0)], d.hi(2.4));
            d.line(&[(7.0, 10.0), (13.0, 10.0)], d.hi(1.8));
            if icon == Icon::MZoomIn {
                d.line(&[(10.0, 7.0), (10.0, 13.0)], d.hi(1.8));
            }
        }
        Icon::MPersp | Icon::MOrtho => {
            if icon == Icon::MPersp {
                d.closed(&[(3.0, 8.0), (14.0, 8.0), (14.0, 19.0), (3.0, 19.0)], ink);
                d.line(&[(3.0, 8.0), (8.0, 3.5), (19.0, 3.5), (14.0, 8.0)], d.hi(1.7));
                d.line(&[(19.0, 3.5), (19.0, 14.5), (14.0, 19.0)], ink);
            } else {
                d.rect(3.0, 6.0, 15.0, 20.0, ink);
                d.line(&[(15.0, 6.0), (21.0, 3.0)], d.hi(1.7));
                d.line(&[(3.0, 6.0), (9.0, 3.0), (21.0, 3.0), (21.0, 17.0), (15.0, 20.0)], ink);
            }
        }
        Icon::MFront | Icon::MBack | Icon::MLeft | Icon::MRight | Icon::MTop | Icon::MBottom => {
            d.rect(4.0, 4.0, 20.0, 20.0, ink);
            match icon {
                Icon::MFront => d.block(8.0, 8.0, 16.0, 16.0, d.accent),
                Icon::MBack => d.rect(8.0, 8.0, 16.0, 16.0, d.hi(1.6)),
                Icon::MLeft => d.block(4.0, 4.0, 8.0, 20.0, d.accent),
                Icon::MRight => d.block(16.0, 4.0, 20.0, 20.0, d.accent),
                Icon::MTop => d.block(4.0, 4.0, 20.0, 8.0, d.accent),
                _ => d.block(4.0, 16.0, 20.0, 20.0, d.accent),
            }
        }
        Icon::MEdges => {
            d.rect(5.0, 5.0, 19.0, 19.0, Stroke::new(1.0 * k, color.gamma_multiply(0.4)));
            d.line(&[(5.0, 5.0), (19.0, 5.0), (19.0, 19.0)], d.hi(2.2));
        }
        Icon::MAxes => {
            d.line(&[(5.0, 19.0), (5.0, 4.0)], Stroke::new(1.7 * k, Color32::from_rgb(70, 130, 230)));
            d.line(&[(5.0, 19.0), (20.0, 19.0)], Stroke::new(1.7 * k, Color32::from_rgb(220, 70, 70)));
            d.line(&[(5.0, 19.0), (14.0, 11.0)], Stroke::new(1.7 * k, Color32::from_rgb(80, 180, 90)));
        }
        Icon::MCollapse => {
            d.line(&[(3.0, 12.0), (9.0, 12.0)], ink);
            d.line(&[(21.0, 12.0), (15.0, 12.0)], ink);
            d.dot(12.0, 12.0, 3.2);
        }
        Icon::MMirror => {
            d.line(&[(12.0, 3.0), (12.0, 21.0)], d.hi(1.7));
            d.closed(&[(3.0, 18.0), (10.0, 6.0), (10.0, 18.0)], ink);
            d.closed(&[(21.0, 18.0), (14.0, 6.0), (14.0, 18.0)], Stroke::new(1.2 * k, color.gamma_multiply(0.6)));
        }
        Icon::Ai => {
            // Dört köşeli yıldızlar.
            let star = |x: f32, y: f32, r: f32, c: Color32, filled: bool| {
                let t = r * 0.28;
                let v = [(x, y - r), (x + t, y - t), (x + r, y), (x + t, y + t), (x, y + r), (x - t, y + t), (x - r, y), (x - t, y - t)];
                if filled {
                    for i in [0, 2, 4, 6] {
                        d.fill(&[v[(i + 7) % 8], v[i], v[i + 1]], c);
                    }
                    d.block(x - t, y - t, x + t, y + t, c);
                } else {
                    d.closed(&v, ink);
                }
            };
            star(10.0, 13.0, 9.0, color, false);
            star(18.5, 5.5, 4.5, d.accent, true);
        }
        Icon::Column => {
            // Üstten görünüş: dolgulu kolon kesiti ve aks çizgileri.
            d.line(&[(12.0, 1.5), (12.0, 22.5)], d.hi(1.2));
            d.line(&[(1.5, 12.0), (22.5, 12.0)], d.hi(1.2));
            d.block(7.0, 7.0, 17.0, 17.0, d.accent);
            d.rect(7.0, 7.0, 17.0, 17.0, ink);
            d.line(&[(7.0, 7.0), (17.0, 17.0)], ink);
            d.line(&[(17.0, 7.0), (7.0, 17.0)], ink);
        }
        Icon::Beam => {
            // Kiriş: iki kolon arasında uzanan şerit.
            d.block(2.0, 8.0, 6.5, 16.0, d.accent);
            d.block(17.5, 8.0, 22.0, 16.0, d.accent);
            d.rect(2.0, 8.0, 6.5, 16.0, ink);
            d.rect(17.5, 8.0, 22.0, 16.0, ink);
            d.rect(6.5, 10.0, 17.5, 14.0, ink);
            d.line(&[(6.5, 12.0), (17.5, 12.0)], d.hi(1.2));
        }
        Icon::Fillet => {
            // Yuvarlak köşe: iki çizgi ve aralarında yay.
            d.line(&[(3.0, 21.0), (3.0, 12.0)], ink);
            d.line(&[(12.0, 3.0), (21.0, 3.0)], ink);
            d.arc((12.0, 12.0), 9.0, 180.0, 270.0, d.hi(2.0));
            d.dot(3.0, 3.0, 1.2);
        }
        Icon::Chamfer => {
            d.line(&[(3.0, 21.0), (3.0, 10.0)], ink);
            d.line(&[(14.0, 3.0), (21.0, 3.0)], ink);
            d.line(&[(3.0, 10.0), (14.0, 3.0)], d.hi(2.0));
        }
        Icon::Corner => {
            d.line(&[(3.0, 21.0), (3.0, 3.0)], d.hi(2.0));
            d.line(&[(3.0, 3.0), (21.0, 3.0)], d.hi(2.0));
            d.line(&[(6.0, 12.0), (3.0, 12.0)], ink);
            d.line(&[(12.0, 6.0), (12.0, 3.0)], ink);
        }
        Icon::Explode => {
            d.line(&[(4.0, 4.0), (10.0, 4.0)], d.hi(2.0));
            d.line(&[(14.0, 4.0), (20.0, 4.0)], d.hi(2.0));
            d.line(&[(4.0, 20.0), (10.0, 20.0)], d.hi(2.0));
            d.line(&[(14.0, 20.0), (20.0, 20.0)], d.hi(2.0));
            d.line(&[(3.0, 8.0), (3.0, 16.0)], d.hi(2.0));
            d.line(&[(21.0, 8.0), (21.0, 16.0)], d.hi(2.0));
        }
        Icon::CloseShape => {
            d.line(&[(4.0, 20.0), (4.0, 4.0), (20.0, 4.0), (20.0, 14.0)], d.hi(2.0));
            d.line(&[(20.0, 14.0), (20.0, 20.0), (4.0, 20.0)], ink);
        }
        Icon::Extend => {
            d.line(&[(20.5, 3.0), (20.5, 21.0)], Stroke::new(2.4 * d.k, color));
            d.line(&[(2.0, 12.0), (7.0, 12.0)], ink);
            d.line(&[(9.0, 12.0), (15.0, 12.0)], d.hi(2.0));
            d.head((18.5, 12.0), (1.0, 0.0), d.accent);
        }
    }
}

/// Şeritteki büyük düğme: üstte simge, altında ad.
pub struct Ribbon<'a> {
    pub icon: Icon,
    pub label: &'a str,
    pub selected: bool,
}

impl<'a> Ribbon<'a> {
    pub fn new(icon: Icon, label: &'a str) -> Self {
        Self { icon, label, selected: false }
    }
    pub fn selected(mut self, on: bool) -> Self {
        self.selected = on;
        self
    }
}

impl Widget for Ribbon<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let font = FontId::proportional(11.5);
        let text_width = ui.painter().layout_no_wrap(self.label.to_owned(), font.clone(), Color32::WHITE).size().x;
        let (rect, response) = ui.allocate_exact_size(vec2((text_width + 8.0).max(42.0), 44.0), Sense::click());
        let enabled = ui.is_enabled();
        response.widget_info(|| WidgetInfo::selected(WidgetType::Button, enabled, self.selected, self.label));
        if ui.is_rect_visible(rect) {
            let v = ui.style().interact_selectable(&response, self.selected);
            if self.selected || response.hovered() || response.has_focus() {
                ui.painter().rect(rect, v.corner_radius, v.weak_bg_fill, v.bg_stroke, StrokeKind::Inside);
            }
            let color = v.text_color();
            let icon_rect = Rect::from_center_size(pos2(rect.center().x, rect.top() + 15.0), vec2(22.0, 22.0));
            paint(ui, icon_rect, self.icon, color);
            ui.painter().text(pos2(rect.center().x, rect.bottom() - 3.0), Align2::CENTER_BOTTOM, self.label, font, color);
        }
        response
    }
}

const SMALL: f32 = 16.0;

/// Solunda simge olan küçük düğme (menü satırları ve ikinci şerit sırası).
pub fn button(ui: &mut Ui, icon: Icon, text: &str, shortcut: &str, selected: bool) -> Response {
    // Sıkı (yalnız simge) kipte yazı gösterilmez; açıklama araç ipucundadır.
    let full = text;
    let (text, shortcut) = if compact(ui) { ("", "") } else { (text, shortcut) };
    let id = Id::new(("ikonlu", text));
    let mut b = egui::Button::new((Atom::custom(id, vec2(SMALL, SMALL)), text.to_owned())).selected(selected);
    if !shortcut.is_empty() {
        b = b.shortcut_text(shortcut.to_owned());
    }
    let out = b.atom_ui(ui);
    if let Some(rect) = out.rect(id) {
        let color = ui.style().interact_selectable(&out.response, selected).text_color();
        paint(ui, rect, icon, color);
    }
    if text.is_empty() && !full.is_empty() {
        // Erişilebilirlik adı (ekran okuyucu/test): yazı görünmese de düğmenin adı vardır.
        let enabled = out.response.enabled();
        out.response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, full));
    }
    out.response
}

/// Sağ panel gibi yalnız simgeli alanlarda `true`.
pub fn compact(ui: &Ui) -> bool {
    ui.ctx().data(|d| d.get_temp::<bool>(Id::new("compact_icons"))).unwrap_or(false)
}

pub fn set_compact(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(Id::new("compact_icons"), on));
}

/// Simgeli alt menü.
pub fn submenu(ui: &mut Ui, icon: Icon, text: &str, add: impl FnOnce(&mut Ui)) {
    let response = ui.menu_button((Atom::custom(Id::new(("ikonlu", text)), vec2(SMALL, SMALL)), text.to_owned()), add).response;
    let x = response.rect.left() + ui.spacing().button_padding.x + SMALL / 2.0;
    let color = ui.style().interact(&response).text_color();
    paint(ui, Rect::from_center_size(pos2(x, response.rect.center().y), vec2(SMALL, SMALL)), icon, color);
}

/// Düğme olmayan alanlar için küçük simge.
pub fn mark(ui: &mut Ui, icon: Icon) {
    let (rect, _) = ui.allocate_exact_size(vec2(SMALL, SMALL), Sense::hover());
    paint(ui, rect, icon, ui.visuals().text_color());
}

/// Etkin/pasif olabilen simgeli düğme.
pub fn button_en(ui: &mut Ui, icon: Icon, text: &str, shortcut: &str, selected: bool, enabled: bool) -> Response {
    ui.add_enabled_ui(enabled, |ui| button(ui, icon, text, shortcut, selected)).inner
}
