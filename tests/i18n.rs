//! İngilizce arayüz: çevrilmemiş metinleri tarar (Yayıncı: Emrullah ALKAÇ).

use eframe::egui;
use egui_kittest::Harness;
use ev_plani_rust::i18n::{self, Lang};
use ev_plani_rust::doors_windows::OpeningKind;
use ev_plani_rust::ui::{setup_style, EvApp, LeftTab, RightTab, Tool, View};

#[test]
fn ingilizce_arayuz_taramasi() {
    std::env::set_var("EV_I18N_LOG", "1");
    let mut styled = false;
    let mut h = Harness::builder().with_size(egui::vec2(1360.0, 850.0)).build_state(
        move |ctx, app: &mut EvApp| {
            if !styled {
                setup_style(ctx);
                styled = true;
            }
            app.show(ctx);
        },
        EvApp::default(),
    );
    h.run_steps(3);
    i18n::set_lang(Lang::En);
    h.state_mut().generate_plan();
    h.run_steps(4);
    for view in [View::Plan, View::Model, View::Modeler] {
        h.state_mut().view = view;
        for lt in [LeftTab::Plan, LeftTab::Library, LeftTab::Assistant] {
            h.state_mut().left_tab = lt;
            for rt in [RightTab::Properties, RightTab::Report, RightTab::Cost, RightTab::Check] {
                h.state_mut().right_tab = rt;
                h.run_steps(3);
            }
        }
    }
    h.state_mut().view = View::Modeler;
    h.state_mut().modeler.key_editor.open = true;
    h.run_steps(4);
    h.state_mut().modeler.key_editor.open = false;
    h.state_mut().view = View::Plan;
    h.state_mut().show_about = true;
    h.run_steps(3);
    h.state_mut().show_about = false;
    h.state_mut().show_info = true;
    h.run_steps(3);
    h.state_mut().show_info = false;
    for tool in [Tool::Wall, Tool::ArcWall, Tool::Rectangle, Tool::Circle, Tool::Polygon, Tool::Dimension, Tool::Column, Tool::Beam, Tool::Fillet, Tool::Chamfer, Tool::Corner, Tool::Trim, Tool::Opening(OpeningKind::SingleDoor), Tool::Opening(OpeningKind::Window), Tool::Select] {
        h.state_mut().tool = tool;
        h.run_steps(3);
    }
    let misses = i18n::take_misses();
    for m in &misses {
        println!("MISS\t{}", m.replace('\n', "\\n"));
    }
    // Görünür metinlerin büyük kısmı çevrilmiş olmalı.
    assert!(misses.len() < 400, "çok fazla çevrilmemiş metin: {}", misses.len());
    i18n::set_lang(Lang::Tr);
}

#[test]
fn ingilizce_svg_disa_aktarma_cevrilir() {
    use ev_plani_rust::export::{self, SheetOptions};
    let mut app = EvApp::default();
    app.generate_plan();
    let opt = SheetOptions::from_project(&app.project);
    let dir = std::env::temp_dir().join("ev_i18n_test");
    let _ = std::fs::create_dir_all(&dir);
    i18n::set_lang(Lang::En);
    let path = dir.join("plan_en.svg");
    export::export_svg(&app.project, 0, &opt, &path).unwrap();
    let svg = std::fs::read_to_string(&path).unwrap();
    i18n::set_lang(Lang::Tr);
    assert!(svg.contains("Living room"), "oda adları İngilizce olmalı");
    assert!(svg.contains("Floor plan"), "başlık İngilizce olmalı");
    assert!(!svg.contains(">Salon<"));
}

#[test]
fn kucuk_olcekte_yazilar_odaya_sigdirilir() {
    use ev_plani_rust::export::{self, SheetOptions};
    let mut app = EvApp::default();
    app.generate_plan();
    let dir = std::env::temp_dir().join("ev_scale_test");
    let _ = std::fs::create_dir_all(&dir);
    let sizes = |scale: f64| -> Vec<f64> {
        let mut opt = SheetOptions::from_project(&app.project);
        opt.scale = scale;
        let path = dir.join(format!("p{}.svg", scale));
        export::export_svg(&app.project, 0, &opt, &path).unwrap();
        let svg = std::fs::read_to_string(&path).unwrap();
        svg.split("font-size=\"").skip(1).filter_map(|s| s.split('"').next()?.parse().ok()).collect()
    };
    let big = sizes(100.0);
    let small = sizes(1000.0);
    let n28 = |v: &Vec<f64>| v.iter().filter(|s| (**s - 2.8).abs() < 1e-6).count();
    assert!(n28(&big) > n28(&small), "küçük ölçekte oda adları sığdırılmalı/atılmalı");
    assert!(small.len() < big.len(), "okunmayacak yazılar atılmalı");
}
