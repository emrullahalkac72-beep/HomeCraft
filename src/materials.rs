//! Metraj: duvar, beton, yüzey, kaplama, çatı ve doğrama miktarları.

use crate::cost::CostSettings;
use crate::doors_windows::OpeningKind;
use crate::furniture::FurnitureKind;
use crate::geometry::*;
use crate::project::{floor_name, FloorMaterial, Project, RoofKind, RoomKind, WallFinish};
use crate::walls::WallKind;

#[derive(Clone, Debug)]
pub struct Qty {
    pub key: &'static str,
    pub category: &'static str,
    pub name: &'static str,
    pub unit: &'static str,
    pub qty: f64,
    pub wasteable: bool,
}

#[derive(Clone, Debug)]
pub struct OpeningRow {
    pub code: String,
    pub floor: String,
    pub kind: OpeningKind,
    pub width: f64,
    pub height: f64,
    pub sill: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Takeoff {
    pub items: Vec<Qty>,
    pub openings: Vec<OpeningRow>,
    /// (tür, duvar uzunluğu m, net duvar yüzü alanı m²)
    pub walls: Vec<(WallKind, f64, f64)>,
    /// Kapalı mekânların net alanı (m²).
    pub net_area: f64,
    /// Dış duvar dış yüzüne göre brüt kapalı alan (m²).
    pub gross_area: f64,
    pub assumptions: Vec<String>,
}

impl Takeoff {
    pub fn get(&self, key: &str) -> f64 {
        self.items.iter().find(|q| q.key == key).map_or(0.0, |q| q.qty)
    }
}

/// Katın kapalı alan bilgisi: (net m², brüt m², kapalı alanı saran dikdörtgen).
pub fn floor_areas(floor: &crate::project::Floor) -> (f64, f64, Bounds) {
    let mut net = 0.0;
    let mut gross = 0.0;
    let mut bb = Bounds::empty();
    for v in floor.room_views() {
        if v.kind().outdoor() || v.kind() == RoomKind::Garage {
            continue;
        }
        net += v.area() / 1e6;
        gross += area(&v.face.axis) / 1e6;
        v.face.axis.iter().for_each(|p| bb.add(*p));
    }
    // Dış duvarın eksen dışında kalan yarısı.
    let ext: f64 = floor.walls.iter().filter(|w| w.kind == WallKind::Exterior).map(|w| w.length() * w.thickness / 2.0).sum();
    (net, gross + ext / 1e6, bb)
}

/// Her blok için en üst katı: (kat, kapalı brüt m², kapalı alanı saran dikdörtgen).
pub fn roofs(p: &Project) -> Vec<(usize, f64, Bounds)> {
    let blocks: std::collections::BTreeSet<u32> = p.floors.iter().flat_map(|f| f.rooms.iter().map(|r| r.block)).filter(|b| *b > 0).collect();
    let last = p.floors.len().saturating_sub(1);
    if blocks.is_empty() {
        return p.floors.last().map(|f| { let (_, gross, bb) = floor_areas(f); vec![(last, gross, bb)] }).unwrap_or_default();
    }
    blocks
        .into_iter()
        .filter_map(|b| {
            let i = p.floors.iter().rposition(|f| f.rooms.iter().any(|r| r.block == b))?;
            let (mut gross, mut bb) = (0.0, Bounds::empty());
            for v in p.floors[i].room_views() {
                if v.room.is_some_and(|r| r.block == b) && !v.kind().outdoor() {
                    // Eksen alanı; dış duvar yarım kalınlığı için küçük pay.
                    gross += area(&v.face.axis) / 1e6 * 1.02;
                    v.face.axis.iter().for_each(|p| bb.add(*p));
                }
            }
            Some((i, gross, bb))
        })
        .collect()
}

pub fn takeoff(p: &Project, s: &CostSettings) -> Takeoff {
    let h = p.settings.wall_height;
    let mut t = Takeoff::default();
    let mut wall_area = [0.0f64; 4];
    let mut wall_len = [0.0f64; 4];
    let mut wall_vol = [0.0f64; 4];
    let (mut plaster, mut facade, mut paint, mut wall_tile, mut wallpaper, mut wood) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    let mut floors = [0.0f64; 6];
    let mut screed = 0.0;
    let (mut col_vol, mut beam_vol) = (0.0, 0.0);
    let mut doors = [0u32; 5];
    let mut window_area = 0.0;
    let mut counters = [0u32; 2];
    let mut ground_gross = 0.0;
    let mut slab_area = 0.0;

    for (fi, floor) in p.floors.iter().enumerate() {
        let (net, gross, _) = floor_areas(floor);
        t.net_area += net;
        t.gross_area += gross;
        slab_area += gross;
        if fi == 0 {
            ground_gross = gross;
        }
        for w in &floor.walls {
            let k = WallKind::ALL.iter().position(|x| *x == w.kind).unwrap_or(0);
            let holes: f64 = floor.openings.iter().filter(|o| o.wall == w.id).map(|o| o.width * o.height.min(h)).sum();
            let height = w.kind.fixed_height().unwrap_or(h);
            let face = (w.length() * height - holes).max(0.0);
            wall_len[k] += w.length() / 1000.0;
            wall_area[k] += face / 1e6;
            wall_vol[k] += face * w.thickness / 1e9;
            match w.kind {
                WallKind::Exterior => {
                    facade += face / 1e6;
                    plaster += face / 1e6;
                }
                WallKind::Interior => plaster += 2.0 * face / 1e6,
                WallKind::Railing | WallKind::Garden => {}
            }
        }
        for v in floor.room_views() {
            let a = v.area() / 1e6;
            let (finish, material) = v.room.map_or((WallFinish::Paint, FloorMaterial::Parquet), |r| (r.wall_finish, r.floor_material));
            let m = FloorMaterial::ALL.iter().position(|x| *x == material).unwrap_or(0);
            floors[m] += a;
            if v.kind().outdoor() {
                continue;
            }
            screed += a;
            // Oda iç yüzeyi: çevre × yükseklik − bu odaya bakan açıklıklar.
            let holes: f64 = floor
                .openings
                .iter()
                .filter_map(|o| {
                    let w = floor.wall(o.wall)?;
                    let n = w.tangent_at(o.offset).perp() * (w.thickness / 2.0 + 60.0);
                    let c = o.center(w);
                    (point_in_polygon(c + n, &v.face.net) || point_in_polygon(c - n, &v.face.net)).then_some(o.width * o.height.min(h))
                })
                .sum();
            let surface = ((perimeter(&v.face.net) * h - holes) / 1e6).max(0.0);
            match finish {
                WallFinish::Paint => paint += surface,
                WallFinish::Tile => wall_tile += surface,
                WallFinish::Wallpaper => wallpaper += surface,
                WallFinish::Wood => wood += surface,
            }
            paint += a; // tavan
        }
        for o in &floor.openings {
            let slot = match o.kind {
                OpeningKind::EntranceDoor => Some(0),
                OpeningKind::SingleDoor => Some(1),
                OpeningKind::DoubleDoor => Some(2),
                OpeningKind::SlidingDoor => Some(3),
                OpeningKind::BalconyDoor => Some(4),
                _ => None,
            };
            if let Some(i) = slot {
                doors[i] += 1;
            }
            if o.kind.is_window() {
                window_area += o.width * o.height / 1e6;
            }
            if o.kind != OpeningKind::Passage {
                let i = usize::from(o.kind.is_window());
                counters[i] += 1;
                t.openings.push(OpeningRow {
                    code: format!("{}{:02}", if i == 1 { "P" } else { "K" }, counters[i]),
                    floor: floor_name(fi),
                    kind: o.kind,
                    width: o.width,
                    height: o.height,
                    sill: o.sill,
                });
            }
        }
        for f in &floor.furniture {
            match f.kind {
                FurnitureKind::Column => col_vol += f.w * f.d * h / 1e9,
                FurnitureKind::Beam => beam_vol += f.w * f.d * f.h / 1e9,
                _ => {}
            }
        }
    }

    let mut estimated_frame = false;
    if col_vol == 0.0 {
        // Kolon çizilmediyse: her ~15 m² için bir 30×30 kolon varsayımı.
        col_vol = (t.gross_area / 15.0).ceil() * 0.09 * h / 1000.0;
        estimated_frame = true;
    }
    if beam_vol == 0.0 {
        beam_vol = (wall_len[0] + wall_len[1] * 0.5) * 0.25 * 0.4;
        estimated_frame = true;
    }
    // Üst döşemeler + tavan döşemesi + temel.
    let concrete = slab_area * s.slab_thickness / 1000.0 + ground_gross * s.foundation_thickness / 1000.0 + col_vol + beam_vol;
    let pitch = p.roof_pitch.clamp(0.0, 60.0).to_radians();
    let top: f64 = roofs(p).iter().map(|r| r.1).sum();
    let roof = match p.roof {
        RoofKind::Flat => top,
        _ => top / pitch.cos().max(0.3) * 1.12,
    };

    let mut add = |key, category, name, unit, qty: f64, wasteable| {
        if qty > 0.0005 {
            t.items.push(Qty { key, category, name, unit, qty, wasteable });
        }
    };
    let block = 0.60 * 0.25;
    add("beton", "Kaba yapı", "Beton (temel, döşeme, kolon, kiriş)", "m³", concrete, true);
    add("demir", "Kaba yapı", "İnşaat demiri (tahmini)", "kg", concrete * s.rebar_kg_m3, true);
    add("blok_dis", "Duvar", "Dış duvar gazbeton bloğu 60×25×25", "adet", (wall_area[0] / block).ceil(), true);
    add("blok_ic", "Duvar", "İç duvar gazbeton bloğu 60×25×10", "adet", (wall_area[1] / block).ceil(), true);
    add("siva", "Yüzey", "Sıva", "m²", plaster, true);
    add("dis_cephe", "Yüzey", "Dış cephe yalıtım ve kaplama", "m²", facade, true);
    add("boya", "Yüzey", "Boya (duvar + tavan)", "m²", paint, true);
    add("duvar_seramik", "Yüzey", "Duvar seramiği", "m²", wall_tile, true);
    add("duvar_kagidi", "Yüzey", "Duvar kâğıdı", "m²", wallpaper, true);
    add("ahsap_kaplama", "Yüzey", "Ahşap duvar kaplaması", "m²", wood, true);
    add("sap", "Zemin", "Şap", "m²", screed, true);
    for (i, (key, name)) in [("parke", "Parke"), ("seramik", "Zemin seramiği"), ("mermer", "Mermer"), ("hali", "Halı"), ("beton_zemin", "Beton zemin kaplaması"), ("deck", "Ahşap deck")].into_iter().enumerate() {
        add(key, "Zemin", name, "m²", floors[i], true);
    }
    add("cati", "Çatı", "Çatı kaplaması ve taşıyıcısı", "m²", roof, true);
    add("cati_yalitim", "Çatı", "Çatı ısı/su yalıtımı", "m²", roof, true);
    add("korkuluk", "Doğrama", "Korkuluk", "m", wall_len[2], true);
    add("site_duvari", "Dış çevre", "Site (bahçe) duvarı, 1,8 m", "m", wall_len[3], true);
    let site_area = |k: FurnitureKind| p.floors.iter().flat_map(|f| f.furniture.iter()).filter(|x| x.kind == k).map(|x| x.w * x.d / 1e6).sum::<f64>();
    add("parke_tasi", "Dış çevre", "Parke taşı döşemesi", "m²", site_area(FurnitureKind::Paving) + site_area(FurnitureKind::Parking), true);
    add("cim", "Dış çevre", "Çim kaplama", "m²", site_area(FurnitureKind::Lawn), true);
    add("havuz", "Dış çevre", "Havuz", "m²", site_area(FurnitureKind::Pool), false);
    let site_count = |k: FurnitureKind| p.floors.iter().flat_map(|f| f.furniture.iter()).filter(|x| x.kind == k).count() as f64;
    add("kamelya", "Dış çevre", "Kamelya", "adet", site_count(FurnitureKind::Gazebo), false);
    add("agac", "Dış çevre", "Ağaç", "adet", site_count(FurnitureKind::Tree), false);
    add("kapi_dis", "Doğrama", "Dış (çelik) kapı", "adet", doors[0] as f64, false);
    add("kapi_ic", "Doğrama", "İç kapı", "adet", doors[1] as f64, false);
    add("kapi_cift", "Doğrama", "Çift kanatlı kapı", "adet", doors[2] as f64, false);
    add("kapi_surgulu", "Doğrama", "Sürgülü kapı", "adet", doors[3] as f64, false);
    add("kapi_balkon", "Doğrama", "Balkon kapısı", "adet", doors[4] as f64, false);
    add("pencere", "Doğrama", "PVC pencere (ısıcamlı)", "m²", window_area, false);
    add("iscilik_kaba", "İşçilik", "Kaba inşaat işçiliği", "m²", t.gross_area, false);
    add("iscilik_ince", "İşçilik", "İnce işler işçiliği", "m²", t.gross_area, false);
    add("tesisat", "İşçilik", "Elektrik + sıhhi tesisat (götürü, tahmini)", "m²", t.gross_area, false);

    t.walls = WallKind::ALL.iter().enumerate().map(|(i, k)| (*k, wall_len[i], wall_area[i])).collect();
    let _ = wall_vol;
    t.assumptions = vec![
        format!("Duvar yüksekliği {:.2} m; kapı/pencere boşlukları duvar alanından düşülmüştür.", h / 1000.0),
        format!("Döşeme kalınlığı {:.0} mm, radye temel {:.0} mm, donatı {:.0} kg/m³.", s.slab_thickness, s.foundation_thickness, s.rebar_kg_m3),
        "Gazbeton blok yüzü 60×25 cm kabul edilmiştir.".into(),
        format!("Fire oranı %{:.1} (kapı, pencere ve işçiliğe uygulanmaz).", s.waste_pct),
        format!("Çatı: {} (eğim {:.0}°), saçak payı %12.", p.roof.label(), if p.roof == RoofKind::Flat { 0.0 } else { p.roof_pitch }),
    ];
    if estimated_frame {
        t.assumptions.push("TAHMİN: Kolon/kiriş çizilmediği için betonarme iskelet miktarı yaklaşık varsayımla hesaplanmıştır; statik projeye dayanmaz.".into());
    }
    t.assumptions.push("Tesisat ve demir miktarları teknik proje olmadan yapılan tahminlerdir.".into());
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Room;
    use crate::walls::Wall;

    #[test]
    fn tek_oda_metraji() {
        let mut p = Project::default();
        let pts = [pt(0.0, 0.0), pt(5000.0, 0.0), pt(5000.0, 4000.0), pt(0.0, 4000.0)];
        for i in 0..4 {
            let id = p.new_id();
            p.floors[0].walls.push(Wall { id, a: pts[i], b: pts[(i + 1) % 4], thickness: 200.0, kind: WallKind::Exterior, bulge: 0.0, look_a: None, look_b: None });
        }
        let id = p.new_id();
        p.floors[0].rooms.push(Room::new(id, "Salon", RoomKind::Living, pt(2500.0, 2000.0)));
        let t = takeoff(&p, &CostSettings::default());
        assert!((t.net_area - 4.8 * 3.8).abs() < 0.01, "{}", t.net_area);
        assert!((t.get("parke") - 4.8 * 3.8).abs() < 0.01);
        assert!((t.gross_area - (20.0 + 1.8)).abs() < 0.05, "{}", t.gross_area);
        assert!((t.walls[0].2 - 18.0 * 2.8).abs() < 0.01);
        let mut s = CostSettings { waste_pct: 0.0, vat_pct: 0.0, contingency_pct: 0.0, ..Default::default() };
        s.prices.insert("parke".into(), 100.0);
        let r = crate::cost::compute(&t, &s);
        let parke = r.lines.iter().find(|l| l.key == "parke").unwrap();
        assert!((parke.total - 1824.0).abs() < 0.5);
    }
}
