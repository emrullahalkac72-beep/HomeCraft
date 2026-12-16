use ev_plani_rust::{assistant, constraints, export, planner, project::Project, renderer_3d as r3};
use std::path::PathBuf;
fn main() {
    let dir = PathBuf::from(std::env::args().nth(1).unwrap_or("demo_out".into()));
    std::fs::create_dir_all(&dir).unwrap();
    let cmd = std::env::args().nth(2).unwrap_or("150 m² tek katlı ev oluştur. 3 yatak odası, geniş salon, ayrı mutfak, 2 banyo, 1 WC, çamaşır odası ve teras olsun. Salon bahçeye baksın.".into());
    let mut p = Project::default();
    p.name = "Örnek Proje — Şişli Evi".into();
    let parsed = assistant::parse(&cmd, &p.input);
    p.input = parsed.input;
    let input = p.input.clone();
    let res = planner::generate(&input, 4, &mut || p.new_id()).unwrap();
    println!("uyarılar: {:?}", res.warnings);
    for (n, a) in res.alternatives.iter().enumerate() {
        p.floors = a.floors.clone();
        println!("{} puan {:.0} {:?}", a.title, a.score.total, a.warnings);
        for i in constraints::analyze(&p) { println!("   {:?} {}", i.severity, i.message); }
        let opt = export::SheetOptions::from_project(&p);
        export::export_image(&p, 0, &opt, 110.0, &dir.join(format!("alt{}.png", n + 1))).unwrap();
    }
    p.floors = res.alternatives[0].floors.clone();
    let opt = export::SheetOptions::from_project(&p);
    export::export_pdf(&p, &opt, &dir.join("plan.pdf")).unwrap();
    export::export_svg(&p, 0, &opt, &dir.join("plan.svg")).unwrap();
    export::export_dxf(&p, 0, &opt, &dir.join("plan.dxf")).unwrap();
    export::export_csv(&p, &dir.join("maliyet.csv")).unwrap();
    p.save(&dir.join("ornek.evplan")).unwrap();
    for (name, roof) in [("3d_ic.png", false), ("3d_cati.png", true)] {
        let s = r3::build_scene(&p, &r3::SceneOptions { roof, ..Default::default() });
        let img = r3::render(&s, &r3::Camera::orbit(&s), 1100, 750);
        export::raster::save_rgba(&dir.join(name), &img.rgba, 1100, 750).unwrap();
    }
}
