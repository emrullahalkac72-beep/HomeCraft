//! Sağ tık (bağlam) menüleri: her modülün bütün işlevleri imleç yanında açılır.

use super::icons::{self, Icon};
use eframe::egui;
use super::{menu_item, EvApp, RightTab, Tool, View};
use crate::doors_windows::OpeningKind;
use crate::edit::Item;
use crate::furniture::FurnitureKind;

impl EvApp {
    /// 2B Plan: düzenleme, bütün çizim araçları, kapı/pencere, mobilya ve dış çevre, şekil işlemleri, dosya ve görünüm.
    pub(super) fn plan_context_menu(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(210.0);
        let n = self.selection.len();
        if n > 0 {
            ui.label(egui::RichText::new(format!("{} öğe seçili", n)).strong());
            ui.separator();
        }
        if menu_item(ui, Icon::Undo, "Geri al", "Ctrl+Z") {
            self.undo();
        }
        if menu_item(ui, Icon::Redo, "Yinele", "Ctrl+Y") {
            self.redo();
        }
        ui.separator();
        ui.add_enabled_ui(n > 0, |ui| {
            if menu_item(ui, Icon::Duplicate, "Kopyala", "Ctrl+C") {
                self.canvas.clipboard = self.selection.clone();
                self.status = "Seçim kopyalandı (Ctrl+V ile yapıştırın).".into();
            }
            if menu_item(ui, Icon::Duplicate, "Çoğalt", "Ctrl+D") {
                self.duplicate_selection();
            }
            if menu_item(ui, Icon::Rotate, "Döndür 90°", "R") {
                self.rotate_selection(90.0);
            }
            if menu_item(ui, Icon::Rotate, "Döndür -90°", "Shift+R") {
                self.rotate_selection(-90.0);
            }
            if menu_item(ui, Icon::Delete, "Sil", "Del") {
                self.delete_selection();
            }
        });
        ui.add_enabled_ui(!self.canvas.clipboard.is_empty(), |ui| {
            if menu_item(ui, Icon::Duplicate, "Yapıştır", "Ctrl+V") {
                self.selection = self.canvas.clipboard.clone();
                self.duplicate_selection();
            }
        });
        if menu_item(ui, Icon::SelectAll, "Tümünü seç", "Ctrl+A") {
            self.select_all();
        }
        ui.add_enabled_ui(n > 0, |ui| {
            if menu_item(ui, Icon::Select, "Seçimi kaldır", "Esc") {
                self.selection.clear();
            }
        });
        ui.separator();
        icons::submenu(ui, Icon::Wall, "Çizim araçları", |ui| {
            for (tool, key) in [
                (Tool::Select, "V"),
                (Tool::Pan, "H"),
                (Tool::Wall, "W"),
                (Tool::ArcWall, "Y"),
                (Tool::CircleWall, "O"),
                (Tool::Line, "L"),
                (Tool::Rectangle, "D"),
                (Tool::Square, "K"),
                (Tool::Circle, "C"),
                (Tool::Polygon, "P"),
                (Tool::Dimension, "M"),
                (Tool::Angle, "G"),
                (Tool::Trim, "T"),
                (Tool::Extend, "E"),
                (Tool::Fillet, "J"),
                (Tool::Chamfer, "N"),
                (Tool::Corner, "I"),
                (Tool::Column, "U"),
                (Tool::Beam, "B"),
            ] {
                if menu_item(ui, Icon::of(tool), &tool.label(), key) {
                    self.set_tool(tool);
                }
            }
        });
        icons::submenu(ui, Icon::Rectangle, "Kapı ve pencere", |ui| {
            for windows in [false, true] {
                for k in OpeningKind::ALL.into_iter().filter(|k| k.is_window() == windows) {
                    if menu_item(ui, Icon::Select, k.label(), "") {
                        self.set_tool(Tool::Opening(k));
                    }
                }
                if !windows {
                    ui.separator();
                }
            }
        });
        icons::submenu(ui, Icon::Square, "Mobilya ve dış çevre", |ui| {
            let mut categories: Vec<&str> = Vec::new();
            for k in FurnitureKind::ALL {
                if !categories.contains(&k.category()) {
                    categories.push(k.category());
                }
            }
            for c in categories {
                ui.menu_button(c, |ui| {
                    for k in FurnitureKind::ALL.into_iter().filter(|k| k.category() == c) {
                        if menu_item(ui, Icon::Select, k.label(), "") {
                            self.set_tool(Tool::Furniture(k));
                        }
                    }
                });
            }
            ui.separator();
            if menu_item(ui, Icon::Square, "Otomatik yerleştir (boş odalar)", "") {
                self.auto_furnish(false);
            }
            if menu_item(ui, Icon::Delete, "Otomatik mobilyayı temizle", "") {
                self.auto_furnish(true);
            }
        });
        let has_shapes = self.selection.iter().any(|i| matches!(i, Item::Shape(_)));
        if has_shapes {
            icons::submenu(ui, Icon::MUnion, "Şekil işlemleri", |ui| {
                ui.set_min_width(260.0);
                self.shape_ops(ui);
            });
        }
        icons::submenu(ui, Icon::Plan, "Plan işlemleri", |ui| {
            if menu_item(ui, Icon::Mirror, "Planı aynala", "") {
                self.mirror_plan();
            }
            if menu_item(ui, Icon::Duplicate, "Katı çoğalt", "") {
                self.duplicate_floor();
            }
            if menu_item(ui, Icon::Print, "Yazdırma önizlemesi…", "") {
                self.open_preview();
            }
        });
        icons::submenu(ui, Icon::Info, "Paneller", |ui| {
            for (tab, text) in [(RightTab::Properties, "Özellikler"), (RightTab::Report, "Rapor"), (RightTab::Cost, "Metraj ve maliyet"), (RightTab::Check, "Denetim")] {
                if menu_item(ui, Icon::Info, text, "") {
                    self.right_tab = tab;
                }
            }
        });
        ui.separator();
        ui.menu_button("Dosya", |ui| self.file_menu(ui));
        ui.menu_button("Düzen", |ui| self.edit_menu(ui));
        ui.menu_button("Görünüm", |ui| self.view_menu(ui));
    }

    /// Sağ tıkta, altındaki öğe seçili değilse onu seçer.
    pub(super) fn context_select(&mut self, hit: Option<Item>) {
        if let Some(item) = hit {
            if !self.selection.contains(&item) {
                self.selection = vec![item];
                self.right_tab = RightTab::Properties;
            }
        }
    }

    /// Görünümler arası geçiş (her menünün sonunda).
    pub(super) fn module_switch_menu(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        for (view, icon, text, key) in [(View::Plan, Icon::Plan, "2B plana geç", "2"), (View::Model, Icon::Model, "3B modele geç", "3"), (View::Modeler, Icon::Model, "3B modellemeye geç", "4")] {
            if self.view != view && menu_item(ui, icon, text, key) {
                self.view = view;
            }
        }
        if menu_item(ui, Icon::Fit, "Ekrana sığdır", "F") {
            self.camera.fit_requested = true;
            self.view3d.refit();
            self.modeler.refit();
        }
        ui.menu_button("Dosya", |ui| self.file_menu(ui));
    }
}
