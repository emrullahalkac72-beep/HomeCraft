//! Yan paneller: plan sihirbazı, kütüphane, asistan, özellikler ve raporlar.

use crate::ops::{self, Op};
use super::{EvApp, ExportKind, LeftTab, RightTab, Tool};
use crate::ai::{self, Provider};
use crate::assistant;
use crate::constraints::{Severity, DISCLAIMER};
use crate::cost::{compute, money, ExtraItem, PRICE_NOTE};
use crate::doors_windows::{placement_error, OpeningKind};
use crate::edit::{self, Item};
use crate::furniture::FurnitureKind;
use crate::geometry::{area, label_point, perimeter};
use crate::materials::takeoff;
use crate::planner::{Compass, Side, PlanMode, MAX_APARTMENTS, block_letter, MAX_BLOCKS};
use super::icons::{self, Icon};
use crate::project::{floor_name, FloorMaterial, RoomKind, ShapeKind, Unit, WallFinish, MAX_FLOORS};
use crate::walls::{WallKind, MAX_BULGE};
use eframe::egui::{self, Color32, RichText};

const WARN: Color32 = Color32::from_rgb(196, 122, 12);
/// Dolgu rengi (üzerine beyaz yazı).
const ACCENT: Color32 = Color32::from_rgb(28, 110, 90);
/// Açık ve koyu zeminde okunan yazı rengi.
const ACCENT_TEXT: Color32 = Color32::from_rgb(42, 152, 120);

/// Birim dönüşümlü uzunluk kutusu; değiştiyse true.
fn length(ui: &mut egui::Ui, unit: Unit, mm: &mut f64, min: f64, max: f64) -> bool {
    let mut v = unit.from_mm(*mm);
    let decimals = match unit {
        Unit::Mm => 0,
        Unit::Cm => 1,
        Unit::M => 3,
    };
    let r = ui.add(
        egui::DragValue::new(&mut v)
            .speed(unit.from_mm(10.0))
            .max_decimals(decimals)
            .range(unit.from_mm(min)..=unit.from_mm(max))
            .suffix(format!(" {}", unit.label())),
    );
    if r.changed() {
        *mm = unit.to_mm(v);
    }
    r.changed()
}

fn combo<T: PartialEq + Copy>(ui: &mut egui::Ui, id: &str, value: &mut T, all: &[T], label: impl Fn(T) -> &'static str) -> bool {
    let mut changed = false;
    egui::ComboBox::from_id_salt(id).selected_text(label(*value)).show_ui(ui, |ui| {
        for v in all {
            changed |= ui.selectable_value(value, *v, label(*v)).changed();
        }
    });
    changed
}

fn bubble(ui: &mut egui::Ui, user: bool, who: &str, text: &str) {
    let frame = egui::Frame::group(ui.style()).fill(match (ui.visuals().dark_mode, user) {
        (false, true) => Color32::from_rgb(232, 240, 250),
        (false, false) => Color32::from_rgb(240, 245, 240),
        (true, true) => Color32::from_rgb(34, 48, 68),
        (true, false) => Color32::from_rgb(32, 52, 44),
    });
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(who).small().strong());
        ui.label(text);
    });
}

impl EvApp {
    pub(super) fn left_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.left_tab, LeftTab::Plan, "Plan");
            ui.selectable_value(&mut self.left_tab, LeftTab::Library, "Kütüphane");
            ui.selectable_value(&mut self.left_tab, LeftTab::Assistant, "Asistan");
        });
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match self.left_tab {
            LeftTab::Plan => self.plan_tab(ui),
            LeftTab::Library => self.library_tab(ui),
            LeftTab::Assistant => self.assistant_tab(ui),
        });
    }

    fn plan_tab(&mut self, ui: &mut egui::Ui) {
        ui.heading("İhtiyaç programı");
        // Üzerinde çalışılan kat.
        ui.horizontal(|ui| {
            ui.label("Kat");
            self.floor_combo(ui, "plan_floor");
        });
        ui.horizontal_wrapped(|ui| {
            let input = &mut self.project.input;
            ui.label("Tür");
            ui.selectable_value(&mut input.mode, PlanMode::House, "Müstakil ev");
            ui.selectable_value(&mut input.mode, PlanMode::Block, "Apartman");
        });
        let name = self.current().name.clone();
        ui.horizontal_wrapped(|ui| {
            let input = &mut self.project.input;
            ui.label("Uygula");
            ui.selectable_value(&mut input.only_active_floor, false, "Tüm bina");
            ui.selectable_value(&mut input.only_active_floor, true, format!("Yalnız {name}"));
        });
        ui.separator();
        match self.project.input.mode {
            PlanMode::House => self.house_inputs(ui),
            PlanMode::Block => self.block_inputs(ui),
        }
        let input = &mut self.project.input;
        if input.mode == PlanMode::House {
        ui.collapsing("Yaklaşık oda alanları (isteğe bağlı)", |ui| {
            for kind in [RoomKind::Living, RoomKind::Kitchen, RoomKind::MasterBedroom, RoomKind::Bedroom, RoomKind::Bathroom, RoomKind::Study] {
                ui.horizontal(|ui| {
                    let index = input.area_requests.iter().position(|r| r.0 == kind);
                    let mut on = index.is_some();
                    if ui.checkbox(&mut on, kind.label()).changed() {
                        match index {
                            Some(i) => {
                                input.area_requests.remove(i);
                            }
                            None => input.area_requests.push((kind, if kind == RoomKind::Living { 28.0 } else { 12.0 })),
                        }
                    }
                    if let Some(r) = input.area_requests.iter_mut().find(|r| r.0 == kind) {
                        ui.add(egui::DragValue::new(&mut r.1).speed(0.5).range(2.0..=120.0).suffix(" m²"));
                    }
                });
            }
        });
        ui.collapsing("Öncelik ağırlıkları", |ui| {
            let w = &mut input.weights;
            for (label, v) in [
                ("Alan uyumu", &mut w.area_fit),
                ("Oda oranları", &mut w.proportion),
                ("Az koridor", &mut w.circulation),
                ("Gün ışığı", &mut w.daylight),
                ("Mahremiyet", &mut w.privacy),
                ("Tesisat", &mut w.wet_group),
                ("Komşuluk", &mut w.adjacency),
            ] {
                ui.add(egui::Slider::new(v, 0.0..=3.0).step_by(0.5).text(label));
            }
        });
        }
        ui.add_space(6.0);
        let button = egui::Button::new(RichText::new("✦  Plan oluştur").size(15.0).color(Color32::WHITE)).fill(ACCENT);
        if ui.add_sized([ui.available_width(), 34.0], button).clicked() {
            self.generate_plan();
        }
        for m in &self.plan_messages {
            ui.colored_label(WARN, format!("⚠ {m}"));
        }
        self.structure_box(ui);
        if self.alternatives.is_empty() {
            return;
        }
        ui.separator();
        ui.heading("Alternatifler");
        let mut apply = None;
        for (i, a) in self.alternatives.iter().enumerate() {
            let chosen = self.chosen == Some(i);
            if ui.selectable_label(chosen, format!("{}  —  {:.0}/100", a.title, a.score.total)).clicked() {
                apply = Some(i);
            }
        }
        if let Some(a) = self.chosen.and_then(|i| self.alternatives.get(i)) {
            ui.add_space(4.0);
            if self.project.input.mode == PlanMode::House {
                for (name, v) in a.score.rows() {
                    ui.add(egui::ProgressBar::new((v / 100.0) as f32).text(format!("{name}: {v:.0}")));
                }
            } else {
                ui.label(RichText::new("Apartmanda puan yalnız oda alanı ve oranlarının uyumunu gösterir.").small());
            }
            for w in &a.warnings {
                ui.colored_label(WARN, format!("⚠ {w}"));
            }
            ui.collapsing("Hedef ve gerçekleşen alanlar", |ui| {
                egui::Grid::new("targets").striped(true).num_columns(3).show(ui, |ui| {
                    ui.strong("Mekân");
                    ui.strong("Hedef");
                    ui.strong("Net");
                    ui.end_row();
                    for (floor, name, target, net) in &a.areas {
                        ui.label(if a.floors.len() > 1 { format!("{floor}. {name}") } else { name.clone() });
                        ui.label(if *target > 0.0 { format!("{target:.1}") } else { "—".into() });
                        ui.label(format!("{net:.1}"));
                        ui.end_row();
                    }
                });
            });
        }
        if let Some(i) = apply {
            self.apply_alternative(i);
        }
    }

    /// Taşıyıcı sistem: kolon, kiriş ya da ikisi birden.
    fn structure_box(&mut self, ui: &mut egui::Ui) {
        use crate::project::StructureMode;
        ui.separator();
        ui.heading("Taşıyıcı sistem");
        let unit = self.unit();
        let s = &mut self.project.structure;
        ui.horizontal_wrapped(|ui| {
            for m in StructureMode::ALL {
                ui.selectable_value(&mut s.mode, m, m.label());
            }
        });
        ui.label(RichText::new(crate::structure::mode_summary(s.mode)).small());
        egui::Grid::new("structure_sizes").num_columns(2).show(ui, |ui| {
            if s.mode.columns() {
                ui.label("Kolon genişliği");
                length(ui, unit, &mut s.col_w, 100.0, 2000.0);
                ui.end_row();
                ui.label("Kolon derinliği");
                length(ui, unit, &mut s.col_d, 100.0, 2000.0);
                ui.end_row();
            }
            if s.mode.beams() {
                ui.label("Kiriş genişliği");
                length(ui, unit, &mut s.beam_w, 100.0, 1500.0);
                ui.end_row();
                ui.label("Kiriş derinliği");
                length(ui, unit, &mut s.beam_h, 150.0, 1500.0);
                ui.end_row();
            }
            ui.label("En büyük açıklık");
            length(ui, unit, &mut s.span, 1500.0, 12_000.0);
            ui.end_row();
        });
        let name = self.current().name.clone();
        ui.horizontal_wrapped(|ui| {
            let s = &mut self.project.structure;
            ui.label("Uygula");
            ui.selectable_value(&mut s.active_floor_only, false, "Tüm bina");
            ui.selectable_value(&mut s.active_floor_only, true, format!("Yalnız {name}"));
        });
        let floors: Vec<usize> = if self.project.structure.active_floor_only { vec![self.floor] } else { (0..self.project.floors.len()).collect() };
        if ui.add_sized([ui.available_width(), 28.0], egui::Button::new("Taşıyıcı sistemi oluştur")).clicked() {
            let (c, b) = crate::structure::generate(&mut self.project, &floors);
            self.commit();
            self.status = if c + b == 0 { "Önce duvar çizin veya plan oluşturun.".into() } else { format!("Taşıyıcı sistem oluşturuldu: {c} kolon, {b} kiriş.") };
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Kolon çiz").on_hover_text("U").clicked() {
                self.set_tool(Tool::Column);
            }
            if ui.button("Kiriş çiz").on_hover_text("B").clicked() {
                self.set_tool(Tool::Beam);
            }
            if ui.button("Kaldır").on_hover_text("Seçili kat(lar)daki tüm kolon ve kirişleri siler").clicked() {
                let n = crate::structure::clear(&mut self.project, &floors);
                self.commit();
                self.status = format!("{n} kolon/kiriş kaldırıldı.");
            }
        });
        ui.label(RichText::new("Kolon ve kirişler 2B planda ve 3B modelde görünür; Görünüm menüsünden ayrı ayrı gizlenebilir.").small());
    }

    fn floor_combo(&mut self, ui: &mut egui::Ui, id: &str) {
        let mut floor = self.floor;
        egui::ComboBox::from_id_salt(id).selected_text(self.current().name.clone()).show_ui(ui, |ui| {
            for (i, f) in self.project.floors.iter().enumerate() {
                ui.selectable_value(&mut floor, i, &f.name);
            }
        });
        if floor != self.floor {
            self.floor = floor;
            self.selection.clear();
            self.canvas.reset();
        }
    }

    fn block_inputs(&mut self, ui: &mut egui::Ui) {
        let input = &mut self.project.input;
        let mut blocks = input.block_count();
        egui::Grid::new("site").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            ui.label("Blok sayısı");
            if ui.add(egui::DragValue::new(&mut blocks).speed(0.05).range(1..=MAX_BLOCKS)).changed() {
                input.set_block_count(blocks);
            }
            ui.end_row();
            if blocks > 1 {
                ui.label("Bloklar arası");
                ui.add(egui::DragValue::new(&mut input.block_gap).speed(0.2).range(4.0..=50.0).suffix(" m"));
                ui.end_row();
                ui.label("Sırada blok");
                ui.add(egui::DragValue::new(&mut input.blocks_per_row).speed(0.05).range(1..=MAX_BLOCKS as u32));
                ui.end_row();
            }
        });
        self.edit_block = self.edit_block.min(input.block_count() - 1);
        if blocks > 1 {
            ui.horizontal_wrapped(|ui| {
                for i in 0..input.block_count() {
                    ui.selectable_value(&mut self.edit_block, i, format!("{} blok", block_letter(i as u32 + 1)));
                }
            });
        }
        let current = self.edit_block;
        let only_floor = input.only_active_floor;
        {
            let (apartments, floors) = input.block_mut(current);
            egui::Grid::new("block").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                ui.label("Kattaki daire sayısı");
                let mut n = apartments.len();
                if ui.add(egui::DragValue::new(&mut n).speed(0.05).range(1..=MAX_APARTMENTS)).changed() {
                    let like = apartments.last().copied().unwrap_or_default();
                    apartments.resize(n, like);
                }
                ui.end_row();
                if !only_floor {
                    ui.label("Kat sayısı");
                    ui.add(egui::DragValue::new(floors).speed(0.05).range(1..=MAX_FLOORS as u32));
                    ui.end_row();
                }
            });
        }
        ui.horizontal(|ui| {
            ui.label("Bahçe cephesi yönü");
            combo(ui, "block_compass", &mut input.back_faces, &Compass::ALL, Compass::label);
        });
        ui.checkbox(&mut input.auto_furnish, "Mobilyaları da yerleştir");
        let (apartments, floors) = input.block_mut(current);
        for (i, a) in apartments.iter_mut().enumerate() {
            let title = format!("Daire {} · {} · {:.0} m²", i + 1, a.kind(), a.area);
            egui::CollapsingHeader::new(title).id_salt(("apt", current, i)).default_open(i == 0).show(ui, |ui| {
                egui::Grid::new(("apt_grid", i)).num_columns(2).show(ui, |ui| {
                    ui.label("Brüt alan");
                    ui.add(egui::DragValue::new(&mut a.area).speed(1.0).range(40.0..=250.0).suffix(" m²"));
                    ui.end_row();
                    for (label, v, min, max) in [("Yatak odası", &mut a.bedrooms, 1, 5), ("Banyo", &mut a.bathrooms, 1, 3), ("WC", &mut a.wcs, 0, 2)] {
                        ui.label(label);
                        ui.add(egui::DragValue::new(v).speed(0.05).range(min..=max));
                        ui.end_row();
                    }
                });
                ui.checkbox(&mut a.open_kitchen, "Açık mutfak");
                ui.horizontal(|ui| {
                    ui.checkbox(&mut a.balcony, "Balkon");
                    if a.balcony {
                        ui.add(egui::DragValue::new(&mut a.balcony_count).range(1..=4).suffix(" adet"));
                    }
                });
            });
        }
        if apartments.len() > 1 && ui.button("Tüm daireleri Daire 1 gibi yap").clicked() {
            let first = apartments[0];
            apartments.fill(first);
        }
        if blocks > 1 && ui.button("Tüm blokları bu blok gibi yap").clicked() {
            let (flats, height) = (apartments.clone(), *floors);
            for i in 0..input.block_count() {
                let (a, f) = input.block_mut(i);
                (*a, *f) = (flats.clone(), height);
            }
        }
    }

    fn house_inputs(&mut self, ui: &mut egui::Ui) {
        let input = &mut self.project.input;
        egui::Grid::new("inputs").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            ui.label(if input.only_active_floor { "Kat alanı" } else { "Toplam kapalı alan" });
            ui.add(egui::DragValue::new(&mut input.total_area).speed(1.0).range(30.0..=400.0).suffix(" m²"));
            ui.end_row();
            let count = |ui: &mut egui::Ui, label: &str, v: &mut u32, min: u32, max: u32| {
                ui.label(label);
                ui.add(egui::DragValue::new(v).speed(0.05).range(min..=max));
                ui.end_row();
            };
            if !input.only_active_floor {
                count(ui, "Kat sayısı", &mut input.floors, 1, 3);
            }
            count(ui, "Yatak odası", &mut input.bedrooms, 1, 8);
            count(ui, "Banyo", &mut input.bathrooms, 0, 4);
            count(ui, "WC", &mut input.wcs, 0, 3);
            ui.label("Mutfak");
            egui::ComboBox::from_id_salt("kitchen").selected_text(if input.open_kitchen { "Salonla birleşik" } else { "Ayrı" }).show_ui(ui, |ui| {
                ui.selectable_value(&mut input.open_kitchen, false, "Ayrı");
                ui.selectable_value(&mut input.open_kitchen, true, "Salonla birleşik");
            });
            ui.end_row();
            ui.label("Salon cephesi");
            combo(ui, "side", &mut input.living_side, &Side::ALL, Side::label);
            ui.end_row();
            ui.label("Bahçe cephesi yönü");
            combo(ui, "compass", &mut input.back_faces, &Compass::ALL, Compass::label);
            ui.end_row();
        });
        ui.checkbox(&mut input.large_living, "Geniş salon");
        if input.only_active_floor {
            ui.checkbox(&mut input.add_stair, "Merdiven ekle");
        }
        ui.columns(2, |c| {
            c[0].checkbox(&mut input.study, "Çalışma odası");
            c[0].checkbox(&mut input.laundry, "Çamaşır/teknik");
            c[0].checkbox(&mut input.storage, "Depo");
            c[1].horizontal(|ui| {
                ui.checkbox(&mut input.balcony, "Balkon");
                if input.balcony {
                    ui.add(egui::DragValue::new(&mut input.balcony_count).range(1..=4).suffix(" adet"));
                }
            });
            c[1].checkbox(&mut input.terrace, "Teras");
            c[1].checkbox(&mut input.garage, "Garaj");
        });
        ui.checkbox(&mut input.auto_furnish, "Mobilyaları da yerleştir");

    }

    fn library_item(&mut self, ui: &mut egui::Ui, tool: Tool, text: &str) {
        let selected = self.tool == tool;
        let r = ui.add(egui::Button::new(text).selected(selected).sense(egui::Sense::click_and_drag()));
        r.dnd_set_drag_payload(tool);
        if r.clicked() {
            self.set_tool(tool);
        }
    }

    fn library_tab(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Tıklayıp plana yerleştirin veya sürükleyip bırakın.").small());
        for (title, windows) in [("Kapılar", false), ("Pencereler", true)] {
            egui::CollapsingHeader::new(title).default_open(true).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for k in OpeningKind::ALL.into_iter().filter(|k| k.is_window() == windows) {
                        self.library_item(ui, Tool::Opening(k), k.label());
                    }
                });
            });
        }
        let mut categories: Vec<&str> = Vec::new();
        for k in FurnitureKind::ALL {
            if !categories.contains(&k.category()) {
                categories.push(k.category());
            }
        }
        for c in categories {
            egui::CollapsingHeader::new(c).default_open(c == "Yapı elemanları" || c == "Yatak odası" || c == "Dış çevre").show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for k in FurnitureKind::ALL.into_iter().filter(|k| k.category() == c) {
                        self.library_item(ui, Tool::Furniture(k), k.label());
                    }
                });
            });
        }
        ui.separator();
        if ui.button("Otomatik yerleştir (boş odalar)").clicked() {
            self.auto_furnish(false);
        }
        if ui.button("Bu katı yeniden döşe").clicked() {
            self.auto_furnish(true);
        }
    }

    pub fn assistant_analyze(&mut self) {
        let text = self.assistant_text.trim().to_string();
        if text.is_empty() {
            return;
        }
        self.assistant_log.push((true, text.clone()));
        self.pending_ops = None;
        self.ops_report = None;
        // Önce çizimi doğrudan değiştiren komutlar.
        match ops::parse_command(self.current(), &text) {
            Ok(Some(list)) => {
                let lines: Vec<String> = list.iter().map(Op::describe).collect();
                self.assistant_log.push((false, format!("Çizimde yapılacak:\n• {}", lines.join("\n• "))));
                self.assistant_parsed = None;
                self.offer_ops(list);
                return;
            }
            Err(e) => {
                self.assistant_log.push((false, e));
                self.assistant_parsed = None;
                return;
            }
            Ok(None) => {}
        }
        let parsed = assistant::parse(&text, &self.project.input);
        let mut reply = if parsed.understood.is_empty() {
            "Komutu anlayamadım. Örnek: “140 m² ev, 3 yatak odası, 2 banyo, teras” “salonu 1 m büyüt” veya “salona pencere ekle”.".to_string()
        } else {
            format!("Anladıklarım:\n• {}", parsed.understood.join("\n• "))
        };
        if !parsed.unknown.is_empty() {
            reply.push_str(&format!("\nAnlayamadıklarım: {}", parsed.unknown.join("; ")));
        }
        self.assistant_log.push((false, reply));
        self.assistant_parsed = (!parsed.understood.is_empty()).then_some(parsed);
    }

    pub fn assistant_apply(&mut self, generate: bool) {
        let Some(parsed) = self.assistant_parsed.take() else { return };
        self.commit();
        let only_mirror = parsed.mirror && parsed.understood.len() == 1;
        if only_mirror {
            self.mirror_plan();
            return;
        }
        self.project.input = parsed.input;
        if generate {
            self.generate_plan();
            if parsed.mirror {
                self.mirror_plan();
            }
            let reply = if self.alternatives.is_empty() {
                format!("Plan üretilemedi:\n{}", self.plan_messages.join("\n"))
            } else {
                let errors = self.issues.iter().filter(|i| i.severity == Severity::Error).count();
                let warnings = self.issues.iter().filter(|i| i.severity == Severity::Warning).count();
                format!(
                    "{} alternatif üretildi; en yüksek puanlı uygulandı. Kontrol raporu: {errors} hata, {warnings} uyarı. Diğer seçenekler Plan sekmesinde.",
                    self.alternatives.len()
                )
            };
            self.assistant_log.push((false, reply));
        } else {
            self.left_tab = LeftTab::Plan;
            self.status = "Girdiler aktarıldı; gözden geçirip “Plan oluştur”a basın.".into();
        }
    }

    fn assistant_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.assistant_ai, true, "Yapay zekâ");
            ui.selectable_value(&mut self.assistant_ai, false, "Çevrimdışı komut");
        });
        if self.assistant_ai {
            self.ai_tab(ui);
        } else {
            self.command_tab(ui);
        }
        ui.separator();
        ui.strong("Öneriler");
        let tips = assistant::suggestions(&self.project);
        if tips.is_empty() {
            ui.label("Şu an için ek öneri yok.");
        }
        for t in tips {
            ui.label(format!("• {t}"));
        }
        ui.add_space(6.0);
        ui.label(RichText::new(DISCLAIMER).small().color(Color32::GRAY));
    }

    fn ai_tab(&mut self, ui: &mut egui::Ui) {
        let missing = self.ai.missing();
        let mut save = false;
        egui::CollapsingHeader::new("Bağlantı ayarları").default_open(missing.is_some()).show(ui, |ui| {
            let ai = &mut self.ai;
            egui::ComboBox::from_id_salt("ai_provider").selected_text(ai.provider.label()).show_ui(ui, |ui| {
                for p in Provider::ALL {
                    save |= ui.selectable_value(&mut ai.provider, p, p.label()).changed();
                }
            });
            ui.label(RichText::new(ai.provider.help()).small());
            let provider = ai.provider;
            let c = ai.connection_mut();
            egui::Grid::new("ai_conn").num_columns(2).show(ui, |ui| {
                if provider.needs_key() {
                    ui.label("API anahtarı");
                    save |= ui.add(egui::TextEdit::singleline(&mut c.key).password(true).desired_width(150.0)).lost_focus();
                    ui.end_row();
                }
                ui.label("Model");
                save |= ui.add(egui::TextEdit::singleline(&mut c.model).desired_width(150.0)).lost_focus();
                ui.end_row();
                ui.label("Adres");
                save |= ui.add(egui::TextEdit::singleline(&mut c.url).desired_width(150.0)).lost_focus();
                ui.end_row();
            });
            if provider.needs_key() {
                save |= ui.checkbox(&mut ai.remember_key, "Anahtarı bu bilgisayarda sakla").changed();
                ui.label(RichText::new("Anahtar şifrelenmeden ayar dosyasına yazılır. Ortak bilgisayarda işareti kaldırın.").small());
            }
        });
        if save {
            self.save_ai_settings();
        }
        ui.label(RichText::new("İsteğiniz ve etkin katın dökümü (oda adları, ölçüler, kapı, pencere, mobilya) seçtiğiniz sağlayıcıya gönderilir.").small());
        let r = ui.add(
            egui::TextEdit::multiline(&mut self.ai_text)
                .desired_rows(4)
                .desired_width(f32::INFINITY)
                .hint_text("Salonu 1 metre büyüt, mutfağa pencere ekle… veya: 5 katlı apartman, her katta 4 daire."),
        );
        let submit = r.has_focus() && ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Enter));
        if self.ai_pending.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Yanıt bekleniyor…");
                if ui.button("Vazgeç").clicked() {
                    self.ai_cancel();
                }
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Gönder  (Ctrl+Enter)").clicked() || submit {
                    self.ai_send();
                }
                if ui.button("Planı denetle").on_hover_text("Etkin katı ölçü, kapı ve pencereleriyle inceletir").clicked() {
                    self.ai_review();
                }
            });
        }
        if let Some(m) = self.ai.missing() {
            ui.colored_label(WARN, m);
        }
        if let Some(e) = &self.ai_error {
            ui.colored_label(WARN, format!("⚠ {e}"));
        }
        if let Some(input) = &self.ai_reply {
            let text = ai::summary(input);
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Önerilen program").strong());
                ui.label(text);
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button(RichText::new("✔ Uygula ve planı oluştur").color(ACCENT_TEXT)).clicked() {
                    self.ai_apply(true);
                }
                if ui.button("Yalnız girdilere aktar").clicked() {
                    self.ai_apply(false);
                }
            });
        }
        self.ops_box(ui);
        for (user, text) in self.ai_history.iter().rev().take(10) {
            let text = if *user { text.clone() } else { ai::parse_reply(text, &self.project.input).message };
            bubble(ui, *user, if *user { "Siz" } else { "Yapay zekâ" }, &text);
        }
    }

    /// Onay bekleyen çizim değişiklikleri ve son uygulama sonucu.
    fn ops_box(&mut self, ui: &mut egui::Ui) {
        let many = self.project.floors.len() > 1;
        let mut apply = false;
        let mut cancel = false;
        if let Some(pending) = &mut self.pending_ops {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(format!("Çizim değişiklikleri · {}", floor_name(pending.floor))).strong());
                for (on, op) in &mut pending.items {
                    ui.checkbox(on, op.describe());
                }
                if many {
                    ui.checkbox(&mut pending.all_floors, "Tüm katlarda uygula");
                }
                ui.horizontal_wrapped(|ui| {
                    let any = pending.items.iter().any(|i| i.0);
                    apply = ui.add_enabled(any, egui::Button::new(RichText::new("✔ Çizime uygula").color(ACCENT_TEXT))).clicked();
                    cancel = ui.button("Vazgeç").clicked();
                });
            });
        }
        if apply {
            self.apply_ops();
        }
        if cancel {
            self.pending_ops = None;
        }
        if let Some(report) = &self.ops_report {
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(report);
            });
        }
    }

    fn command_tab(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Türkçe komutla tasarım ve düzenleme. Kural tabanlıdır; internet bağlantısı kullanmaz. Örnek: “salonu 50 cm büyüt”, “mutfağa pencere ekle”, “salonu ikiye böl”.").small());
        let r = ui.add(
            egui::TextEdit::multiline(&mut self.assistant_text)
                .desired_rows(4)
                .desired_width(f32::INFINITY)
                .hint_text("150 m² tek katlı ev oluştur. 3 yatak odası, geniş salon, ayrı mutfak, 2 banyo, 1 WC, çamaşır odası ve teras olsun. Salon bahçeye baksın."),
        );
        let submit = r.has_focus() && ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Enter));
        if ui.button("Komutu çözümle  (Ctrl+Enter)").clicked() || submit {
            self.assistant_analyze();
        }
        if self.assistant_parsed.is_some() {
            ui.horizontal_wrapped(|ui| {
                if ui.button(RichText::new("✔ Kabul et ve planı oluştur").color(ACCENT_TEXT)).clicked() {
                    self.assistant_apply(true);
                }
                if ui.button("Girdilere aktar, ben düzenleyeyim").clicked() {
                    self.assistant_apply(false);
                }
                if ui.button("Vazgeç").clicked() {
                    self.assistant_parsed = None;
                }
            });
        }
        self.ops_box(ui);
        ui.separator();
        for (user, text) in self.assistant_log.iter().rev().take(12) {
            bubble(ui, *user, if *user { "Siz" } else { "Asistan" }, text);
        }
    }

    pub(super) fn right_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.right_tab, RightTab::Properties, "Özellikler");
            ui.selectable_value(&mut self.right_tab, RightTab::Report, "Alanlar");
            ui.selectable_value(&mut self.right_tab, RightTab::Cost, "Maliyet");
            ui.selectable_value(&mut self.right_tab, RightTab::Check, "Kontrol");
        });
        ui.separator();
        // Kat seçimi ve işlemleri.
        ui.horizontal(|ui| {
            ui.label("Kat");
            self.floor_combo(ui, "floor");
            if ui.button("+ Kat").on_hover_text("Alt katın dış duvarlarıyla yeni kat").clicked() {
                self.add_floor();
            }
            ui.menu_button("Kat işlemleri", |ui| {
                let many = self.project.floors.len() > 1;
                let above = self.floor + 1 < self.project.floors.len();
                if ui.button("Bu katı kopyalayıp yeni kat ekle").clicked() {
                    self.duplicate_floor();
                    ui.close();
                }
                if ui.add_enabled(above, egui::Button::new("Üstteki tüm katlara kopyala")).clicked() {
                    self.copy_floor_up();
                    ui.close();
                }
                if ui.button("Katı boşalt").clicked() {
                    self.clear_floor();
                    ui.close();
                }
                if ui.add_enabled(many, egui::Button::new("Katı sil")).clicked() {
                    self.remove_floor();
                    ui.close();
                }
            });
        });
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match self.right_tab {
            RightTab::Properties => self.properties_tab(ui),
            RightTab::Report => self.report_tab(ui),
            RightTab::Cost => self.cost_tab(ui),
            RightTab::Check => self.check_tab(ui),
        });
    }

    fn properties_tab(&mut self, ui: &mut egui::Ui) {
        match self.selection[..] {
            [] => {
                ui.label("Düzenlemek için plandan bir nesne seçin.");
                ui.add_space(8.0);
                ui.strong("Proje ayarları");
                let s = &mut self.project.settings;
                egui::Grid::new("pset").num_columns(2).show(ui, |ui| {
                    ui.label("Çizim ölçeği");
                    egui::ComboBox::from_id_salt("pscale").selected_text(format!("1:{:.0}", s.scale)).show_ui(ui, |ui| {
                        for v in crate::export::SCALES {
                            ui.selectable_value(&mut s.scale, v, format!("1:{v:.0}"));
                        }
                    });
                    ui.end_row();
                    ui.label("Duvar yüksekliği");
                    length(ui, s.unit, &mut s.wall_height, 2200.0, 5000.0);
                    ui.end_row();
                    ui.label("Yeni iç duvar kalınlığı");
                    length(ui, s.unit, &mut s.wall_thickness, 50.0, 600.0);
                    ui.end_row();
                });
            }
            [item] => {
                self.item_properties(ui, item);
                self.shape_ops(ui);
                self.scale_ops(ui);
            }
            _ => {
                ui.label(format!("{} nesne seçili.", self.selection.len()));
                self.shape_ops(ui);
                self.scale_ops(ui);
                ui.label("Sürükleyerek veya @dx;dy girişiyle taşıyın; araç çubuğundan döndürün/kopyalayın.");
                if ui.button("Seçimi sil").clicked() {
                    self.delete_selection();
                }
                ui.separator();
                self.facade_look(ui);
            }
        }
    }

    /// Seçimi merkezi çevresinde büyütür/küçültür.
    pub(super) fn scale_ops(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        ui.strong("Ölçekle (genişlet / küçült)");
        if self.canvas.scale_factor == 0.0 {
            self.canvas.scale_factor = 1.5;
        }
        ui.horizontal(|ui| {
            ui.label("Katsayı ×");
            ui.add(egui::DragValue::new(&mut self.canvas.scale_factor).speed(0.01).range(0.05..=20.0));
            if ui.button("Uygula").on_hover_text("Seçili nesneleri seçimin merkezi çevresinde ölçekler.").clicked() {
                let k = self.canvas.scale_factor;
                self.scale_selection(k);
            }
        });
    }

    /// Seçili şekiller için birleştir/çıkar/kesiştir, köşe, parçala ve kapat işlemleri.
    pub(super) fn shape_ops(&mut self, ui: &mut egui::Ui) {
        use crate::shapeops::{self, BoolKind, Corner};
        let ids: Vec<u64> = self.selection.iter().filter_map(|i| if let Item::Shape(id) = i { Some(*id) } else { None }).collect();
        if ids.is_empty() {
            return;
        }
        let shapes: Vec<_> = self.current().shapes.iter().filter(|s| ids.contains(&s.id)).cloned().collect();
        let closed = shapes.iter().filter(|s| shapeops::shape_polygon(s).is_some()).count();
        let lines = shapes.iter().filter(|s| s.kind == ShapeKind::Line).count();
        let polys = shapes.iter().filter(|s| s.kind == ShapeKind::Polygon).count();
        let unit = self.unit();
        ui.separator();
        ui.strong("Şekil işlemleri");
        ui.label(egui::RichText::new("İlk seçilen şekil asıl şekildir; Çıkar onun üzerinden uygulanır.").small());
        let mut op: Option<BoolKind> = None;
        ui.horizontal_wrapped(|ui| {
            for (k, icon) in [(BoolKind::Union, Icon::MUnion), (BoolKind::Subtract, Icon::MSubtract), (BoolKind::Intersect, Icon::MIntersect)] {
                let tip = match k {
                    BoolKind::Union => "Seçili şekilleri tek şekilde birleştirir.",
                    BoolKind::Subtract => "İlk şekilden diğerlerini çıkarır.",
                    BoolKind::Intersect => "Yalnız ortak alanı bırakır.",
                };
                if icons::button_en(ui, icon, k.label(), "", false, closed >= 2 && closed == shapes.len()).on_hover_text(tip).clicked() {
                    op = Some(k);
                }
            }
        });
        let mut explode = false;
        let mut close = false;
        ui.horizontal_wrapped(|ui| {
            if icons::button_en(ui, Icon::Explode, "Parçala", "", false, polys > 0).on_hover_text("Dikdörtgen/çokgeni ayrı çizgilere böler; sonra Kes aracıyla düzenlenebilir.").clicked() {
                explode = true;
            }
            if icons::button_en(ui, Icon::CloseShape, "Kapat", "", false, lines >= 3).on_hover_text("Uç uca gelen çizgileri kapalı bir çokgene çevirir.").clicked() {
                close = true;
            }
        });
        let mut round: Option<Corner> = None;
        if polys == 1 && shapes.len() == 1 {
            let mut v = unit.from_mm(self.project.settings.corner_size);
            ui.horizontal(|ui| {
                ui.label("Köşe ölçüsü");
                if ui.add(egui::DragValue::new(&mut v).speed(unit.from_mm(10.0)).suffix(format!(" {}", unit.label()))).changed() {
                    self.project.settings.corner_size = unit.to_mm(v).clamp(10.0, 20_000.0);
                }
            });
            let size = self.project.settings.corner_size;
            ui.horizontal_wrapped(|ui| {
                if icons::button(ui, Icon::Fillet, "Tüm köşeleri yuvarlat", "", false).on_hover_text("Bütün köşelere yarıçaplı yay uygular (ölçü kenara sığmazsa küçülür).").clicked() {
                    round = Some(Corner::Fillet(size));
                }
                if icons::button(ui, Icon::Chamfer, "Tüm köşelere pah", "", false).on_hover_text("Bütün köşelere pah kırar.").clicked() {
                    round = Some(Corner::Chamfer(size));
                }
            });
        }
        if let Some(k) = op {
            let mut result = Ok(0);
            self.edit_geometry(|f, id| result = shapeops::boolean(f, &ids, k, id));
            self.selection.clear();
            self.status = match result {
                Ok(n) => format!("{}: {n} şekil oluştu.", k.label()),
                Err(e) => e,
            };
        }
        if explode {
            let mut result = Ok(0);
            self.edit_geometry(|f, id| result = shapeops::explode(f, &ids, id));
            self.selection.clear();
            self.status = match result {
                Ok(n) => format!("{n} çizgiye ayrıldı."),
                Err(e) => e,
            };
        }
        if close {
            let mut result = Ok(());
            self.edit_geometry(|f, id| result = shapeops::close_lines(f, &ids, id));
            self.selection.clear();
            self.status = result.map_or_else(|e| e, |()| "Kapalı şekil oluşturuldu.".into());
        }
        if let (Some(mode), Some(id)) = (round, ids.first().copied()) {
            let mut result = Ok(());
            self.edit_geometry(|f, _| result = shapeops::polygon_corner(f, id, None, 0.0, mode));
            self.status = result.map_or_else(|e| e, |()| "Köşeler işlendi.".into());
        }
    }

    fn item_properties(&mut self, ui: &mut egui::Ui, item: Item) {
        let unit = self.unit();
        let mut delete = false;
        match item {
            Item::Wall(id) => {
                let Some(mut w) = self.current().wall(id).cloned() else { return };
                ui.heading("Duvar");
                let mut len = w.length();
                let mut new_len = false;
                let mut changed = false;
                egui::Grid::new("wall").num_columns(2).show(ui, |ui| {
                    ui.label("Boy");
                    new_len = length(ui, unit, &mut len, 100.0, 100_000.0);
                    ui.end_row();
                    ui.label("Kalınlık");
                    changed |= length(ui, unit, &mut w.thickness, 50.0, 600.0);
                    ui.end_row();
                    ui.label("Tür");
                    changed |= combo(ui, "wk", &mut w.kind, &WallKind::ALL, WallKind::label);
                    ui.end_row();
                });
                let mut bend = false;
                let mut sagitta = w.sagitta();
                let chord = w.a.dist(w.b).max(1.0);
                ui.horizontal(|ui| {
                    ui.label("Kavis (ok yüksekliği)");
                    bend = length(ui, unit, &mut sagitta, -2.0 * chord, 2.0 * chord);
                });
                if let Some(r) = w.radius() {
                    ui.label(format!("Yarıçap: {}", unit.format(r)));
                }
                ui.horizontal(|ui| {
                    if w.is_curved() {
                        if ui.button("Düz yap").clicked() {
                            (sagitta, bend) = (0.0, true);
                        }
                        if ui.button("Yayı ters çevir").clicked() {
                            (sagitta, bend) = (-sagitta, true);
                        }
                    } else if ui.button("Yuvarlat").clicked() {
                        (sagitta, bend) = (chord / 4.0, true);
                    }
                });
                if bend {
                    let before = self.current().clone();
                    if let Some(x) = self.current_mut().walls.iter_mut().find(|x| x.id == id) {
                        x.bulge = (2.0 * sagitta / chord).clamp(-MAX_BULGE, MAX_BULGE);
                    }
                    self.keep_openings_after(&before);
                    let floor = self.floor;
                    edit::sync_rooms(&mut self.project, floor, &before);
                }
                if changed {
                    if let Some(x) = self.current_mut().walls.iter_mut().find(|x| x.id == id) {
                        x.thickness = w.thickness;
                        x.kind = w.kind;
                    }
                }
                if new_len {
                    let before = self.current().clone();
                    edit::set_wall_length(self.current_mut(), id, len);
                    let floor = self.floor;
                    edit::sync_rooms(&mut self.project, floor, &before);
                }
                delete = ui.button("Duvarı sil").clicked();
                self.wall_looks(ui, id);
            }
            Item::Opening(id) => {
                let Some(mut o) = self.current().openings.iter().find(|o| o.id == id).cloned() else { return };
                ui.heading(o.kind.label());
                let mut changed = false;
                egui::Grid::new("opening").num_columns(2).show(ui, |ui| {
                    ui.label("Tür");
                    let mut kind = o.kind;
                    if combo(ui, "ok", &mut kind, &OpeningKind::ALL, OpeningKind::label) {
                        (o.width, o.height, o.sill) = kind.defaults();
                        o.kind = kind;
                        changed = true;
                    }
                    ui.end_row();
                    for (label, v, min, max) in [
                        ("Genişlik", &mut o.width, 300.0, 6000.0),
                        ("Yükseklik", &mut o.height, 300.0, 4000.0),
                        ("Denizlik", &mut o.sill, 0.0, 2500.0),
                        ("Duvar başından", &mut o.offset, 0.0, 100_000.0),
                    ] {
                        ui.label(label);
                        changed |= length(ui, unit, v, min, max);
                        ui.end_row();
                    }
                });
                if o.kind.swings() {
                    ui.horizontal(|ui| {
                        if ui.button("Menteşe tarafını değiştir").clicked() {
                            o.flip_hinge = !o.flip_hinge;
                            changed = true;
                        }
                    });
                }
                if (o.kind.swings() || o.kind == OpeningKind::SlidingDoor)
                    && ui.button("Açılma yönünü değiştir").clicked() {
                        o.flip_swing = !o.flip_swing;
                        changed = true;
                    }
                if changed {
                    if let Some(x) = self.current_mut().openings.iter_mut().find(|x| x.id == id) {
                        *x = o.clone();
                    }
                }
                let floor = self.current();
                if let Some(e) = floor.wall(o.wall).and_then(|w| placement_error(&o, w, &floor.walls, &floor.openings)) {
                    ui.colored_label(Color32::RED, format!("⚠ {e}"));
                }
                delete = ui.button("Açıklığı sil").clicked();
            }
            Item::Furniture(id) => {
                let Some(f) = self.current_mut().furniture.iter_mut().find(|f| f.id == id) else { return };
                ui.heading(f.kind.label());
                let beam = f.kind == FurnitureKind::Beam;
                egui::Grid::new("furn").num_columns(2).show(ui, |ui| {
                    ui.label(if beam { "Boy" } else { "Genişlik" });
                    length(ui, unit, &mut f.w, 50.0, 20_000.0);
                    ui.end_row();
                    ui.label(if beam { "Kiriş genişliği" } else { "Derinlik" });
                    length(ui, unit, &mut f.d, 50.0, 20_000.0);
                    ui.end_row();
                    ui.label(if beam { "Kiriş derinliği" } else { "Yükseklik" });
                    length(ui, unit, &mut f.h, 20.0, 5000.0);
                    ui.end_row();
                    if f.kind.is_mep() {
                        ui.label("Zeminden yükseklik");
                        length(ui, unit, &mut f.z, 0.0, 6000.0);
                        ui.end_row();
                    }
                    ui.label("Açı");
                    ui.add(egui::DragValue::new(&mut f.rot).speed(1.0).suffix("°"));
                    ui.end_row();
                    ui.label("X");
                    length(ui, unit, &mut f.pos.x, -500_000.0, 500_000.0);
                    ui.end_row();
                    ui.label("Y");
                    let mut y = -f.pos.y;
                    if length(ui, unit, &mut y, -500_000.0, 500_000.0) {
                        f.pos.y = -y;
                    }
                    ui.end_row();
                });
                ui.horizontal(|ui| {
                    if ui.button("Ölçek −10%").clicked() {
                        f.w *= 0.9;
                        f.d *= 0.9;
                    }
                    if ui.button("Ölçek +10%").clicked() {
                        f.w *= 1.1;
                        f.d *= 1.1;
                    }
                });
                delete = ui.button("Nesneyi sil").clicked();
            }
            Item::Room(id) => {
                let Some((net, around)) = self.current().room_views().iter().find(|v| v.room.is_some_and(|r| r.id == id)).map(|v| (v.area(), perimeter(&v.face.net))) else {
                    return;
                };
                let Some(r) = self.current_mut().rooms.iter_mut().find(|r| r.id == id) else { return };
                ui.heading("Oda");
                egui::Grid::new("room").num_columns(2).show(ui, |ui| {
                    ui.label("Ad");
                    ui.text_edit_singleline(&mut r.name);
                    ui.end_row();
                    ui.label("Daire no");
                    ui.add(egui::DragValue::new(&mut r.unit).speed(0.05).range(0..=MAX_APARTMENTS as u32)).on_hover_text("0: ortak alan");
                    ui.end_row();
                    ui.label("İşlev");
                    let mut kind = r.kind;
                    if combo(ui, "rk", &mut kind, &RoomKind::ALL, RoomKind::label) {
                        r.kind = kind;
                        r.floor_material = kind.floor();
                        r.floor_look = None;
                    }
                    ui.end_row();
                    ui.label("Zemin kaplaması");
                    if combo(ui, "fm", &mut r.floor_material, &FloorMaterial::ALL, FloorMaterial::label) {
                        r.floor_look = None;
                    }
                    ui.end_row();
                    ui.label("Duvar kaplaması");
                    if combo(ui, "wf", &mut r.wall_finish, &WallFinish::ALL, WallFinish::label) {
                        r.wall_look = None;
                    }
                    ui.end_row();
                    ui.label("Net alan");
                    ui.strong(format!("{:.2} m²", net / 1e6));
                    ui.end_row();
                    ui.label("Çevre");
                    ui.label(unit.format(around));
                    ui.end_row();
                });
                self.room_looks(ui, id);
            }
            Item::Shape(id) => {
                let Some(s) = self.current_mut().shapes.iter_mut().find(|s| s.id == id) else { return };
                match s.kind {
                    ShapeKind::Line => {
                        ui.heading("Çizgi");
                        let mut len = s.points[0].dist(s.points[1]);
                        ui.horizontal(|ui| {
                            ui.label("Boy (uzat/kısalt)");
                            if length(ui, unit, &mut len, 1.0, 500_000.0) {
                                crate::shapeedit::set_line_length(s, len);
                            }
                        });
                        let mut ang = crate::shapeedit::line_angle(s);
                        ui.horizontal(|ui| {
                            ui.label("Açı");
                            if ui.add(egui::DragValue::new(&mut ang).speed(1.0).suffix("°")).changed() {
                                crate::shapeedit::set_line_angle(s, ang);
                            }
                        });
                        ui.label(egui::RichText::new("Uç tutamağını sürükleyerek de uzatabilirsiniz; ortadaki tutamak çizgiyi taşır.").small());
                    }
                    ShapeKind::Circle => {
                        ui.heading("Çember");
                        let mut r = s.points[0].dist(s.points[1]);
                        ui.horizontal(|ui| {
                            ui.label("Yarıçap");
                            if length(ui, unit, &mut r, 1.0, 500_000.0) {
                                crate::shapeedit::set_circle_radius(s, r);
                            }
                        });
                    }
                    ShapeKind::Polygon => {
                        if let Some((mut w, mut h)) = crate::shapeedit::rect_size(s) {
                            ui.heading("Dikdörtgen");
                            let mut changed = false;
                            ui.horizontal(|ui| {
                                ui.label("Genişlik");
                                changed |= length(ui, unit, &mut w, 1.0, 500_000.0);
                            });
                            ui.horizontal(|ui| {
                                ui.label("Yükseklik");
                                changed |= length(ui, unit, &mut h, 1.0, 500_000.0);
                            });
                            if changed {
                                crate::shapeedit::set_rect_size(s, w, h);
                            }
                            ui.label(egui::RichText::new("Köşe tutamağı iki yönde, kenar tutamağı tek yönde genişletir.").small());
                        } else {
                            ui.heading("Çokgen");
                            ui.label(egui::RichText::new("Köşe tutamağı köşeyi, kenar tutamağı kenarı taşır.").small());
                        }
                        ui.label(format!("Alan: {:.2} m²", area(&s.points) / 1e6));
                        ui.label(format!("Çevre: {}", unit.format(perimeter(&s.points))));
                    }
                }
                delete = ui.button("Çizimi sil").clicked();
            }
            Item::Dim(id) => {
                let Some(d) = self.current_mut().dims.iter_mut().find(|d| d.id == id) else { return };
                ui.heading("Ölçü");
                if let Some(c) = d.c {
                    ui.label(format!("Açı: {}°", crate::export::fmt_deg(crate::export::drawing::angle_between(c, d.a, d.b))));
                } else {
                    ui.label(format!("Değer: {}", unit.format(d.a.dist(d.b))));
                }
                ui.horizontal(|ui| {
                    ui.label(if d.c.is_some() { "Yay yarıçapı" } else { "Çizgi uzaklığı" });
                    length(ui, unit, &mut d.offset, -20_000.0, 20_000.0);
                });
                delete = ui.button("Ölçüyü sil").clicked();
            }
        }
        if delete {
            self.delete_selection();
        }
    }

    fn report_tab(&mut self, ui: &mut egui::Ui) {
        let t = takeoff(&self.project, &self.project.cost);
        ui.label(format!("Net kapalı alan: {:.1} m²", t.net_area));
        ui.label(format!("Brüt kapalı alan: {:.1} m²", t.gross_area));
        let house = self.project.input.mode == PlanMode::House;
        if house {
            ui.label(format!("Girdi hedefi: {:.0} m²", self.project.input.total_area));
        }
        if house && t.gross_area > self.project.input.total_area * 1.05 {
            ui.colored_label(WARN, "⚠ Çizilen brüt alan, proje girdisindeki alanı aşıyor.");
        }
        for (fi, floor) in self.project.floors.iter().enumerate() {
            let mut units = std::collections::BTreeMap::<(u32, u32), (f64, u32)>::new();
            for v in floor.room_views() {
                if let Some(r) = v.room.filter(|r| r.unit > 0) {
                    let e = units.entry((r.block, r.unit)).or_default();
                    if !r.kind.outdoor() {
                        e.0 += v.area() / 1e6;
                    }
                    e.1 += u32::from(matches!(r.kind, RoomKind::Bedroom | RoomKind::MasterBedroom));
                }
            }
            if !units.is_empty() {
                ui.add_space(6.0);
                ui.strong(format!("{} daireleri (net)", floor_name(fi)));
                for ((block, unit), (area, beds)) in units {
                    let block = if block > 0 { format!("{} blok · ", block_letter(block)) } else { String::new() };
                    ui.label(format!("{block}Daire {unit} · {beds}+1 · {area:.1} m²"));
                }
            }
        }
        let mut pick = None;
        for (fi, floor) in self.project.floors.iter().enumerate() {
            ui.add_space(6.0);
            ui.strong(floor_name(fi));
            egui::Grid::new(("rooms", fi)).striped(true).num_columns(3).show(ui, |ui| {
                for v in floor.room_views() {
                    if ui.link(v.name()).clicked() {
                        pick = v.room.map(|r| (fi, r.id));
                    }
                    ui.label(format!("{:.2} m²", v.area() / 1e6));
                    ui.label(v.room.map_or("—", |r| r.floor_material.label()));
                    ui.end_row();
                }
            });
        }
        if let Some((floor, id)) = pick {
            self.floor = floor;
            self.selection = vec![Item::Room(id)];
            self.right_tab = RightTab::Properties;
        }
        ui.add_space(6.0);
        ui.strong("Kapı ve pencere listesi");
        egui::Grid::new("openings").striped(true).num_columns(3).show(ui, |ui| {
            for o in &t.openings {
                ui.label(&o.code);
                ui.label(o.kind.label());
                ui.label(format!("{:.0}×{:.0} cm", o.width / 10.0, o.height / 10.0));
                ui.end_row();
            }
        });
    }

    fn cost_tab(&mut self, ui: &mut egui::Ui) {
        ui.colored_label(WARN, PRICE_NOTE);
        let c = &mut self.project.cost;
        egui::Grid::new("cparams").num_columns(2).show(ui, |ui| {
            for (label, v, max, suffix) in [
                ("Fire oranı", &mut c.waste_pct, 50.0, " %"),
                ("KDV", &mut c.vat_pct, 40.0, " %"),
                ("Beklenmeyen gider", &mut c.contingency_pct, 50.0, " %"),
                ("Döşeme kalınlığı", &mut c.slab_thickness, 400.0, " mm"),
                ("Temel kalınlığı", &mut c.foundation_thickness, 1500.0, " mm"),
                ("Donatı", &mut c.rebar_kg_m3, 250.0, " kg/m³"),
            ] {
                ui.label(label);
                ui.add(egui::DragValue::new(v).range(0.0..=max).suffix(suffix));
                ui.end_row();
            }
        });
        let t = takeoff(&self.project, &self.project.cost);
        let report = compute(&t, &self.project.cost);
        ui.separator();
        let mut category = "";
        let mut price_change = None;
        for line in &report.lines {
            if line.category != category {
                category = line.category;
                ui.add_space(4.0);
                ui.strong(category);
            }
            if line.key.is_empty() {
                continue;
            }
            ui.label(format!("{} — {:.1} {}", line.name, line.qty, line.unit));
            ui.horizontal(|ui| {
                let mut price = line.price;
                if ui.add(egui::DragValue::new(&mut price).speed(5.0).range(0.0..=10_000_000.0).suffix(" TL")).changed() {
                    price_change = Some((line.key.clone(), price));
                }
                ui.label(format!("→ {} TL", money(line.total)));
            });
        }
        if let Some((k, v)) = price_change {
            self.project.cost.prices.insert(k, v);
        }
        ui.add_space(6.0);
        ui.strong("Ek kalemler");
        let mut remove = None;
        for (i, e) in self.project.cost.extras.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut e.name).desired_width(120.0));
                if ui.button("✕").clicked() {
                    remove = Some(i);
                }
            });
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut e.qty).range(0.0..=1e6));
                ui.add(egui::TextEdit::singleline(&mut e.unit).desired_width(40.0));
                ui.add(egui::DragValue::new(&mut e.price).speed(10.0).range(0.0..=1e9).suffix(" TL"));
            });
        }
        if let Some(i) = remove {
            self.project.cost.extras.remove(i);
        }
        if ui.button("+ İşçilik / malzeme kalemi ekle").clicked() {
            self.project.cost.extras.push(ExtraItem { name: "Yeni kalem".into(), unit: "adet".into(), qty: 1.0, price: 0.0 });
        }
        ui.separator();
        egui::Grid::new("totals").num_columns(2).show(ui, |ui| {
            for (label, v) in [("Ara toplam", report.subtotal), ("Beklenmeyen", report.contingency), ("KDV", report.vat)] {
                ui.label(label);
                ui.label(format!("{} TL", money(v)));
                ui.end_row();
            }
            ui.strong("Yaklaşık toplam");
            ui.strong(format!("{} TL", money(report.total)));
            ui.end_row();
        });
        ui.collapsing("Varsayımlar", |ui| {
            for a in &t.assumptions {
                ui.label(format!("• {a}"));
            }
        });
        ui.horizontal(|ui| {
            for (text, kind) in [("CSV dışa aktar…", ExportKind::Csv), ("PDF rapor…", ExportKind::Pdf)] {
                if ui.button(text).clicked() {
                    let opt = self.sheet_options();
                    self.export_dialog(kind, &opt);
                }
            }
        });
    }

    fn check_tab(&mut self, ui: &mut egui::Ui) {
        if self.issues.is_empty() {
            ui.colored_label(ACCENT_TEXT, "✔ Geometrik ve işlevsel kontrollerde sorun bulunmadı.");
        }
        let mut jump = None;
        for i in &self.issues {
            let color = match i.severity {
                Severity::Error => Color32::from_rgb(218, 66, 56),
                Severity::Warning => WARN,
                Severity::Info => Color32::from_rgb(82, 136, 200),
            };
            let text = RichText::new(format!("{} · {} — {}", i.severity.label(), floor_name(i.floor), i.message)).color(color);
            if ui.add(egui::Label::new(text).sense(egui::Sense::click())).clicked() {
                jump = Some((i.floor, i.pos));
            }
        }
        if let Some((floor, pos)) = jump {
            self.floor = floor;
            self.view = super::View::Plan;
            if let Some(p) = pos {
                self.camera.center = p;
                self.camera.zoom = self.camera.zoom.max(0.09);
                if let Some(item) = edit::hit_test(self.current(), p, 100.0) {
                    self.selection = vec![item];
                }
            }
        }
        ui.separator();
        for v in self.current().room_views() {
            if v.room.is_none() && ui.button(format!("Adsız alana etiket ekle ({:.1} m²)", v.area() / 1e6)).clicked() {
                let seed = label_point(&v.face.net);
                let id = self.project.new_id();
                self.current_mut().rooms.push(crate::project::Room::new(id, "Yeni oda", RoomKind::Other, seed));
                break;
            }
        }
        ui.label(RichText::new(DISCLAIMER).small().color(Color32::GRAY));
    }
}
