//! Tesisat elemanları: elektrik, su, klima ve doğalgaz.
//! Elemanlar `Furniture` olarak saklanır (2B sembol, 3B kutular, seçme/taşıma/silme hazır);
//! zeminden yükseklikleri `Furniture::z` alanındadır.

use crate::furniture::{Box3, Furniture, FurnitureKind as K, Glyph};
use crate::geometry::*;

pub const ELECTRIC: &str = "Elektrik tesisatı";
pub const WATER: &str = "Su tesisatı";
pub const HVAC: &str = "Klima / havalandırma";
pub const GAS: &str = "Doğalgaz tesisatı";

pub const KINDS: [K; 15] = [
    K::Outlet,
    K::Switch,
    K::CeilingLight,
    K::ElectricPanel,
    K::Faucet,
    K::WaterMeter,
    K::WaterHeater,
    K::WaterValve,
    K::AcIndoor,
    K::AcOutdoor,
    K::Vent,
    K::GasMeter,
    K::Boiler,
    K::Radiator,
    K::GasValve,
];

pub const CATEGORIES: [&str; 4] = [ELECTRIC, WATER, HVAC, GAS];

pub fn label(k: K) -> &'static str {
    match k {
        K::Outlet => "Priz",
        K::Switch => "Anahtar",
        K::CeilingLight => "Tavan armatürü",
        K::ElectricPanel => "Sigorta panosu",
        K::Faucet => "Musluk / batarya",
        K::WaterMeter => "Su sayacı",
        K::WaterHeater => "Termosifon",
        K::WaterValve => "Su vanası",
        K::AcIndoor => "Split klima (iç ünite)",
        K::AcOutdoor => "Klima dış ünite",
        K::Vent => "Menfez / difüzör",
        K::GasMeter => "Doğalgaz sayacı",
        K::Boiler => "Kombi",
        K::Radiator => "Petek (radyatör)",
        K::GasValve => "Doğalgaz vanası",
        _ => "",
    }
}

pub fn category(k: K) -> &'static str {
    match k {
        K::Outlet | K::Switch | K::CeilingLight | K::ElectricPanel => ELECTRIC,
        K::Faucet | K::WaterMeter | K::WaterHeater | K::WaterValve => WATER,
        K::AcIndoor | K::AcOutdoor | K::Vent => HVAC,
        _ => GAS,
    }
}

/// (genişlik, derinlik, yükseklik) mm.
pub fn size(k: K) -> (f64, f64, f64) {
    match k {
        K::Outlet | K::Switch => (80.0, 40.0, 80.0),
        K::CeilingLight => (320.0, 320.0, 70.0),
        K::ElectricPanel => (400.0, 120.0, 500.0),
        K::Faucet => (120.0, 160.0, 160.0),
        K::WaterMeter => (220.0, 150.0, 220.0),
        K::WaterHeater => (420.0, 380.0, 800.0),
        K::WaterValve => (110.0, 110.0, 110.0),
        K::AcIndoor => (900.0, 220.0, 300.0),
        K::AcOutdoor => (800.0, 350.0, 600.0),
        K::Vent => (600.0, 600.0, 80.0),
        K::GasMeter => (260.0, 200.0, 300.0),
        K::Boiler => (400.0, 300.0, 700.0),
        K::Radiator => (1000.0, 100.0, 600.0),
        K::GasValve => (120.0, 120.0, 120.0),
        _ => (100.0, 100.0, 100.0),
    }
}

/// Zeminden alt kenara varsayılan yükseklik (mm).
pub fn mount(k: K) -> f64 {
    match k {
        K::Outlet => 300.0,
        K::Switch => 1100.0,
        K::CeilingLight => 2750.0,
        K::ElectricPanel => 1500.0,
        K::Faucet => 1000.0,
        K::WaterMeter => 1000.0,
        K::WaterHeater => 1300.0,
        K::WaterValve => 300.0,
        K::AcIndoor => 2100.0,
        K::AcOutdoor => 0.0,
        K::Vent => 2800.0,
        K::GasMeter => 1200.0,
        K::Boiler => 1400.0,
        K::Radiator => 150.0,
        K::GasValve => 1500.0,
        _ => 0.0,
    }
}

/// Duvara yaslanan eleman mı (yerleştirirken en yakın duvara oturur).
pub fn wall_mounted(k: K) -> bool {
    !matches!(k, K::CeilingLight | K::Vent | K::AcOutdoor)
}

pub fn color(k: K) -> [u8; 3] {
    match category(k) {
        ELECTRIC => [214, 70, 52],
        WATER => [52, 118, 214],
        HVAC => [96, 176, 208],
        _ => [236, 186, 28],
    }
}

/// 2B sembol (w×d kutusu içinde).
pub fn glyphs(f: &Furniture) -> Vec<Glyph> {
    let (w, d) = (f.w, f.d);
    let at = |x: f64, y: f64| pt((x - 0.5) * w, (y - 0.5) * d);
    let rect = |x0, y0, x1, y1| Glyph::Poly(vec![at(x0, y0), at(x1, y0), at(x1, y1), at(x0, y1)], true);
    let line = |x0, y0, x1, y1| Glyph::Line(at(x0, y0), at(x1, y1));
    let circle = |x: f64, y: f64, r: f64| Glyph::Circle(at(x, y), r * w.min(d).max(60.0));
    let mut g = vec![rect(0.0, 0.0, 1.0, 1.0)];
    match f.kind {
        K::Outlet => g.extend([circle(0.3, 0.55, 0.12), circle(0.7, 0.55, 0.12)]),
        K::Switch => g.extend([line(0.2, 0.9, 0.8, 0.2), circle(0.5, 0.55, 0.1)]),
        K::CeilingLight => {
            g.clear();
            g.extend([circle(0.5, 0.5, 0.5), line(0.15, 0.15, 0.85, 0.85), line(0.85, 0.15, 0.15, 0.85)]);
        }
        K::ElectricPanel => g.extend([line(0.0, 0.0, 1.0, 1.0), line(1.0, 0.0, 0.0, 1.0)]),
        K::Faucet => g.extend([circle(0.5, 0.5, 0.3), line(0.5, 0.5, 0.5, 1.0)]),
        K::WaterMeter => g.extend([circle(0.5, 0.5, 0.35), line(0.5, 0.5, 0.5, 0.25)]),
        K::WaterHeater => {
            g.clear();
            g.extend([circle(0.5, 0.5, 0.5), line(0.2, 0.5, 0.8, 0.5)]);
        }
        K::WaterValve | K::GasValve => g.extend([line(0.0, 0.0, 1.0, 1.0), line(1.0, 0.0, 0.0, 1.0)]),
        K::AcIndoor => g.extend([line(0.0, 0.55, 1.0, 0.55), line(0.1, 0.8, 0.9, 0.8)]),
        K::AcOutdoor => g.extend([circle(0.5, 0.5, 0.4), line(0.5, 0.1, 0.5, 0.9), line(0.1, 0.5, 0.9, 0.5)]),
        K::Vent => g.extend([line(0.0, 0.0, 1.0, 1.0), line(1.0, 0.0, 0.0, 1.0), rect(0.2, 0.2, 0.8, 0.8)]),
        K::GasMeter => g.extend([circle(0.5, 0.5, 0.3), line(0.1, 0.5, 0.9, 0.5)]),
        K::Boiler => g.extend([circle(0.5, 0.5, 0.3), line(0.0, 0.2, 1.0, 0.2)]),
        K::Radiator => {
            for i in 1..8 {
                let x = i as f64 / 8.0;
                g.push(line(x, 0.1, x, 0.9));
            }
        }
        _ => {}
    }
    g
}

/// 3B kutular (yerel, w×d kutusunun merkezine göre; z mm cinsinden yüksekliğe oranlı değil, 0..h).
pub fn boxes(f: &Furniture) -> Vec<Box3> {
    let (w, d, h) = (f.w, f.d, f.h);
    let b = |x0: f64, y0: f64, x1: f64, y1: f64, z0: f64, z1: f64, c: [u8; 3]| -> Box3 { ([(x0 - 0.5) * w, (y0 - 0.5) * d, (x1 - 0.5) * w, (y1 - 0.5) * d], z0 * h, z1 * h, c) };
    let white = [238, 240, 242];
    let dark = [60, 64, 70];
    let steel = [176, 184, 190];
    let col = color(f.kind);
    match f.kind {
        K::Outlet => vec![b(0.0, 0.0, 1.0, 1.0, 0.0, 1.0, white), b(0.15, 0.9, 0.35, 1.0, 0.4, 0.6, dark), b(0.65, 0.9, 0.85, 1.0, 0.4, 0.6, dark)],
        K::Switch => vec![b(0.0, 0.0, 1.0, 1.0, 0.0, 1.0, white), b(0.3, 0.9, 0.7, 1.0, 0.2, 0.8, [200, 204, 208])],
        K::CeilingLight => vec![b(0.0, 0.0, 1.0, 1.0, 0.0, 0.35, steel), b(0.1, 0.1, 0.9, 0.9, 0.0, 0.2, [255, 244, 190])],
        K::ElectricPanel => vec![b(0.0, 0.0, 1.0, 1.0, 0.0, 1.0, [200, 204, 208]), b(0.06, 0.9, 0.94, 1.0, 0.05, 0.95, [150, 156, 162]), b(0.1, 0.95, 0.9, 1.0, 0.7, 0.76, col)],
        K::Faucet => vec![b(0.3, 0.0, 0.7, 0.3, 0.3, 0.7, steel), b(0.4, 0.2, 0.6, 1.0, 0.45, 0.6, steel), b(0.4, 0.8, 0.6, 1.0, 0.1, 0.5, steel), b(0.0, 0.1, 0.3, 0.3, 0.45, 0.6, col)],
        K::WaterMeter => vec![b(0.1, 0.0, 0.9, 1.0, 0.1, 0.9, [196, 150, 82]), b(0.25, 0.7, 0.75, 1.0, 0.25, 0.75, white), b(0.0, 0.3, 0.1, 0.7, 0.4, 0.6, steel), b(0.9, 0.3, 1.0, 0.7, 0.4, 0.6, steel)],
        K::WaterHeater => vec![b(0.05, 0.05, 0.95, 0.95, 0.0, 1.0, white), b(0.3, 0.9, 0.7, 1.0, 0.8, 0.9, col)],
        K::WaterValve => vec![b(0.2, 0.2, 0.8, 0.8, 0.0, 0.55, steel), b(0.0, 0.4, 1.0, 0.6, 0.55, 0.7, col), b(0.45, 0.45, 0.55, 0.55, 0.55, 1.0, steel)],
        K::GasValve => vec![b(0.2, 0.2, 0.8, 0.8, 0.0, 0.55, [196, 150, 82]), b(0.0, 0.4, 1.0, 0.6, 0.55, 0.7, col), b(0.45, 0.45, 0.55, 0.55, 0.55, 1.0, col)],
        K::AcIndoor => vec![b(0.0, 0.0, 1.0, 1.0, 0.0, 1.0, white), b(0.05, 0.5, 0.95, 1.0, 0.0, 0.2, [210, 220, 226]), b(0.05, 0.95, 0.95, 1.0, 0.75, 0.85, col)],
        K::AcOutdoor => vec![b(0.0, 0.0, 1.0, 1.0, 0.0, 1.0, [214, 218, 220]), b(0.12, 0.92, 0.88, 1.0, 0.1, 0.9, [140, 146, 150]), b(0.05, 0.05, 0.95, 0.95, 0.9, 1.0, steel)],
        K::Vent => vec![b(0.0, 0.0, 1.0, 1.0, 0.0, 0.4, white), b(0.1, 0.1, 0.9, 0.9, 0.0, 0.2, [196, 204, 210]), b(0.3, 0.3, 0.7, 0.7, 0.0, 0.1, col)],
        K::GasMeter => vec![b(0.0, 0.0, 1.0, 1.0, 0.0, 0.75, col), b(0.2, 0.9, 0.8, 1.0, 0.3, 0.6, white), b(0.1, 0.1, 0.3, 0.4, 0.75, 1.0, steel), b(0.7, 0.1, 0.9, 0.4, 0.75, 1.0, steel)],
        K::Boiler => vec![b(0.0, 0.0, 1.0, 1.0, 0.0, 1.0, white), b(0.1, 0.95, 0.5, 1.0, 0.65, 0.85, [40, 60, 90]), b(0.6, 0.95, 0.7, 1.0, 0.7, 0.8, col), b(0.1, 0.3, 0.2, 0.5, -0.12, 0.0, col), b(0.4, 0.3, 0.5, 0.5, -0.12, 0.0, steel), b(0.75, 0.3, 0.85, 0.5, -0.12, 0.0, steel)],
        K::Radiator => {
            let mut v = vec![b(0.0, 0.0, 1.0, 1.0, 0.0, 0.08, white)];
            for i in 0..10 {
                let x = i as f64 / 10.0;
                v.push(b(x + 0.01, 0.0, x + 0.09, 1.0, 0.08, 0.92, white));
            }
            v.push(b(0.0, 0.0, 1.0, 1.0, 0.92, 1.0, white));
            v
        }
        _ => vec![b(0.0, 0.0, 1.0, 1.0, 0.0, 1.0, col)],
    }
}

/// Noktaya en yakın duvara oturan konum ve dönüş (derece). Duvara uzaksa `None`.
pub fn wall_snap(floor: &crate::project::Floor, kind: K, p: Pt) -> Option<(Pt, f64)> {
    if !wall_mounted(kind) {
        return None;
    }
    let (_, d, _) = size(kind);
    let mut best: Option<(f64, &crate::walls::Wall, f64)> = None;
    for w in &floor.walls {
        let (off, dist) = w.project(p);
        if best.is_none_or(|b| dist < b.0) {
            best = Some((dist, w, off));
        }
    }
    let (dist, w, off) = best?;
    if dist > w.thickness / 2.0 + 700.0 {
        return None;
    }
    let on = w.point_at(off);
    let t = w.tangent_at(off);
    // Tıklanan tarafın duvar yüzü; tam eksendeyse +perp tarafı.
    let side = if (p - on).dot(t.perp()) >= 0.0 { 1.0 } else { -1.0 };
    let n = t.perp() * side;
    let pos = on + n * (w.thickness / 2.0 + d / 2.0);
    Some((pos, n.y.atan2(n.x).to_degrees() - 90.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::walls::{Wall, WallKind};

    #[test]
    fn tum_elemanlarin_sembolu_kutusu_ve_etiketi_var() {
        for k in KINDS {
            let f = Furniture::new(1, k, pt(0.0, 0.0), 0.0);
            assert!(!label(k).is_empty() && CATEGORIES.contains(&category(k)), "{k:?}");
            assert!(f.glyphs().len() >= 2 || k == K::Switch || k == K::Outlet, "{k:?}");
            let boxes = f.boxes();
            assert!(!boxes.is_empty());
            assert!(boxes.iter().all(|b| b.2 >= b.1), "{k:?}");
            assert!(k.is_mep());
        }
    }

    #[test]
    fn duvara_yaslanir_ve_yuksekte_durur() {
        let mut floor = crate::project::Floor::default();
        floor.walls.push(Wall::straight(1, pt(0.0, 0.0), pt(4000.0, 0.0), 200.0, WallKind::Exterior));
        let (pos, rot) = wall_snap(&floor, K::Outlet, pt(1500.0, 500.0)).unwrap();
        // Duvarın +y yüzünde: eksen y=0, kalınlık/2=100, derinlik/2=20.
        assert!((pos.y - 120.0).abs() < 1e-6 && (pos.x - 1500.0).abs() < 1e-6, "{pos:?}");
        let f = Furniture::new(2, K::Outlet, pos, rot);
        assert!((f.world(pt(0.0, 20.0)).y - 140.0).abs() < 1e-6, "ön yüz duvardan uzağa bakmalı");
        assert_eq!(f.z, 300.0);
        assert!(wall_snap(&floor, K::Outlet, pt(1500.0, 5000.0)).is_none());
        assert!(wall_snap(&floor, K::CeilingLight, pt(1500.0, 500.0)).is_none());
    }
}
