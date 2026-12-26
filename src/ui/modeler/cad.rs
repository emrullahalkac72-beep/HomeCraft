//! CAD yardımcıları (3B Modelleme): ölçüm aracı (mesafe ve açı, köşe/orta nokta yakalamalı),
//! kesit düzlemi ve seçim bilgisi (alan, hacim, ağırlık).

use super::view::View;
use super::{hit_triangle, EvApp};
use crate::solid::{csg, mesh, Poly, P3};
use eframe::egui::{self, Color32, Pos2};

#[derive(Clone, Debug, PartialEq)]
pub enum Meas {
    Dist(P3, P3),
    /// (uç, tepe, uç)
    Angle(P3, P3, P3),
}

/// Kesit düzlemi: eksen (0=X,1=Y,2=Z) ve konumu (mm); `flip` hangi yanın kesileceğini seçer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clip {
    pub on: bool,
    pub axis: usize,
    pub pos: f64,
    pub flip: bool,
}

impl Default for Clip {
    fn default() -> Self {
        Self { on: false, axis: 2, pos: 1000.0, flip: false }
    }
}

/// İki nokta arası mesafe ve eksen farkları.
pub fn dist(a: P3, b: P3) -> f64 {
    csg::len(csg::sub(a, b))
}

/// `b` tepe noktasında a–b–c açısı (derece).
pub fn angle(a: P3, b: P3, c: P3) -> f64 {
    let (u, v) = (csg::sub(a, b), csg::sub(c, b));
    let (lu, lv) = (csg::len(u), csg::len(v));
    if lu < 1e-9 || lv < 1e-9 {
        return 0.0;
    }
    (csg::dot(u, v) / (lu * lv)).clamp(-1.0, 1.0).acos().to_degrees()
}

/// Çokgeni düzlemin korunan tarafına (`n·p <= pos`, `flip` ise ters) kırpar.
pub fn clip_poly(poly: &Poly, c: &Clip) -> Option<Poly> {
    if !c.on {
        return Some(poly.clone());
    }
    let sign = if c.flip { -1.0 } else { 1.0 };
    let d = |p: &P3| sign * (p[c.axis] - c.pos); // <= 0 korunur
    let mut out: Vec<P3> = Vec::with_capacity(poly.pts.len() + 2);
    let n = poly.pts.len();
    for i in 0..n {
        let (a, b) = (poly.pts[i], poly.pts[(i + 1) % n]);
        let (da, db) = (d(&a), d(&b));
        if da <= 0.0 {
            out.push(a);
        }
        if (da < 0.0 && db > 0.0) || (da > 0.0 && db < 0.0) {
            let t = da / (da - db);
            out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]);
        }
    }
    (out.len() >= 3).then(|| Poly { pts: out, color: poly.color })
}

/// Kapalı cisimlerin kesit yüzeyi: düzlemle kesişimi (içi boşlukları da koruyarak) dörtgenlere böler.
/// Dönen çokgenler düzlem üzerindedir (3B noktalar).
pub fn section_caps(world: &[Poly], c: &Clip) -> Vec<Vec<P3>> {
    let (a1, a2) = ((c.axis + 1) % 3, (c.axis + 2) % 3);
    let side = |p: &P3| p[c.axis] - c.pos > 0.0;
    let mut segs: Vec<((f64, f64), (f64, f64))> = Vec::new();
    for poly in world {
        let n = poly.pts.len();
        let mut cross: Vec<(f64, f64)> = Vec::new();
        for i in 0..n {
            let (a, b) = (poly.pts[i], poly.pts[(i + 1) % n]);
            if side(&a) != side(&b) {
                let t = (c.pos - a[c.axis]) / (b[c.axis] - a[c.axis]);
                cross.push((a[a1] + (b[a1] - a[a1]) * t, a[a2] + (b[a2] - a[a2]) * t));
            }
        }
        if cross.len() < 2 {
            continue;
        }
        // Çokgenin kesişim doğrusu boyunca sırala ve çiftle (içbükey yüzlerde de doğru).
        let (mut lo, mut hi) = (cross[0], cross[0]);
        for p in &cross {
            if (p.0, p.1) < lo {
                lo = *p;
            }
            if (p.0, p.1) > hi {
                hi = *p;
            }
        }
        let (dx, dy) = (hi.0 - lo.0, hi.1 - lo.1);
        cross.sort_by(|p, q| ((p.0 - lo.0) * dx + (p.1 - lo.1) * dy).total_cmp(&((q.0 - lo.0) * dx + (q.1 - lo.1) * dy)));
        for pair in cross.chunks_exact(2) {
            if (pair[0].0 - pair[1].0).abs() + (pair[0].1 - pair[1].1).abs() > 1e-9 {
                segs.push((pair[0], pair[1]));
            }
        }
    }
    let mut ys: Vec<f64> = segs.iter().flat_map(|s| [s.0 .1, s.1 .1]).collect();
    ys.sort_by(|a, b| a.total_cmp(b));
    ys.dedup_by(|a, b| (*a - *b).abs() < 1e-7);
    let to3 = |u: f64, v: f64| {
        let mut p = [0.0; 3];
        p[c.axis] = c.pos;
        p[a1] = u;
        p[a2] = v;
        p
    };
    let mut out = Vec::new();
    for w in ys.windows(2) {
        let (y0, y1) = (w[0], w[1]);
        let ym = (y0 + y1) / 2.0;
        let mut xs: Vec<(f64, f64, f64)> = Vec::new(); // (x ortada, x altta, x üstte)
        for (p, q) in &segs {
            let (lo, hi) = if p.1 <= q.1 { (p, q) } else { (q, p) };
            if hi.1 - lo.1 < 1e-9 || lo.1 > ym || hi.1 <= ym {
                continue;
            }
            let at = |y: f64| lo.0 + (hi.0 - lo.0) * (y - lo.1) / (hi.1 - lo.1);
            xs.push((at(ym), at(y0), at(y1)));
        }
        xs.sort_by(|a, b| a.0.total_cmp(&b.0));
        for pair in xs.chunks_exact(2) {
            out.push(vec![to3(pair[0].1, y0), to3(pair[1].1, y0), to3(pair[1].2, y1), to3(pair[0].2, y1)]);
        }
    }
    out
}

impl EvApp {
    /// Nesne yakalama: taşınan cisimlerin köşe/kenar ortaları, diğer cisimlerinkine yaklaşırsa
    /// gereken ek öteleme (XY) ve hedef nokta. `shifts`: cisim, şimdiki konumuna göre öteleme.
    pub(super) fn cad_object_snap(&self, view: &View, shifts: &[(u64, P3)], xy_only: bool, axis: Option<P3>) -> Option<(P3, P3, &'static str)> {
        let b = self.modeler.scene.as_ref()?;
        let moving: Vec<u64> = shifts.iter().map(|s| s.0).collect();
        let pts_of = |id: u64| -> Vec<(P3, &'static str)> {
            let mut v: Vec<(P3, &'static str)> = Vec::new();
            for l in b.lines.iter().filter(|l| l.solid == id) {
                v.push((l.a, "Köşe"));
                v.push((l.b, "Köşe"));
                v.push((csg::mul(csg::add(l.a, l.b), 0.5), "Orta nokta"));
            }
            if v.is_empty() {
                if let Some((_, tris)) = b.picks.iter().find(|(i, _)| *i == id) {
                    v.extend(tris.iter().flatten().map(|p| ([p.x, p.y, p.z], "Köşe")));
                }
            }
            v.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            v.dedup_by(|a, b| csg::len(csg::sub(a.0, b.0)) < 1.0);
            v
        };
        let mut still: Vec<(P3, &'static str)> = Vec::new();
        for (id, _) in b.picks.iter().filter(|(i, _)| !moving.contains(i)) {
            still.extend(pts_of(*id));
            if still.len() > 20_000 {
                break;
            }
        }
        if still.is_empty() {
            return None;
        }
        let thr = 12.0 * view.mm_per_px(view.target());
        let mut best: Option<(f64, P3, P3, &'static str)> = None;
        for (id, shift) in shifts {
            for (m, _) in pts_of(*id).into_iter().take(2000) {
                let m = csg::add(m, *shift);
                for (s, label) in &still {
                    let mut d = csg::sub(*s, m);
                    if xy_only {
                        d[2] = 0.0;
                    }
                    let mut adj = d;
                    if let Some(dir) = axis {
                        // Eksenle kısıtlı hareket: yalnız eksen yönünde ayarla; dikey sapma eşik içinde olmalı.
                        let along = csg::dot(d, dir);
                        let perp = csg::sub(d, csg::mul(dir, along));
                        if csg::len(perp) > thr {
                            continue;
                        }
                        adj = csg::mul(dir, along);
                    }
                    let dist = csg::len(adj);
                    if dist <= thr && best.as_ref().is_none_or(|b| dist < b.0) {
                        best = Some((dist, adj, *s, label));
                    }
                }
            }
        }
        best.map(|(_, adj, target, label)| (adj, target, label))
    }

    /// İmlecin altındaki yakalama noktası: köşe, kenar ortası, yüzey ya da zemin.
    pub(super) fn cad_snap(&self, view: &View, p: Pos2) -> Option<(P3, &'static str)> {
        let b = self.modeler.scene.as_ref()?;
        let near = |w: P3| view.project(w).map(|(s, _)| s.distance(p)).filter(|d| *d <= 14.0);
        let mut best: Option<(f32, P3, &'static str)> = None;
        let mut consider = |w: P3, label: &'static str, bias: f32| {
            if let Some(d) = near(w) {
                if best.as_ref().is_none_or(|b| d + bias < b.0) {
                    best = Some((d + bias, w, label));
                }
            }
        };
        for (_, tris) in &b.picks {
            for t in tris {
                for v in t {
                    consider([v.x, v.y, v.z], "Köşe", 0.0);
                }
            }
        }
        for l in &b.lines {
            consider(csg::mul(csg::add(l.a, l.b), 0.5), "Orta nokta", 3.0);
        }
        if let Some((_, w, label)) = best {
            return Some((w, label));
        }
        let (o, d) = view.ray(p);
        let hit = b.picks.iter().flat_map(|(_, tris)| tris.iter().filter_map(|t| hit_triangle(o, d, t))).min_by(|a, b| a.total_cmp(b));
        if let Some(t) = hit {
            return Some((csg::add(o, csg::mul(d, t)), "Yüzey"));
        }
        let z = self.floor_z();
        let t = (z - o[2]) / d[2];
        (d[2].abs() > 1e-6 && t > 0.0).then(|| (csg::add(o, csg::mul(d, t)), "Zemin"))
    }

    /// Ölçüm kipinde tıklama: noktayı ekler, mesafe için 2, açı için 3 noktada ölçümü tamamlar.
    pub(super) fn cad_measure_click(&mut self, view: &View, p: Pos2) {
        let Some((w, _)) = self.cad_snap(view, p) else { return };
        self.modeler.measure_pts.push(w);
        let need = if self.modeler.measure_mode == 0 { 2 } else { 3 };
        if self.modeler.measure_pts.len() >= need {
            let pts = std::mem::take(&mut self.modeler.measure_pts);
            let m = if need == 2 { Meas::Dist(pts[0], pts[1]) } else { Meas::Angle(pts[0], pts[1], pts[2]) };
            let text = self.cad_text(&m);
            self.modeler.measures.push(m);
            self.model_done(format!("Ölçüm: {text}"));
        }
    }

    pub(crate) fn cad_text(&self, m: &Meas) -> String {
        let u = self.project.settings.unit;
        match m {
            Meas::Dist(a, b) => format!("{} (ΔX {} · ΔY {} · ΔZ {})", u.format(dist(*a, *b)), u.format((a[0] - b[0]).abs()), u.format((a[1] - b[1]).abs()), u.format((a[2] - b[2]).abs())),
            Meas::Angle(a, b, c) => format!("{:.2}°", angle(*a, *b, *c)).replace('.', ","),
        }
    }

    /// Ölçümleri, yakalama işaretini ve kesit düzlemini çizer.
    pub(super) fn cad_overlay(&self, painter: &egui::Painter, view: &View, pointer: Option<Pos2>) {
        let cyan = Color32::from_rgb(0, 190, 220);
        let u = self.project.settings.unit;
        let label = |at: Pos2, text: String, color: Color32| {
            let galley = painter.layout_no_wrap(text, egui::FontId::proportional(12.5), Color32::WHITE);
            let r = egui::Rect::from_center_size(at, galley.size() + egui::vec2(10.0, 4.0));
            painter.rect_filled(r, 4.0, color.gamma_multiply(0.9));
            painter.galley(r.min + egui::vec2(5.0, 2.0), galley, Color32::WHITE);
        };
        let dot = |w: P3| {
            if let Some((s, _)) = view.project(w) {
                painter.circle_filled(s, 3.5, Color32::WHITE);
                painter.circle_stroke(s, 3.5, egui::Stroke::new(1.5_f32, cyan));
            }
        };
        // Kesit düzlemi: yarı saydam çerçeve.
        let c = self.modeler.clip;
        if c.on {
            let (lo, hi) = self.solids_bounds(None).unwrap_or(([-3000.0; 3], [3000.0; 3]));
            let pad = 600.0;
            let (a1, a2) = ((c.axis + 1) % 3, (c.axis + 2) % 3);
            let q = |u: f64, v: f64| {
                let mut p = [0.0; 3];
                p[c.axis] = c.pos;
                p[a1] = u;
                p[a2] = v;
                p
            };
            let pts = [q(lo[a1] - pad, lo[a2] - pad), q(hi[a1] + pad, lo[a2] - pad), q(hi[a1] + pad, hi[a2] + pad), q(lo[a1] - pad, hi[a2] + pad)];
            let sp: Vec<Pos2> = pts.iter().filter_map(|w| view.project(*w).map(|(s, _)| s)).collect();
            if sp.len() == 4 {
                painter.add(egui::Shape::convex_polygon(sp.clone(), Color32::from_rgba_unmultiplied(255, 90, 90, 28), egui::Stroke::new(1.2_f32, Color32::from_rgb(235, 80, 80))));
            }
        }
        for m in &self.modeler.measures {
            match m {
                Meas::Dist(a, b) => {
                    if let (Some((pa, _)), Some((pb, _))) = (view.project(*a), view.project(*b)) {
                        painter.line_segment([pa, pb], egui::Stroke::new(2.0_f32, cyan));
                        dot(*a);
                        dot(*b);
                        label(pa.lerp(pb, 0.5) + egui::vec2(0.0, -14.0), u.format(dist(*a, *b)), Color32::from_rgb(0, 130, 160));
                        label(pa.lerp(pb, 0.5) + egui::vec2(0.0, 8.0), format!("ΔX {} · ΔY {} · ΔZ {}", u.format((a[0] - b[0]).abs()), u.format((a[1] - b[1]).abs()), u.format((a[2] - b[2]).abs())), Color32::from_rgb(70, 80, 95));
                    }
                }
                Meas::Angle(a, b, c) => {
                    if let (Some((pa, _)), Some((pb, _)), Some((pc, _))) = (view.project(*a), view.project(*b), view.project(*c)) {
                        painter.line_segment([pb, pa], egui::Stroke::new(2.0_f32, cyan));
                        painter.line_segment([pb, pc], egui::Stroke::new(2.0_f32, cyan));
                        dot(*a);
                        dot(*b);
                        dot(*c);
                        let (da, dc) = ((pa - pb).normalized(), (pc - pb).normalized());
                        let mid = (da + dc).normalized();
                        let at = if mid.length() > 0.1 { pb + mid * 34.0 } else { pb + egui::vec2(30.0, 0.0) };
                        label(at, format!("{:.1}°", angle(*a, *b, *c)).replace('.', ","), Color32::from_rgb(0, 130, 160));
                    }
                }
            }
        }
        if let Some((w, name)) = self.modeler.snap_marker {
            if let Some((s, _)) = view.project(w) {
                painter.rect_stroke(egui::Rect::from_center_size(s, egui::vec2(13.0, 13.0)), 0.0, egui::Stroke::new(2.0_f32, Color32::from_rgb(255, 170, 0)), egui::StrokeKind::Middle);
                label(s + egui::vec2(0.0, -20.0), format!("Yakalandı: {name}"), Color32::from_rgb(180, 110, 0));
            }
        }
        if !self.modeler.measure_on {
            return;
        }
        let pend = &self.modeler.measure_pts;
        for (i, w) in pend.iter().enumerate() {
            dot(*w);
            if i > 0 {
                if let (Some((a, _)), Some((b, _))) = (view.project(pend[i - 1]), view.project(*w)) {
                    painter.line_segment([a, b], egui::Stroke::new(1.5_f32, cyan.gamma_multiply(0.7)));
                }
            }
        }
        if let Some(p) = pointer.filter(|p| view.rect.contains(*p)) {
            if let Some((w, name)) = self.cad_snap(view, p) {
                if let Some((s, _)) = view.project(w) {
                    painter.rect_stroke(egui::Rect::from_center_size(s, egui::vec2(11.0, 11.0)), 0.0, egui::Stroke::new(2.0_f32, Color32::from_rgb(255, 170, 0)), egui::StrokeKind::Middle);
                    let mut text = name.to_string();
                    if let Some(last) = pend.last() {
                        text = format!("{name} · {}", u.format(dist(*last, w)));
                    }
                    label(s + egui::vec2(0.0, -20.0), text, Color32::from_rgb(180, 110, 0));
                    if let (Some(last), Some((pl, _))) = (pend.last(), view.project(*pend.last().unwrap_or(&w))) {
                        let _ = last;
                        painter.line_segment([pl, s], egui::Stroke::new(1.0_f32, Color32::from_rgb(255, 170, 0)));
                    }
                }
            }
        }
    }

    /// Sol panel: ölçüm, kesit ve seçim bilgisi.
    pub(super) fn cad_panel(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new("Ölçüm, kesit ve bilgi").id_salt("cad_panel").default_open(false).show(ui, |ui| {
            ui.checkbox(&mut self.project.settings.object_snap, "Taşırken cisimleri köşe/kenara yakala").on_hover_text("Cismi sürüklerken ya da ok tutamağıyla taşırken köşe ve kenar ortaları diğer cisimlerinkine yapışır. Alt tuşu geçici kapatır.");
            ui.separator();
            ui.strong("Ölçüm aracı");
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut self.modeler.measure_on, "Ölçüm kipi");
                ui.selectable_value(&mut self.modeler.measure_mode, 0, "Mesafe");
                ui.selectable_value(&mut self.modeler.measure_mode, 1, "Açı");
            });
            ui.label(egui::RichText::new("Köşe, kenar ortası veya yüzeye tıklayın (mesafe 2, açı 3 nokta: uç · tepe · uç).").small());
            if !self.modeler.measure_pts.is_empty() || !self.modeler.measures.is_empty() {
                if ui.small_button("Ölçümleri temizle").clicked() {
                    self.modeler.measure_pts.clear();
                    self.modeler.measures.clear();
                }
            }
            let mut remove = None;
            for (i, m) in self.modeler.measures.iter().enumerate() {
                ui.horizontal(|ui| {
                    if ui.small_button("✕").clicked() {
                        remove = Some(i);
                    }
                    ui.label(self.cad_text(m));
                });
            }
            if let Some(i) = remove {
                self.modeler.measures.remove(i);
            }
            ui.separator();
            ui.strong("Kesit düzlemi");
            let unit = self.project.settings.unit;
            let mut c = self.modeler.clip;
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut c.on, "Kesit aç");
                for (i, n) in ["X", "Y", "Z"].iter().enumerate() {
                    ui.selectable_value(&mut c.axis, i, *n);
                }
                ui.checkbox(&mut c.flip, "Ters yan");
            });
            super::unit_field(ui, unit, "Konum", &mut c.pos, -1e6);
            if c != self.modeler.clip {
                if c.axis != self.modeler.clip.axis || (!self.modeler.clip.on && c.on && c.pos == self.modeler.clip.pos) {
                    // Eksen değişince ya da ilk açılışta seçimin/sahnenin ortasına yerleştir.
                    if let Some((lo, hi)) = self.solids_bounds(Some(&self.modeler.selected)).or_else(|| self.solids_bounds(None)) {
                        c.pos = (lo[c.axis] + hi[c.axis]) / 2.0;
                    }
                }
                self.modeler.clip = c;
            }
            ui.separator();
            ui.strong("Seçim bilgisi");
            let ids = self.modeler.selected.clone();
            if ids.is_empty() {
                ui.label(egui::RichText::new("Bir veya birkaç cisim seçin.").small());
            } else {
                let (mut area, mut vol) = (0.0, 0.0);
                for s in self.project.solids.iter().filter(|s| ids.contains(&s.id)) {
                    let tris = mesh::triangles(&s.mesh());
                    area += tris.iter().map(|(t, _)| 0.5 * csg::len(csg::cross(csg::sub(t[1], t[0]), csg::sub(t[2], t[0])))).sum::<f64>();
                    vol += mesh::volume(&tris).abs();
                }
                ui.label(format!("Yüzey alanı: {:.3} m²", area / 1e6));
                ui.label(format!("Hacim: {:.3} m³", vol / 1e9));
                ui.horizontal(|ui| {
                    ui.label("Yoğunluk");
                    ui.add(egui::DragValue::new(&mut self.modeler.density).range(1.0..=25000.0).speed(10.0).suffix(" kg/m³"));
                });
                ui.label(format!("Ağırlık: {:.1} kg", vol / 1e9 * self.modeler.density));
                if let Some((lo, hi)) = self.solids_bounds(Some(&ids)) {
                    ui.label(format!("Sınır kutusu: {} × {} × {}", unit.format(hi[0] - lo[0]), unit.format(hi[1] - lo[1]), unit.format(hi[2] - lo[2])));
                    ui.label(format!("Merkez: {} · {} · {}", unit.format((lo[0] + hi[0]) / 2.0), unit.format((lo[1] + hi[1]) / 2.0), unit.format((lo[2] + hi[2]) / 2.0)));
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mesafe_ve_aci() {
        assert!((dist([0.0, 0.0, 0.0], [3.0, 4.0, 0.0]) - 5.0).abs() < 1e-9);
        assert!((angle([1.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]) - 90.0).abs() < 1e-9);
        assert!((angle([1.0, 0.0, 0.0], [0.0, 0.0, 0.0], [1.0, 1.0, 0.0]) - 45.0).abs() < 1e-9);
    }

    fn cube(lo: f64, hi: f64) -> Vec<Poly> {
        let p = |x: f64, y: f64, z: f64| [x, y, z];
        let f = |pts: Vec<P3>| Poly { pts, color: [9, 9, 9] };
        vec![
            f(vec![p(lo, lo, lo), p(hi, lo, lo), p(hi, hi, lo), p(lo, hi, lo)]),
            f(vec![p(lo, lo, hi), p(hi, lo, hi), p(hi, hi, hi), p(lo, hi, hi)]),
            f(vec![p(lo, lo, lo), p(hi, lo, lo), p(hi, lo, hi), p(lo, lo, hi)]),
            f(vec![p(lo, hi, lo), p(hi, hi, lo), p(hi, hi, hi), p(lo, hi, hi)]),
            f(vec![p(lo, lo, lo), p(lo, hi, lo), p(lo, hi, hi), p(lo, lo, hi)]),
            f(vec![p(hi, lo, lo), p(hi, hi, lo), p(hi, hi, hi), p(hi, lo, hi)]),
        ]
    }

    fn area(polys: &[Vec<P3>]) -> f64 {
        polys.iter().map(|q| 0.5 * csg::len(csg::cross(csg::sub(q[1], q[0]), csg::sub(q[2], q[0]))) + 0.5 * csg::len(csg::cross(csg::sub(q[2], q[0]), csg::sub(q[3], q[0])))).sum()
    }

    #[test]
    fn kesit_yuzeyi_dolu_ve_ici_bos_cisimde_dogru_alan_verir() {
        let c = Clip { on: true, axis: 0, pos: 5.0, flip: false };
        let solid = cube(0.0, 10.0);
        let caps = section_caps(&solid, &c);
        assert!((area(&caps) - 100.0).abs() < 1e-6, "{}", area(&caps));
        assert!(caps.iter().all(|q| q.iter().all(|p| (p[0] - 5.0).abs() < 1e-9)));
        // İçi boş (kabuk): dış küp 10, iç küp 4 → 100 - 16.
        let mut hollow = cube(0.0, 10.0);
        hollow.extend(cube(3.0, 7.0));
        assert!((area(&section_caps(&hollow, &c)) - 84.0).abs() < 1e-6);
        // Düzlem cismin dışında: yüzey yok.
        assert!(section_caps(&solid, &Clip { pos: 20.0, ..c }).is_empty());
    }

    #[test]
    fn kesit_cokgeni_yarida_keser() {
        let sq = Poly { pts: vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0], [0.0, 10.0, 0.0]], color: [1, 2, 3] };
        let c = Clip { on: true, axis: 0, pos: 4.0, flip: false };
        let r = clip_poly(&sq, &c).unwrap();
        assert!(r.pts.iter().all(|p| p[0] <= 4.0 + 1e-9) && r.pts.iter().any(|p| (p[0] - 4.0).abs() < 1e-9));
        let flipped = clip_poly(&sq, &Clip { flip: true, ..c }).unwrap();
        assert!(flipped.pts.iter().all(|p| p[0] >= 4.0 - 1e-9));
        assert!(clip_poly(&sq, &Clip { pos: -1.0, ..c }).is_none(), "tamamen kesilen yüz kalmaz");
        assert_eq!(clip_poly(&sq, &Clip { on: false, ..c }).unwrap().pts.len(), 4);
    }
}
