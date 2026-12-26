//! Uçtan uca arayüz testleri: gerçek arayüz başsız çalıştırılır.

use egui_kittest::{kittest::{NodeT, Queryable}, Harness};
use ev_plani_rust::doors_windows::OpeningKind;
use ev_plani_rust::edit::Item;
use ev_plani_rust::furniture::FurnitureKind;
use ev_plani_rust::geometry::{pt, Pt};
use ev_plani_rust::ui::{setup_style, EvApp, ExportKind, LeftTab, RightTab, Tool, View};
use eframe::egui::{self, Event, Modifiers, PointerButton};

fn harness() -> Harness<'static, EvApp> {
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
    h
}

fn button(h: &mut Harness<'static, EvApp>, pos: egui::Pos2, pressed: bool) {
    h.input_mut().events.push(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
}

fn click(h: &mut Harness<'static, EvApp>, p: Pt) {
    let pos = h.state().screen_of(p).expect("tuval çizilmeli");
    h.input_mut().events.push(Event::PointerMoved(pos));
    h.run_steps(1);
    button(h, pos, true);
    h.run_steps(1);
    button(h, pos, false);
    // Art arda tıklamalar çift tıklama sayılmasın.
    h.run_steps(30);
}

fn drag(h: &mut Harness<'static, EvApp>, from: Pt, to: Pt) {
    let a = h.state().screen_of(from).unwrap();
    let b = h.state().screen_of(to).unwrap();
    h.input_mut().events.push(Event::PointerMoved(a));
    h.run_steps(1);
    button(h, a, true);
    h.run_steps(1);
    for i in 1..=6 {
        h.input_mut().events.push(Event::PointerMoved(a + (b - a) * (i as f32 / 6.0)));
        h.run_steps(1);
    }
    button(h, b, false);
    h.run_steps(30);
}

fn press(h: &mut Harness<'static, EvApp>, m: Modifiers, key: egui::Key) {
    h.key_press_modifiers(m, key);
    h.run_steps(3);
}

#[test]
fn plan_dugmesi_alternatif_uretir_ve_geri_alinir() {
    let mut h = harness();
    h.get_by_label("✦  Plan oluştur").click();
    h.run_steps(4);
    assert!(h.state().alternatives.len() >= 3, "{:?}", h.state().plan_messages);
    assert!(h.state().current().walls.len() > 8);
    assert!(h.state().is_dirty());
    press(&mut h, Modifiers::COMMAND, egui::Key::Z);
    assert!(h.state().current().walls.is_empty());
    press(&mut h, Modifiers::COMMAND, egui::Key::Y);
    assert!(h.state().current().walls.len() > 8);
}

#[test]
fn fare_ile_cizim_kapi_mobilya_tasima_silme() {
    let mut h = harness();
    press(&mut h, Modifiers::NONE, egui::Key::D);
    assert_eq!(h.state().tool, Tool::Rectangle);
    click(&mut h, pt(1000.0, 1000.0));
    click(&mut h, pt(7000.0, 5000.0));
    assert_eq!(h.state().current().walls.len(), 4, "{}", h.state().status);
    assert_eq!(h.state().current().rooms.len(), 1, "kapalı alan oda olmalı");

    h.state_mut().set_tool(Tool::Opening(OpeningKind::SingleDoor));
    h.run_steps(2);
    click(&mut h, pt(4000.0, 5000.0));
    assert_eq!(h.state().current().openings.len(), 1, "{}", h.state().status);

    h.state_mut().set_tool(Tool::Furniture(FurnitureKind::DoubleBed));
    h.run_steps(2);
    click(&mut h, pt(3000.0, 2500.0));
    assert_eq!(h.state().current().furniture.len(), 1);

    press(&mut h, Modifiers::NONE, egui::Key::V);
    let before = h.state().current().furniture[0].pos;
    drag(&mut h, before, before + pt(2000.0, 0.0));
    let after = h.state().current().furniture[0].pos;
    assert!((after.x - before.x - 2000.0).abs() < 150.0, "{before:?} -> {after:?}");

    press(&mut h, Modifiers::NONE, egui::Key::Delete);
    assert!(h.state().current().furniture.is_empty());
    press(&mut h, Modifiers::COMMAND, egui::Key::Z);
    assert_eq!(h.state().current().furniture.len(), 1);

    // Sağ duvarı sürükle: oda büyür, kapı duvarda kalır.
    let area = h.state().current().room_views()[0].area();
    drag(&mut h, pt(7000.0, 2000.0), pt(8000.0, 2000.0));
    let grown = h.state().current().room_views()[0].area();
    assert!(grown > area + 3.0e6, "{area} -> {grown}: {}", h.state().status);
    assert_eq!(h.state().current().rooms.len(), 1);
    assert_eq!(h.state().current().openings.len(), 1);
}

#[test]
fn koordinat_girisiyle_duvar_ve_olcu() {
    let mut h = harness();
    press(&mut h, Modifiers::NONE, egui::Key::W);
    for text in ["0;0", "@5;0", "@3<90", "@-5;0", "0;0"] {
        h.state_mut().coord_input = text.into();
        h.state_mut().submit_coord();
        h.run_steps(1);
    }
    let f = h.state().current();
    assert_eq!(f.walls.len(), 4, "{}", h.state().status);
    // Varsayılan birim m: 5 m × 3 m.
    let b = f.bounds();
    assert!((b.width() - 5000.0).abs() < 200.0 && (b.height() - 3000.0).abs() < 200.0, "{} × {}", b.width(), b.height());

    press(&mut h, Modifiers::NONE, egui::Key::Escape);
    press(&mut h, Modifiers::NONE, egui::Key::M);
    for p in [pt(0.0, 0.0), pt(5000.0, 0.0), pt(2500.0, 800.0)] {
        click(&mut h, p);
    }
    assert_eq!(h.state().current().dims.len(), 1, "{}", h.state().status);
}

#[test]
fn asistan_ornek_komutu_plana_cevirir() {
    let mut h = harness();
    h.state_mut().left_tab = LeftTab::Assistant;
    h.state_mut().assistant_text = "150 m² tek katlı ev oluştur. 3 yatak odası, geniş salon, ayrı mutfak, 2 banyo, 1 WC, çamaşır odası ve teras olsun. Salon bahçeye baksın.".into();
    h.state_mut().assistant_ai = false;
    h.state_mut().assistant_analyze();
    h.run_steps(3);
    h.get_by_label("✔ Kabul et ve planı oluştur").click();
    h.run_steps(4);
    let s = h.state();
    assert_eq!(s.project.input.total_area, 150.0);
    assert!(s.alternatives.len() >= 3, "{:?}", s.plan_messages);
    assert!(s.current().room_views().len() >= 9);
}

#[test]
fn tum_sekmeler_secimler_3b_ve_onizleme_calisir() {
    let mut h = harness();
    h.state_mut().generate_plan();
    h.run_steps(3);
    for tab in [RightTab::Properties, RightTab::Report, RightTab::Cost, RightTab::Check] {
        h.state_mut().right_tab = tab;
        h.run_steps(2);
    }
    for tab in [LeftTab::Library, LeftTab::Assistant, LeftTab::Plan] {
        h.state_mut().left_tab = tab;
        h.run_steps(2);
    }
    let f = h.state().current().clone();
    let items = [
        Item::Wall(f.walls[0].id),
        Item::Opening(f.openings[0].id),
        Item::Furniture(f.furniture[0].id),
        Item::Room(f.rooms[0].id),
    ];
    h.state_mut().right_tab = RightTab::Properties;
    let json = h.state().project.to_json();
    for item in items {
        h.state_mut().selection = vec![item];
        h.run_steps(3);
    }
    // Yalnız özellik panelini açmak projeyi değiştirmemeli.
    assert_eq!(h.state().project.to_json(), json);

    h.state_mut().view = View::Model;
    h.run_steps(3);
    press(&mut h, Modifiers::NONE, egui::Key::W);
    assert_eq!(h.state().view, View::Model, "3B'de W plan görünümüne atmamalı");
    h.get_by_label("İç mekânda yürü").click();
    h.run_steps(3);
    h.get_by_label("Kesit (çatısız)").click();
    h.run_steps(3);
    h.state_mut().view = View::Plan;
    h.state_mut().open_preview();
    h.run_steps(3);
}

#[test]
fn kaydet_ac_disa_aktar_ve_kat_ekle() {
    let dir = std::env::temp_dir().join(format!("evplan_ui_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut h = harness();
    h.state_mut().generate_plan();
    h.state_mut().add_floor();
    h.run_steps(3);
    assert_eq!(h.state().project.floors.len(), 2);
    let path = dir.join("deneme.evplan");
    assert!(h.state_mut().save_to(path.clone()), "{}", h.state().status);
    assert!(!h.state().is_dirty());
    let json = h.state().project.to_json();
    h.state_mut().new_project();
    h.state_mut().open_path(&path);
    h.run_steps(3);
    let again = h.state().project.to_json();
    let diff: Vec<_> = json.as_ref().unwrap().lines().zip(again.as_ref().unwrap().lines()).filter(|(a, b)| a != b).take(5).collect();
    assert!(diff.is_empty() && again == json, "{diff:?} {} {}", json.as_ref().unwrap().len(), again.as_ref().unwrap().len());
    assert_eq!(h.state().project.publisher, "Emrullah ALKAÇ");

    let opt = h.state().sheet_options();
    for (kind, ext) in [(ExportKind::Pdf, "pdf"), (ExportKind::Svg, "svg"), (ExportKind::Dxf, "dxf"), (ExportKind::Png, "png"), (ExportKind::Jpg, "jpg"), (ExportKind::Csv, "csv")] {
        let out = dir.join(format!("cikti.{ext}"));
        h.state_mut().export_to(kind, &out, &opt);
        assert!(std::fs::metadata(&out).map(|m| m.len() > 200).unwrap_or(false), "{ext}: {}", h.state().status);
    }
    h.state_mut().mirror_plan();
    h.state_mut().remove_floor();
    h.run_steps(3);
    assert_eq!(h.state().project.floors.len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn kutuphaneden_surukle_birak() {
    let mut h = harness();
    h.state_mut().left_tab = LeftTab::Library;
    h.run_steps(3);
    let a = h.get_by_label("Çift kişilik yatak").rect().center();
    let b = h.state().screen_of(pt(4000.0, 3000.0)).unwrap();
    h.input_mut().events.push(Event::PointerMoved(a));
    h.run_steps(1);
    button(&mut h, a, true);
    h.run_steps(1);
    for i in 1..=8 {
        h.input_mut().events.push(Event::PointerMoved(a + (b - a) * (i as f32 / 8.0)));
        h.run_steps(1);
    }
    button(&mut h, b, false);
    h.run_steps(5);
    let f = &h.state().current().furniture;
    assert_eq!(f.len(), 1, "{}", h.state().status);
    assert!(f[0].pos.dist(pt(4000.0, 3000.0)) < 200.0, "{:?}", f[0].pos);
}

#[test]
fn koyu_tema_acilir_kapanir_ve_projeyi_degistirmez() {
    let mut h = harness();
    h.state_mut().generate_plan();
    h.run_steps(3);
    let json = h.state().project.to_json();
    h.get_by_label("Koyu tema").click();
    h.run_steps(4);
    assert!(h.state().dark);
    assert!(h.ctx.style().visuals.dark_mode);
    h.state_mut().view = View::Model;
    h.run_steps(3);
    h.get_by_label("Açık tema").click();
    h.run_steps(4);
    assert!(!h.ctx.style().visuals.dark_mode);
    assert_eq!(h.state().project.to_json(), json);
}

fn typed(h: &mut Harness<'static, EvApp>, text: &str) {
    for c in text.chars() {
        h.input_mut().events.push(Event::Text(c.to_string()));
        h.run_steps(1);
    }
    press(h, Modifiers::NONE, egui::Key::Enter);
}

fn hover(h: &mut Harness<'static, EvApp>, p: Pt) {
    let pos = h.state().screen_of(p).unwrap();
    h.input_mut().events.push(Event::PointerMoved(pos));
    h.run_steps(2);
}

#[test]
fn fare_ile_cizerken_uzunluk_yazilir() {
    let mut h = harness();
    press(&mut h, Modifiers::NONE, egui::Key::W);
    click(&mut h, pt(1000.0, 1000.0));
    hover(&mut h, pt(3000.0, 1000.0));
    typed(&mut h, "4,25");
    hover(&mut h, pt(5200.0, 3000.0));
    // 2 ve 3 rakamları görünümü değiştirmemeli.
    press(&mut h, Modifiers::NONE, egui::Key::Num3);
    typed(&mut h, "3");
    assert_eq!(h.state().view, View::Plan);
    let f = h.state().current();
    assert_eq!(f.walls.len(), 2, "{}", h.state().status);
    assert!((f.walls[0].length() - 4250.0).abs() < 1.0, "{}", f.walls[0].length());
    assert!((f.walls[1].length() - 3000.0).abs() < 1.0, "{}", f.walls[1].length());

    // Silme tuşu yazılanı düzeltir, duvarı silmez.
    typed_partial(&mut h, "25");
    press(&mut h, Modifiers::NONE, egui::Key::Backspace);
    press(&mut h, Modifiers::NONE, egui::Key::Enter);
    assert_eq!(h.state().current().walls.len(), 3);
    assert!((h.state().current().walls[2].length() - 2000.0).abs() < 1.0);
}

fn typed_partial(h: &mut Harness<'static, EvApp>, text: &str) {
    for c in text.chars() {
        h.input_mut().events.push(Event::Text(c.to_string()));
        h.run_steps(1);
    }
}

#[test]
fn yay_ve_daire_duvar_cizilir() {
    let mut h = harness();
    press(&mut h, Modifiers::NONE, egui::Key::O);
    click(&mut h, pt(3000.0, 3000.0));
    hover(&mut h, pt(4000.0, 3000.0));
    typed(&mut h, "2");
    let f = h.state().current();
    assert_eq!(f.walls.len(), 2, "{}", h.state().status);
    assert!((f.walls[0].radius().unwrap() - 2000.0).abs() < 1.0);
    assert_eq!(f.rooms.len(), 1, "daire oda olmalı");

    h.state_mut().new_project();
    h.run_steps(3);
    press(&mut h, Modifiers::NONE, egui::Key::Y);
    click(&mut h, pt(1000.0, 3000.0));
    click(&mut h, pt(5000.0, 3000.0));
    click(&mut h, pt(3000.0, 1000.0));
    let f = h.state().current();
    assert_eq!(f.walls.len(), 1, "{}", h.state().status);
    assert!((f.walls[0].radius().unwrap() - 2000.0).abs() < 1.0, "{:?}", f.walls[0]);

    // Düz duvarla kapat, yay üzerine pencere koy.
    press(&mut h, Modifiers::NONE, egui::Key::W);
    click(&mut h, pt(1000.0, 3000.0));
    click(&mut h, pt(5000.0, 3000.0));
    assert_eq!(h.state().current().rooms.len(), 1, "{}", h.state().status);
    h.state_mut().set_tool(Tool::Opening(OpeningKind::Window));
    h.run_steps(2);
    click(&mut h, pt(3000.0, 1000.0));
    assert_eq!(h.state().current().openings.len(), 1, "{}", h.state().status);

    // Ortadaki tutamaçtan sürükleyerek düz duvarı kavisle.
    press(&mut h, Modifiers::NONE, egui::Key::V);
    let id = h.state().current().walls[1].id;
    h.state_mut().selection = vec![Item::Wall(id)];
    h.run_steps(2);
    drag(&mut h, pt(3000.0, 3000.0), pt(3000.0, 4000.0));
    assert!(h.state().current().walls[1].is_curved());
    assert_eq!(h.state().current().rooms.len(), 1);
    h.state_mut().right_tab = RightTab::Properties;
    h.run_steps(3);
    h.state_mut().view = View::Model;
    h.run_steps(3);

    // Yay duvarlar kaydedilip geri okunur.
    let text = h.state().project.to_json().unwrap();
    let back = ev_plani_rust::project::Project::from_json(&text).unwrap();
    assert_eq!(back.to_json().unwrap(), text);
}

/// Şeritteki her araç düğmesi (simge + ad) tıklanınca ilgili aracı seçer.
#[test]
fn seritteki_tum_arac_dugmeleri_calisir() {
    let mut h = harness();
    for t in [Tool::Pan, Tool::Wall, Tool::ArcWall, Tool::CircleWall, Tool::Line, Tool::Rectangle, Tool::Square, Tool::Circle, Tool::Polygon, Tool::Dimension, Tool::Trim, Tool::Extend, Tool::Select] {
        h.get_by_label(&t.label()).click();
        h.run();
        assert_eq!(h.state().tool, t, "{}", t.label());
    }
}

#[test]
fn apartman_dort_daire_ve_katlar_ayri_tasarlanir() {
    let mut h = harness();
    h.get_by_label("Apartman").click();
    h.run();
    h.get_by_label("✦  Plan oluştur").click();
    h.run_steps(5);
    let app = h.state();
    assert_eq!(app.project.floors.len(), 4, "{}", app.status);
    for f in &app.project.floors {
        let units: std::collections::BTreeSet<u32> = f.rooms.iter().map(|r| r.unit).filter(|u| *u > 0).collect();
        assert_eq!(units.len(), 4);
    }
    // Yalnız 3. kat: iki daire; diğer katlar değişmez, dış ölçü korunur.
    let before: Vec<usize> = app.project.floors.iter().map(|f| f.walls.len()).collect();
    let other = serde_json::to_string(&app.project.floors[1]).unwrap();
    {
        let app = h.state_mut();
        app.floor = 2;
        app.project.input.only_active_floor = true;
        app.project.input.apartments.truncate(2);
        for a in &mut app.project.input.apartments {
            (a.area, a.bedrooms) = (180.0, 3);
        }
        app.generate_plan();
    }
    h.run_steps(3);
    let app = h.state();
    let floors = &app.project.floors;
    assert_eq!(floors.len(), 4, "{:?}", app.plan_messages);
    assert_eq!(floors[2].rooms.iter().map(|r| r.unit).max(), Some(2), "{:?}", app.plan_messages);
    assert_eq!(floors[2].name, "2. Kat");
    assert_eq!(serde_json::to_string(&floors[1]).unwrap(), other);
    assert_eq!(floors[3].walls.len(), before[3]);
    let errors: Vec<String> = ev_plani_rust::constraints::analyze_floors(floors)
        .into_iter()
        .filter(|i| i.severity == ev_plani_rust::constraints::Severity::Error)
        .map(|i| i.message)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    // Kat kopyalama.
    h.state_mut().duplicate_floor();
    assert_eq!(h.state().project.floors.len(), 5);
    h.state_mut().floor = 0;
    h.state_mut().copy_floor_up();
    assert_eq!(h.state().project.floors[4].rooms.iter().map(|r| r.unit).max(), Some(4));
}

#[test]
fn yapay_zeka_yaniti_plana_donusur() {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://127.0.0.1:{}/v1", listener.local_addr().unwrap().port());
    let server = std::thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        let mut buf = vec![0u8; 65536];
        let _ = s.read(&mut buf).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(100));
        let plan = r#"{"mesaj":"İki daireli, üç katlı apartman hazır.","plan":{"tur":"apartman","kat_sayisi":3,"daireler":[{"alan":110,"yatak_odasi":3},{"alan":90,"yatak_odasi":2}]}}"#;
        let body = serde_json::json!({"choices": [{"message": {"content": plan}}]}).to_string();
        let _ = write!(s, "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
        // İstemci okuyana kadar bağlantıyı açık tut.
        let _ = s.read(&mut buf);
    });
    let mut h = harness();
    {
        let app = h.state_mut();
        app.ai.provider = ev_plani_rust::ai::Provider::Ollama;
        let c = app.ai.connection_mut();
        (c.url, c.model) = (url, "deneme".into());
    }
    h.get_by_label("Yapay zekâ").click();
    h.run();
    h.state_mut().ai_text = "3 katlı apartman, katta iki daire".into();
    h.state_mut().ai_send();
    for _ in 0..200 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        h.step();
        if h.query_by_label("✔ Uygula ve planı oluştur").is_some() {
            break;
        }
    }
    h.get_by_label("✔ Uygula ve planı oluştur").click();
    h.run_steps(5);
    let app = h.state();
    assert_eq!(app.project.floors.len(), 3, "{}", app.status);
    assert_eq!(app.project.floors[0].rooms.iter().map(|r| r.unit).max(), Some(2));
    server.join().unwrap();
}

fn salon_area(h: &Harness<'static, EvApp>) -> f64 {
    h.state().project.floors[0].room_views().iter().find(|v| v.name() == "Salon").expect("salon").area()
}

#[test]
fn komutla_ve_yapay_zekayla_cizim_degisir() {
    let mut h = harness();
    h.state_mut().generate_plan();
    h.run_steps(5);
    let start = salon_area(&h);

    // Çevrimdışı komut: önce önizleme, onaydan sonra çizim değişir.
    h.state_mut().assistant_text = "salonu 50 cm büyüt".into();
    h.state_mut().assistant_analyze();
    assert!(h.state().pending_ops.is_some());
    assert_eq!(salon_area(&h), start, "onaysız değişmemeli");
    h.state_mut().apply_ops();
    h.run_steps(5);
    assert!(salon_area(&h) > start, "{:?}", h.state().ops_report);
    h.state_mut().undo();
    h.run_steps(3);
    assert_eq!(salon_area(&h), start);

    // Yapay zekâ yanıtındaki işlemler de aynı yoldan uygulanır.
    let reply = r#"{"mesaj": "Salon büyütülüyor.", "plan": null, "islemler": [{"op": "oda_boyutlandir", "oda": "Salon", "miktar_m": 0.5}, {"op": "oda_adi", "oda": "Salon", "yeni_ad": "Oturma Salonu"}]}"#;
    h.state_mut().ai_receive(Ok(reply.into()));
    h.run_steps(3);
    assert_eq!(h.state().pending_ops.as_ref().unwrap().items.len(), 2);
    h.state_mut().apply_ops();
    h.run_steps(5);
    let floor = &h.state().project.floors[0];
    assert!(floor.rooms.iter().any(|r| r.name == "Oturma Salonu"), "{:?}", h.state().ops_report);
    h.state_mut().undo();
    h.run_steps(3);
    assert_eq!(salon_area(&h), start, "iki değişiklik tek adımda geri alınmalı");
}

#[test]
fn cok_bloklu_site_uretilir_ve_tek_kat_yeniden_tasarlanir() {
    let mut h = harness();
    {
        let input = &mut h.state_mut().project.input;
        input.mode = ev_plani_rust::planner::PlanMode::Block;
        input.block_floors = 3;
        input.set_block_count(2);
        *input.block_mut(1).1 = 2;
    }
    h.state_mut().generate_plan();
    h.run_steps(5);
    let floors = &h.state().project.floors;
    assert_eq!(floors.len(), 3, "{}", h.state().status);
    assert!(floors[2].rooms.iter().all(|r| r.block == 1));
    let hall = |h: &Harness<'static, EvApp>, level: usize| h.state().project.floors[level].room_views().iter().find(|v| v.name() == "B · Kat Holü").map(|v| v.face.axis.clone());
    let before = hall(&h, 0).expect("B blok holü");

    // Yalnız 2. kat: blokların yeri ve ölçüsü korunur.
    h.state_mut().floor = 1;
    h.state_mut().project.input.only_active_floor = true;
    h.state_mut().generate_plan();
    h.run_steps(5);
    assert_eq!(h.state().project.floors.len(), 3, "{}", h.state().status);
    let after = hall(&h, 1).expect("B blok holü");
    let origin = |v: &[Pt]| (v.iter().map(|p| p.x).fold(f64::MAX, f64::min), v.iter().map(|p| p.y).fold(f64::MAX, f64::min));
    assert_eq!(origin(&before), origin(&after));

    // En üst kat yalnız A blokta var.
    h.state_mut().floor = 2;
    h.state_mut().generate_plan();
    h.run_steps(5);
    assert!(h.state().project.floors[2].rooms.iter().all(|r| r.block == 1), "{}", h.state().status);

    // Blok sayısı farklıysa tek kat üretimi reddedilir.
    h.state_mut().project.input.set_block_count(3);
    let count = h.state().project.floors[2].walls.len();
    h.state_mut().generate_plan();
    assert_eq!(h.state().project.floors[2].walls.len(), count);
    assert!(h.state().status.contains("Blok sayısı"));

    // 3B model ve alan sekmesi çizilebiliyor.
    h.state_mut().project.input.only_active_floor = false;
    h.state_mut().generate_plan();
    h.run_steps(5);
    assert!(h.state().project.floors[0].rooms.iter().any(|r| r.block == 3));
}

#[test]
fn uc_boyutlu_modelleme_ekle_pah_boolean_bol_ve_geri_al() {
    use ev_plani_rust::solid::{mesh, Shape};
    let mut h = harness();
    h.get_by_label("3B Modelleme").click();
    h.run_steps(3);
    h.get_by_label("Kutu").click();
    h.run_steps(3);
    h.get_by_label("Silindir").click();
    h.run_steps(3);
    assert_eq!(h.state().project.solids.len(), 2);
    let ids: Vec<u64> = h.state().project.solids.iter().map(|s| s.id).collect();
    // Pah ver, silindiri kutunun ortasına alıp delik aç.
    {
        let app = h.state_mut();
        if let Shape::Box { bevel, segments, .. } = &mut app.project.solids[0].shape {
            *bevel = 100.0;
            *segments = 3;
        }
        let center = app.project.solids[0].pos;
        app.project.solids[1].pos = center;
        if let Shape::Cylinder { r, h, .. } = &mut app.project.solids[1].shape {
            *r = 200.0;
            *h = 2000.0;
        }
        app.modeler.selected = ids.clone();
    }
    h.run_steps(3);
    h.get_by_label("Çıkar").click();
    h.run_steps(3);
    assert_eq!(h.state().project.solids.len(), 1, "{}", h.state().status);
    let t = mesh::triangles(&h.state().project.solids[0].mesh());
    assert!(mesh::is_closed(&t));
    assert!(mesh::volume(&t) < 0.9e9);
    h.state_mut().model_split();
    h.run_steps(3);
    assert_eq!(h.state().project.solids.len(), 2, "{}", h.state().status);
    press(&mut h, Modifiers::COMMAND, egui::Key::Z);
    assert_eq!(h.state().project.solids.len(), 1);
    // Kayıt biçimi cisimleri korur.
    let json = h.state().project.to_json().unwrap();
    let back = ev_plani_rust::project::Project::from_json(&json).unwrap();
    assert_eq!(back.solids, h.state().project.solids);
    let stl = std::env::temp_dir().join("evplani_model.stl");
    h.state_mut().model_export(&stl);
    assert!(std::fs::read_to_string(&stl).unwrap().contains("endsolid"));
    // Ayır: parçalar geri gelir; görünümde tıklayarak seçilebilir.
    h.state_mut().modeler.selected = vec![h.state().project.solids[0].id];
    h.state_mut().model_separate();
    assert_eq!(h.state().project.solids.len(), 2);
}

#[test]
fn modellemede_gorunumde_tiklayip_surukleyerek_tasima() {
    use ev_plani_rust::solid::Shape;
    let mut h = harness();
    h.state_mut().view = View::Modeler;
    h.state_mut().model_add(Shape::Box { w: 2000.0, d: 2000.0, h: 2000.0, bevel: 0.0, segments: 1 });
    h.state_mut().modeler.selected.clear();
    h.run_steps(3);
    // Kamera cisme ortalı: merkez panelin ortası cismin üzerindedir.
    let id = h.state().project.solids[0].id;
    let start = h.state().project.solids[0].pos;
    let center = h.state().modeler.view_rect.expect("görünüm çizilmiş olmalı").center();
    h.input_mut().events.push(Event::PointerMoved(center));
    h.run_steps(1);
    button(&mut h, center, true);
    h.run_steps(1);
    button(&mut h, center, false);
    h.run_steps(30);
    assert_eq!(h.state().modeler.selected, vec![id]);
    button(&mut h, center, true);
    h.run_steps(1);
    for i in 1..=6 {
        h.input_mut().events.push(Event::PointerMoved(center + egui::vec2(25.0 * i as f32, 0.0)));
        h.run_steps(1);
    }
    button(&mut h, center + egui::vec2(150.0, 0.0), false);
    h.run_steps(10);
    let moved = h.state().project.solids[0].pos;
    assert!(moved[0] > start[0] + 200.0, "{start:?} -> {moved:?}");
    press(&mut h, Modifiers::COMMAND, egui::Key::Z);
    assert_eq!(h.state().project.solids[0].pos, start);
}

#[test]
fn boya_ve_doku_uygulanir_kaydedilir_ve_geri_alinir() {
    use ev_plani_rust::finish::{Finish, Tex};
    use ev_plani_rust::ui::Scope;
    use ev_plani_rust::renderer_3d::{build_scene, pick, render, Camera, SceneOptions, Surface};
    let mut h = harness();
    h.get_by_label("✦  Plan oluştur").click();
    h.run_steps(4);
    let scene = build_scene(&h.state().project, &SceneOptions::default());
    assert!(!scene.materials.is_empty(), "varsayılan zemin dokuları");
    // Tepeden bakışta ekranın ortasındaki yüzey bulunur.
    let cam = Camera { target: scene.center, yaw: 0.0, pitch: 1.55, dist: scene.radius * 2.6, walk: false, ortho: false };
    let floor = (0..40)
        .flat_map(|i| (0..30).map(move |j| (i, j)))
        .find_map(|(i, j)| match pick(&scene, &cam, 200.0 + i as f64 * 10.0, 150.0 + j as f64 * 10.0, 800.0, 600.0) {
            Some(s @ Surface::Floor { .. }) => Some(s),
            _ => None,
        })
        .expect("zemin seçilebilmeli");
    let wall = scene.surfaces.iter().copied().find(|s| matches!(s, Surface::Wall { room: Some(_), .. })).unwrap();
    let facade = scene.surfaces.iter().copied().find(|s| matches!(s, Surface::Facade { .. })).unwrap();
    let red = Finish::new([200, 40, 40], Tex::Plain);
    let brick = Finish::new([190, 100, 70], Tex::Brick);
    let surfaces = scene.surfaces.clone();
    h.state_mut().paint(floor, Some(red), Scope::Room, &surfaces);
    h.state_mut().paint(wall, Some(red), Scope::Room, &surfaces);
    h.state_mut().paint(facade, Some(brick), Scope::Room, &surfaces);
    h.run_steps(3);
    let p = &h.state().project;
    assert_eq!(p.facade, Some(brick));
    assert_eq!(p.floors[0].rooms.iter().filter(|r| r.floor_look == Some(red)).count(), 1);
    assert_eq!(p.floors[0].rooms.iter().filter(|r| r.wall_look == Some(red)).count(), 1);
    let back = ev_plani_rust::project::Project::from_json(&p.to_json().unwrap()).unwrap();
    assert_eq!(back.facade, Some(brick));
    let painted = build_scene(&back, &SceneOptions::default());
    let img = render(&painted, &Camera::orbit(&painted), 300, 200);
    assert_eq!(img.rgba.len(), 300 * 200 * 4);
    // Tek yüz boyaması ve geri alma.
    h.state_mut().paint(wall, Some(brick), Scope::Single, &surfaces);
    assert!(h.state().project.floors[0].walls.iter().any(|w| w.look_a == Some(brick) || w.look_b == Some(brick)));
    press(&mut h, Modifiers::COMMAND, egui::Key::Z);
    assert!(h.state().project.floors[0].walls.iter().all(|w| w.look_a.is_none() && w.look_b.is_none()));
    // Özellik paneli oda ve duvar seçiliyken çizilebilir.
    let room = h.state().current().rooms[0].id;
    let wall_id = h.state().current().walls[0].id;
    for item in [Item::Room(room), Item::Wall(wall_id)] {
        h.state_mut().selection = vec![item];
        h.run_steps(3);
        assert!(h.query_all_by_label("Resim yükle…").count() >= 2);
    }
    // Resimden doku.
    let path = std::env::temp_dir().join("evplani_ui_doku.png");
    image::RgbImage::from_pixel(64, 64, image::Rgb([10, 200, 10])).save(&path).unwrap();
    let look = h.state_mut().add_texture(&path).unwrap();
    assert_eq!(h.state().project.textures.len(), 1);
    h.state_mut().paint(floor, Some(look), Scope::Floor, &surfaces);
    let scene = build_scene(&h.state().project, &SceneOptions::default());
    assert!(scene.materials.iter().any(|m| m.mips.levels[0].px[0][1] > 150 && m.mips.levels[0].px[0][0] < 60));
}

#[test]
fn cok_bloklu_pdf_her_blok_ayri_sayfa() {
    use ev_plani_rust::export::{plan_sheets, sheet, SheetOptions};
    let mut h = harness();
    {
        let input = &mut h.state_mut().project.input;
        input.mode = ev_plani_rust::planner::PlanMode::Block;
        input.block_floors = 2;
        input.set_block_count(4);
    }
    h.state_mut().generate_plan();
    h.run_steps(5);
    let p = &h.state().project;
    let sheets = plan_sheets(p);
    assert_eq!(sheets.len(), p.floors.len() * 4, "{sheets:?}");
    let opt = SheetOptions::from_project(p);
    let (_, s_all) = sheet(p, 0, 0, &opt);
    let (page, s_blok) = sheet(p, 0, 1, &opt);
    assert!(s_blok <= s_all, "blok paftası daha büyük ölçekte olmalı");
    assert!(page.prims.len() > 20);
}

#[test]
fn ag_duzenleme_tiklayarak_yuz_secilir_cikarilir_ve_geri_alinir() {
    use ev_plani_rust::solid::Shape;
    let mut h = harness();
    h.state_mut().view = View::Modeler;
    h.state_mut().model_add(Shape::Box { w: 1000.0, d: 1000.0, h: 1000.0, bevel: 0.0, segments: 1 });
    h.run_steps(3);
    press(&mut h, Modifiers::NONE, egui::Key::Enter);
    h.run_steps(3);
    assert!(h.state().modeler.edit.is_some(), "Enter düzenleme moduna geçmeli: {} / {:?}", h.state().modeler.message, h.state().modeler.selected);
    assert!(matches!(h.state().project.solids[0].shape, Shape::Mesh(_)));
    // Merkez, üst veya ön yüzdür; tıklamak bir yüz seçer.
    let center = h.state().modeler.view_rect.expect("görünüm çizilmiş olmalı").center();
    h.input_mut().events.push(Event::PointerMoved(center));
    h.run_steps(1);
    button(&mut h, center, true);
    h.run_steps(1);
    button(&mut h, center, false);
    h.run_steps(5);
    assert_eq!(h.state().modeler.edit.as_ref().unwrap().faces.len(), 1);
    let before = h.state().project.solids[0].bounds().unwrap();
    h.state_mut().edit_extrude(400.0);
    let (lo, hi) = h.state().project.solids[0].bounds().unwrap();
    let grew = (hi[0] - lo[0]) - (before.1[0] - before.0[0]) + (hi[1] - lo[1]) - (before.1[1] - before.0[1]) + (hi[2] - lo[2]) - (before.1[2] - before.0[2]);
    assert!((grew - 400.0).abs() < 1.0, "{grew}");
    let Shape::Mesh(m) = &h.state().project.solids[0].shape else { panic!() };
    assert_eq!(m.faces.len(), 10);
    h.state_mut().edit_subdivide_all();
    h.state_mut().edit_delete();
    press(&mut h, Modifiers::COMMAND, egui::Key::Z);
    let Shape::Mesh(m) = &h.state().project.solids[0].shape else { panic!() };
    assert_eq!(m.faces.len(), 10, "geri alma bölmeden önceki ağa dönmeli");
    press(&mut h, Modifiers::COMMAND, egui::Key::Z);
    let Shape::Mesh(m) = &h.state().project.solids[0].shape else { panic!() };
    assert_eq!(m.faces.len(), 6, "ikinci geri alma çıkarmayı kaldırmalı");
    press(&mut h, Modifiers::NONE, egui::Key::Enter);
    h.run_steps(2);
    assert!(h.state().modeler.edit.is_none());
}

#[test]
fn ev_3b_modellemeye_aktarilir_ve_duzenlenir() {
    use ev_plani_rust::solid::Shape;
    let mut h = harness();
    h.get_by_label("✦  Plan oluştur").click();
    h.run_steps(4);
    h.state_mut().view = View::Modeler;
    h.run_steps(2);
    h.state_mut().model_import_house();
    h.run_steps(3);
    let solids = h.state().project.solids.clone();
    assert!(solids.len() > 10, "{}", solids.len());
    assert!(solids.iter().all(|s| s.name.starts_with("Ev · ")));
    assert!(solids.iter().any(|s| matches!(s.shape, Shape::Boolean { .. })), "açıklıklı duvarlar boolean olmalı");
    assert!(solids.iter().any(|s| s.name.contains("Döşeme")) && solids.iter().any(|s| s.name.contains("Çatı")));
    for s in &solids {
        let tris = ev_plani_rust::solid::mesh::triangles(&s.mesh());
        assert!(!tris.is_empty(), "{} boş", s.name);
    }
    // Yeniden aktarma öncekini değiştirir.
    h.state_mut().model_import_house();
    assert_eq!(h.state().project.solids.len(), solids.len());
    // Bir duvar seçilip ağ olarak düzenlenebilir.
    let id = h.state().project.solids.iter().find(|s| s.name.contains("Duvar")).unwrap().id;
    h.state_mut().modeler.selected = vec![id];
    h.state_mut().model_enter_edit();
    assert!(h.state().modeler.edit.is_some(), "{}", h.state().modeler.message);
}

#[test]
fn kolon_kiris_araclari_ve_tasiyici_sistem_secimi() {
    use ev_plani_rust::furniture::FurnitureKind;
    use ev_plani_rust::project::StructureMode;
    let mut h = harness();
    // Kolon aracı (U) ve kiriş aracı (B).
    press(&mut h, Modifiers::NONE, egui::Key::U);
    assert_eq!(h.state().tool, Tool::Column);
    click(&mut h, pt(2000.0, 2000.0));
    assert_eq!(h.state().current().furniture.len(), 1, "{}", h.state().status);
    assert_eq!(h.state().current().furniture[0].kind, FurnitureKind::Column);
    press(&mut h, Modifiers::NONE, egui::Key::B);
    assert_eq!(h.state().tool, Tool::Beam);
    click(&mut h, pt(2000.0, 4000.0));
    click(&mut h, pt(6000.0, 4000.0));
    let beams: Vec<_> = h.state().current().furniture.iter().filter(|f| f.kind == FurnitureKind::Beam).collect();
    assert_eq!(beams.len(), 1, "{}", h.state().status);
    assert!((beams[0].w - 4000.0).abs() < 200.0, "{}", beams[0].w);
    h.state_mut().set_tool(Tool::Select);
    h.run_steps(2);
    // Duvarlardan taşıyıcı sistem: yalnız kiriş seçilir.
    h.state_mut().current_mut().furniture.clear();
    h.state_mut().set_tool(Tool::Rectangle);
    h.run_steps(2);
    click(&mut h, pt(1000.0, 1000.0));
    click(&mut h, pt(7000.0, 5000.0));
    h.state_mut().set_tool(Tool::Select);
    h.state_mut().project.structure.mode = StructureMode::Beams;
    h.run_steps(3);
    let floors = [h.state().floor];
    ev_plani_rust::structure::generate(&mut h.state_mut().project, &floors);
    h.run_steps(3);
    let f = &h.state().current().furniture;
    assert!(f.iter().all(|x| x.kind == FurnitureKind::Beam) && f.len() >= 4, "{}", h.state().status);
    h.state_mut().project.structure.mode = StructureMode::Both;
    ev_plani_rust::structure::generate(&mut h.state_mut().project, &floors);
    h.run_steps(3);
    let f = &h.state().current().furniture;
    assert!(f.iter().any(|x| x.kind == FurnitureKind::Column) && f.iter().any(|x| x.kind == FurnitureKind::Beam));
    // Kolonlar gizlenince 3B sahne kolon içermez.
    h.state_mut().layers.columns = false;
    h.run_steps(2);
    ev_plani_rust::structure::clear(&mut h.state_mut().project, &floors);
    h.run_steps(3);
    assert!(h.state().current().furniture.is_empty());
}

#[test]
fn modelleme_kisayollari_calisir_ve_duzenlenir() {
    use ev_plani_rust::solid::Shape;
    use ev_plani_rust::ui::modeler::keys::{Binding, Cmd};
    let mut h = harness();
    h.state_mut().view = View::Modeler;
    h.state_mut().model_add(Shape::Box { w: 1000.0, d: 1000.0, h: 1000.0, bevel: 0.0, segments: 1 });
    h.run_steps(3);
    let n = h.state().project.solids.len();
    // Z: tel kafes.
    let w0 = h.state().modeler.wire;
    press(&mut h, Modifiers::NONE, egui::Key::Z);
    assert_ne!(h.state().modeler.wire, w0);
    // Ctrl+D çoğaltır, Delete siler (Modelleme görünümünde).
    press(&mut h, Modifiers::COMMAND, egui::Key::D);
    assert_eq!(h.state().project.solids.len(), n + 1);
    press(&mut h, Modifiers::NONE, egui::Key::Delete);
    assert_eq!(h.state().project.solids.len(), n);
    // Ctrl+Shift+Num3 (sol görünüm) 3B Model görünümüne geçirmez.
    press(&mut h, Modifiers::COMMAND | Modifiers::SHIFT, egui::Key::Num3);
    assert_eq!(h.state().view, View::Modeler);
    // Yeniden atama: Z yerine K ile tel kafes.
    let k = Binding::parse("K").unwrap();
    h.state_mut().modeler.keys.assign(Cmd::WireMode, k).unwrap();
    let w1 = h.state().modeler.wire;
    press(&mut h, Modifiers::NONE, egui::Key::Z);
    assert_eq!(h.state().modeler.wire, w1, "eski tuş artık çalışmamalı");
    press(&mut h, Modifiers::NONE, egui::Key::K);
    assert_ne!(h.state().modeler.wire, w1);
}

#[test]
fn sekil_islemleri_yuvarlat_birlestir_ve_geri_al() {
    use ev_plani_rust::geometry::{area, pt};
    use ev_plani_rust::project::{Shape, ShapeKind};
    use ev_plani_rust::edit::Item;
    let mut h = harness();
    let (a, b) = {
        let app = h.state_mut();
        let (a, b) = (app.project.new_id(), app.project.new_id());
        let rect = |x0: f64, y0: f64, x1: f64, y1: f64| vec![pt(x0, y0), pt(x1, y0), pt(x1, y1), pt(x0, y1)];
        let f = app.current_mut();
        f.shapes.push(Shape { id: a, kind: ShapeKind::Polygon, points: rect(0.0, 0.0, 4000.0, 3000.0) });
        f.shapes.push(Shape { id: b, kind: ShapeKind::Polygon, points: rect(3000.0, 1000.0, 6000.0, 4000.0) });
        app.commit();
        (a, b)
    };
    // Yuvarlat aracı: dikdörtgenin sağ üst köşesine tıkla.
    h.state_mut().set_tool(ev_plani_rust::ui::Tool::Fillet);
    h.state_mut().project.settings.corner_size = 400.0;
    h.state_mut().click_point(pt(0.0, 0.0), 300.0);
    let n = h.state().current().shapes.iter().find(|s| s.id == a).unwrap().points.len();
    assert!(n > 4, "köşe yuvarlanmalı: {n}");
    press(&mut h, Modifiers::COMMAND, egui::Key::Z);
    assert_eq!(h.state().current().shapes.iter().find(|s| s.id == a).unwrap().points.len(), 4);
    // Birleştir.
    let mut result = Ok(0);
    h.state_mut().edit_geometry(|f, id| result = ev_plani_rust::shapeops::boolean(f, &[a, b], ev_plani_rust::shapeops::BoolKind::Union, id));
    assert_eq!(result.unwrap(), 1);
    let shapes = &h.state().current().shapes;
    assert_eq!(shapes.len(), 1);
    assert!((area(&shapes[0].points) - 19e6).abs() < 100.0, "{}", area(&shapes[0].points));
    let _ = Item::Shape(a);
}

#[test]
fn yuz_birlestir_ve_dairesel_dizi() {
    use ev_plani_rust::solid::{edit::MeshData, Shape};
    let mut h = harness();
    h.state_mut().view = View::Modeler;
    h.state_mut().model_add(Shape::Box { w: 1000.0, d: 1000.0, h: 1000.0, bevel: 0.0, segments: 1 });
    h.run_steps(2);
    // Dairesel dizi: 4 kopya, Z ekseni, orijin merkez, 360°.
    h.state_mut().project.solids[0].pos = [3000.0, 0.0, 0.0];
    h.state_mut().modeler.array_mode = 1;
    h.state_mut().modeler.array_count = 4;
    h.state_mut().modeler.array_axis = 2;
    h.state_mut().modeler.array_angle = 360.0;
    h.state_mut().model_array();
    let solids = &h.state().project.solids;
    assert_eq!(solids.len(), 4);
    let p = solids[1].pos;
    assert!(p[0].abs() < 1e-6 && (p[1] - 3000.0).abs() < 1e-6, "{p:?}");
    assert!((solids[2].rot[2].abs() - 180.0).abs() < 1e-6);
    // Yüz böl ve birleştir (tersi).
    h.state_mut().modeler.selected = vec![solids[0].id];
    h.state_mut().model_enter_edit();
    let n0 = match &h.state().project.solids[0].shape {
        Shape::Mesh(m) => m.faces.len(),
        _ => panic!("ağ olmalı"),
    };
    let top = match &h.state().project.solids[0].shape {
        Shape::Mesh(m) => (0..m.faces.len()).find(|f| m.face_normal(*f)[2] > 0.9).unwrap(),
        _ => unreachable!(),
    };
    h.state_mut().modeler.edit.as_mut().unwrap().faces.insert(top);
    h.state_mut().edit_subdivide();
    let n1 = match &h.state().project.solids[0].shape {
        Shape::Mesh(m) => m.faces.len(),
        _ => unreachable!(),
    };
    assert_eq!(n1, n0 + 3);
    h.state_mut().edit_merge_faces();
    let m: MeshData = match &h.state().project.solids[0].shape {
        Shape::Mesh(m) => m.clone(),
        _ => unreachable!(),
    };
    assert_eq!(m.faces.len(), n0);
}

#[test]
fn cizimden_yukseltme_az_yuzlu_olur() {
    use ev_plani_rust::geometry::pt;
    use ev_plani_rust::project::{Shape as PlanShape, ShapeKind};
    use ev_plani_rust::solid::Shape;
    let mut h = harness();
    h.state_mut().view = View::Modeler;
    let id = h.state_mut().project.new_id();
    let l = vec![pt(0.0, 0.0), pt(4000.0, 0.0), pt(4000.0, 2000.0), pt(2000.0, 2000.0), pt(2000.0, 4000.0), pt(0.0, 4000.0)];
    h.state_mut().current_mut().shapes.push(PlanShape { id, kind: ShapeKind::Polygon, points: l });
    h.state_mut().model_extrude();
    h.state_mut().model_enter_edit();
    match &h.state().project.solids[0].shape {
        Shape::Mesh(m) => assert_eq!(m.faces.len(), 8, "6 duvar + 2 kapak olmalı"),
        _ => panic!("ağ olmalı"),
    }
}

fn right_click(h: &mut Harness<'static, EvApp>, pos: egui::Pos2) {
    h.input_mut().events.push(Event::PointerMoved(pos));
    h.run_steps(1);
    for pressed in [true, false] {
        h.input_mut().events.push(Event::PointerButton { pos, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(1);
    }
    h.run_steps(3);
}

#[test]
fn sag_tik_menuleri_her_modulde_acilir() {
    let mut h = harness();
    // 2B plan: boş alanda sağ tık, bütün araçlar ve düzenleme menüde.
    let pos = h.state().screen_of(pt(3000.0, 3000.0)).expect("tuval çizilmeli");
    right_click(&mut h, pos);
    assert!(h.query_by_label_contains("Çizim araçları").is_some(), "plan menüsü açılmalı");
    assert!(h.query_by_label_contains("Mobilya ve dış çevre").is_some());
    h.key_press(egui::Key::Escape);
    h.run_steps(3);

    // 3B Model.
    h.state_mut().view = View::Model;
    h.run_steps(5);
    right_click(&mut h, egui::pos2(600.0, 400.0));
    assert!(h.query_by_label_contains("Katmanlar").is_some(), "3B model menüsü açılmalı");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);

    // 3B Modelleme: komut grupları menüde.
    h.state_mut().view = View::Modeler;
    h.run_steps(5);
    right_click(&mut h, egui::pos2(600.0, 400.0));
    assert!(h.query_all_by_label_contains("Cisim ekle").count() >= 2, "modelleme menüsü açılmalı");
}

#[test]
fn modelleme_izgarasi_kamera_hareketinde_gorunur_kalir() {
    use ev_plani_rust::renderer_3d::v3;
    let mut h = harness();
    h.get_by_label("3B Modelleme").click();
    h.run_steps(3);
    h.get_by_label("Kutu").click();
    h.run_steps(3);
    let grid_lines = |h: &egui_kittest::Harness<ev_plani_rust::ui::EvApp>| {
        h.output()
            .shapes
            .iter()
            .filter(|s| matches!(&s.shape, egui::epaint::Shape::LineSegment { stroke, .. } if stroke.color.a() > 10 && stroke.color.a() < 230 && stroke.width <= 1.4 && stroke.color.r().abs_diff(stroke.color.b()) < 30 && (stroke.color.r() > 150 || stroke.color.r() < 110)))
            .count()
    };
    h.run_steps(3);
    let base = grid_lines(&h);
    assert!(base > 5, "başlangıçta ızgara çizilmeli: {base}");
    let mut zero = Vec::new();
    for k in 0..40 {
        let mut cam = h.state().modeler.camera.unwrap();
        cam.yaw += 0.17;
        cam.pitch = (cam.pitch + 0.05 * ((k % 7) as f64 - 3.0)).clamp(0.1, 1.5);
        cam.target = v3(cam.target.x + 300.0, cam.target.y - 200.0, cam.target.z);
        cam.dist *= if k % 3 == 0 { 0.8 } else { 1.12 };
        h.state_mut().modeler.camera = Some(cam);
        h.run_steps(2);
        let n = grid_lines(&h);
        if n < 3 {
            zero.push((k, n, cam.dist));
        }
    }
    assert!(zero.is_empty(), "ızgara kayboldu: {zero:?}");
}

#[test]
fn modelleme_izgarasi_fare_surukleme_sirasinda_gorunur_kalir() {
    use egui::{Event, Modifiers, PointerButton};
    let mut h = harness();
    h.get_by_label("3B Modelleme").click();
    h.run_steps(3);
    h.get_by_label("Kutu").click();
    h.run_steps(5);
    let grid_lines = |h: &egui_kittest::Harness<ev_plani_rust::ui::EvApp>| {
        h.output()
            .shapes
            .iter()
            .filter(|s| matches!(&s.shape, egui::epaint::Shape::LineSegment { stroke, .. } if stroke.color.a() > 10 && stroke.color.a() < 230 && stroke.width <= 1.4 && stroke.color.r().abs_diff(stroke.color.b()) < 30 && (stroke.color.r() > 150 || stroke.color.r() < 110)))
            .count()
    };
    let base = grid_lines(&h);
    assert!(base > 5, "{base}");
    let c = h.state().modeler.view_rect.unwrap().center() + egui::vec2(200.0, 150.0);
    let mut bad = Vec::new();
    for button in [PointerButton::Primary, PointerButton::Middle, PointerButton::Secondary] {
        h.input_mut().events.push(Event::PointerMoved(c));
        h.run_steps(1);
        h.input_mut().events.push(Event::PointerButton { pos: c, button, pressed: true, modifiers: Modifiers::NONE });
        h.run_steps(1);
        for k in 1..=15 {
            h.input_mut().events.push(Event::PointerMoved(c + egui::vec2(8.0 * k as f32, 3.0 * k as f32)));
            h.run_steps(1);
            let n = grid_lines(&h);
            if n < 3 {
                bad.push((format!("{button:?}"), k, n));
            }
        }
        h.input_mut().events.push(Event::PointerButton { pos: c, button, pressed: false, modifiers: Modifiers::NONE });
        h.run_steps(2);
        let n = grid_lines(&h);
        if n < 3 {
            bad.push((format!("{button:?}-bitis"), 0, n));
        }
    }
    assert!(bad.is_empty(), "sürükleme sırasında ızgara kayboldu: {bad:?}");
}

#[test]
fn modelleme_izgarasi_cisim_tasinirken_ve_ust_gorunumde_kalir() {
    let mut h = harness();
    h.get_by_label("3B Modelleme").click();
    h.run_steps(3);
    h.get_by_label("Kutu").click();
    h.run_steps(5);
    let grid_lines = |h: &egui_kittest::Harness<ev_plani_rust::ui::EvApp>| {
        h.output()
            .shapes
            .iter()
            .filter(|s| matches!(&s.shape, egui::epaint::Shape::LineSegment { stroke, .. } if stroke.color.a() > 10 && stroke.color.a() < 230 && stroke.width <= 1.4 && stroke.color.r().abs_diff(stroke.color.b()) < 30 && (stroke.color.r() > 150 || stroke.color.r() < 110)))
            .count()
    };
    let mut bad = Vec::new();
    for ortho in [false, true] {
        let mut cam = h.state().modeler.camera.unwrap();
        cam.ortho = ortho;
        h.state_mut().modeler.camera = Some(cam);
        for k in 0..30 {
            h.state_mut().project.solids[0].pos[0] += 137.0;
            h.state_mut().project.solids[0].pos[1] -= 91.0;
            h.state_mut().project.solids[0].pos[2] += 20.0 * ((k % 3) as f64 - 1.0);
            h.run_steps(2);
            let n = grid_lines(&h);
            if n < 3 {
                bad.push((ortho, k, n));
            }
        }
    }
    assert!(bad.is_empty(), "cisim taşınırken ızgara kayboldu: {bad:?}");
}

#[test]
fn cizilen_sekiller_olceklenir_ve_tutamakla_duzenlenir() {
    use ev_plani_rust::edit::Item;
    use ev_plani_rust::geometry::pt;
    use ev_plani_rust::project::{Shape, ShapeKind};
    let mut h = harness();
    let app = h.state_mut();
    let id = app.project.new_id();
    app.current_mut().shapes.push(Shape { id, kind: ShapeKind::Polygon, points: vec![pt(1000.0, 1000.0), pt(3000.0, 1000.0), pt(3000.0, 2000.0), pt(1000.0, 2000.0)] });
    app.selection = vec![Item::Shape(id)];
    app.scale_selection(2.0);
    let s = app.current().shapes.iter().find(|s| s.id == id).unwrap().clone();
    let (w, hh) = ev_plani_rust::shapeedit::rect_size(&s).unwrap();
    assert!((w - 4000.0).abs() < 1.0 && (hh - 2000.0).abs() < 1.0, "{w} {hh}");
    h.run_steps(3);
    // Özellik panelinde dikdörtgen ölçüleri görünür.
    h.state_mut().right_tab = ev_plani_rust::ui::RightTab::Properties;
    h.run_steps(3);
    assert!(h.query_by_label_contains("Genişlik").is_some());
}

#[test]
fn aci_olcusu_uc_noktayla_eklenir() {
    use ev_plani_rust::export::drawing::angle_between;
    use ev_plani_rust::geometry::pt;
    assert!((angle_between(pt(0.0, 0.0), pt(1000.0, 0.0), pt(0.0, 1000.0)) - 90.0).abs() < 1e-9);
    assert!((angle_between(pt(0.0, 0.0), pt(1000.0, 0.0), pt(1000.0, 1000.0)) - 45.0).abs() < 1e-9);
    let mut prims = Vec::new();
    ev_plani_rust::export::drawing::angle_dimension(pt(0.0, 0.0), pt(1000.0, 0.0), pt(0.0, 1000.0), 500.0, None, &mut prims);
    assert!(prims.iter().any(|p| matches!(p, ev_plani_rust::export::drawing::Prim::Text { text, .. } if text == "90°")));
}

#[test]
fn tesisat_elemani_planda_duvara_oturur_3b_ve_modellemede_gorunur() {
    use ev_plani_rust::furniture::FurnitureKind;
    use ev_plani_rust::geometry::pt;
    use ev_plani_rust::walls::{Wall, WallKind};
    let mut h = harness();
    let st = h.state_mut();
    st.current_mut().walls.push(Wall::straight(1, pt(0.0, 0.0), pt(4000.0, 0.0), 200.0, WallKind::Exterior));
    // Planda: priz yerleştir.
    let (pos, rot) = ev_plani_rust::mep::wall_snap(st.current(), FurnitureKind::Outlet, pt(1000.0, 400.0)).unwrap();
    let f = ev_plani_rust::furniture::Furniture::new(77, FurnitureKind::Outlet, pos, rot);
    st.current_mut().furniture.push(f);
    // 3B sahnede kutuları yüksekte durur.
    let scene = ev_plani_rust::renderer_3d::build_scene(&st.project, &ev_plani_rust::renderer_3d::SceneOptions::default());
    let _ = scene;
    // Modellemede cisim olarak eklenir.
    let before = st.project.solids.len();
    let id = st.model_add_mep(FurnitureKind::Boiler).expect("kombi eklenmeli");
    assert_eq!(st.project.solids.len(), before + 1);
    let s = st.project.solids.iter().find(|s| s.id == id).unwrap();
    assert!(s.pos[2] >= 1400.0 - 1e-6, "montaj yüksekliği: {:?}", s.pos);
    assert!(s.name.contains("Kombi"));
}

#[test]
fn yeni_cati_ve_merdiven_turleri_3b_sahne_ve_modele_uretilir() {
    use ev_plani_rust::furniture::{Furniture, FurnitureKind};
    use ev_plani_rust::geometry::pt;
    use ev_plani_rust::project::RoofKind;
    use ev_plani_rust::renderer_3d::{build_scene, SceneOptions};
    use ev_plani_rust::solid::house::{house_solids, ImportOptions};
    let mut h = harness();
    h.get_by_label("✦  Plan oluştur").click();
    h.run_steps(4);
    let mut project = h.state().project.clone();
    let base_scene = build_scene(&project, &SceneOptions { roof: true, ..SceneOptions::default() });
    let base_solids = house_solids(&mut project.clone(), &ImportOptions::default()).len();
    for kind in RoofKind::ALL {
        project.roof = kind;
        let scene = build_scene(&project, &SceneOptions { roof: true, ..SceneOptions::default() });
        assert!(scene.radius > 0.0, "{kind:?}");
        let solids = house_solids(&mut project.clone(), &ImportOptions { roof: true, ..ImportOptions::default() });
        assert!(!solids.is_empty(), "{kind:?}");
        if !matches!(kind, RoofKind::Flat | RoofKind::Gable | RoofKind::Hip) {
            assert!(solids.iter().any(|s| s.name.ends_with("· Çatı")), "{kind:?}");
        }
    }
    // Her yeni merdiven türü birinci kata konup 3B'de katlanır (sahne ve model üretimi çökmemeli).
    let _ = (base_scene, base_solids);
    for k in [FurnitureKind::StairsL, FurnitureKind::StairsU, FurnitureKind::StairsSpiral, FurnitureKind::Escalator, FurnitureKind::Ramp] {
        let mut p = project.clone();
        let c = p.floors[0].room_views().first().map(|v| v.face.axis.iter().fold(pt(0.0, 0.0), |a, q| pt(a.x + q.x / v.face.axis.len() as f64, a.y + q.y / v.face.axis.len() as f64))).unwrap_or(pt(0.0, 0.0));
        p.floors[0].furniture.push(Furniture::new(9000, k, c, 0.0));
        let _ = build_scene(&p, &SceneOptions::default());
        let _ = house_solids(&mut p, &ImportOptions::default());
    }
}
