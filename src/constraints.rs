//! Yerleşim ve mimari kural denetimi (erişilebilirlik, geçişler, çakışmalar).

use crate::doors_windows::{placement_error, OpeningKind};
use crate::furniture::FurnitureKind;
use crate::geometry::*;
use crate::project::{floor_name, Floor, Project, RoomKind};

pub const DISCLAIMER: &str = "Bu rapor yalnızca geometrik ve işlevsel ön kontroldür. Yapısal güvenlik, deprem, yangın, tesisat ve imar mevzuatı uygunluğu doğrulanmamıştır; yetkili uzman incelemesinin yerine geçmez.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Severity::Error => "Hata",
            Severity::Warning => "Uyarı",
            Severity::Info => "Bilgi",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Issue {
    pub severity: Severity,
    pub floor: usize,
    pub message: String,
    pub pos: Option<Pt>,
}

fn min_area(kind: RoomKind) -> f64 {
    match kind {
        RoomKind::Living => 12.0,
        RoomKind::Kitchen => 5.0,
        RoomKind::Bedroom => 7.0,
        RoomKind::MasterBedroom => 9.0,
        RoomKind::Bathroom => 3.0,
        RoomKind::Wc => 1.2,
        RoomKind::Study => 5.0,
        _ => 0.0,
    }
}

pub fn analyze(project: &Project) -> Vec<Issue> {
    analyze_floors(&project.floors)
}

pub fn analyze_floors(floors: &[Floor]) -> Vec<Issue> {
    let mut out = Vec::new();
    for (i, f) in floors.iter().enumerate() {
        analyze_floor(f, i, floors.len(), &mut out);
    }
    out.sort_by_key(|i| (i.severity, i.floor));
    out
}

fn analyze_floor(floor: &Floor, index: usize, floor_count: usize, out: &mut Vec<Issue>) {
    let mut push = |severity, message: String, pos| out.push(Issue { severity, floor: index, message, pos });
    let views = floor.room_views();
    if floor.walls.is_empty() {
        push(Severity::Info, format!("{}: henüz duvar yok.", floor_name(index)), None);
        return;
    }
    // Açıklıklar.
    for o in &floor.openings {
        match floor.wall(o.wall) {
            None => push(Severity::Error, "Duvara bağlı olmayan açıklık.".into(), None),
            Some(w) => {
                if let Some(e) = placement_error(o, w, &floor.walls, &floor.openings) {
                    push(Severity::Error, e, Some(o.center(w)));
                }
                if o.kind.is_door() && o.width < 700.0 {
                    push(Severity::Warning, format!("Kapı genişliği {:.0} cm; en az 70 cm önerilir.", o.width / 10.0), Some(o.center(w)));
                }
            }
        }
    }
    // Erişilebilirlik grafı: düğüm = oda yüzleri + dışarı.
    let outside = views.len();
    let face_at = |p: Pt| views.iter().position(|v| point_in_polygon(p, &v.face.axis)).unwrap_or(outside);
    let mut adj = vec![Vec::new(); views.len() + 1];
    let mut entrance = false;
    let mut windows = vec![0; views.len() + 1];
    for o in &floor.openings {
        let Some(w) = floor.wall(o.wall) else { continue };
        let n = w.tangent_at(o.offset).perp() * (w.thickness / 2.0 + 60.0);
        let (a, b) = (face_at(o.center(w) + n), face_at(o.center(w) - n));
        // Balkon kapısı camlıdır; doğal ışık sağlar.
        if o.kind.is_window() || o.kind == OpeningKind::BalconyDoor {
            windows[a] += 1;
            windows[b] += 1;
        }
        if !o.kind.is_window() && a != b {
            adj[a].push(b);
            adj[b].push(a);
            entrance |= o.kind == OpeningKind::EntranceDoor;
        }
    }
    let mut start: Vec<usize> = Vec::new();
    if index == 0 {
        if entrance {
            start.push(outside);
        } else if !views.is_empty() {
            push(Severity::Error, "Giriş kapısı (dış kapı) bulunmuyor.".into(), None);
        }
    } else {
        // Her bloğun merdiveni ayrı bir giriş noktasıdır.
        start.extend((0..views.len()).filter(|i| views[*i].kind() == RoomKind::Stairwell));
        if start.is_empty() {
            push(Severity::Error, format!("{}: merdiven mekânı yok, kata erişilemiyor.", floor_name(index)), None);
        }
    }
    if !start.is_empty() {
        let mut seen = vec![false; views.len() + 1];
        let mut queue = start;
        queue.iter().for_each(|s| seen[*s] = true);
        while let Some(x) = queue.pop() {
            for &y in &adj[x] {
                // Üst katlarda dışarıdan dolaşım sayılmaz.
                if !seen[y] && (index == 0 || y != outside) {
                    seen[y] = true;
                    queue.push(y);
                }
            }
        }
        for (i, v) in views.iter().enumerate() {
            if !seen[i] {
                push(Severity::Error, format!("{} mekânına erişilemiyor (kapı/geçiş yok).", v.name()), Some(label_point(&v.face.net)));
            }
        }
    }
    // Oda denetimleri.
    for (i, v) in views.iter().enumerate() {
        let c = label_point(&v.face.net);
        let a = v.area() / 1e6;
        if v.room.is_none() {
            push(Severity::Info, format!("Adsız kapalı alan ({a:.1} m²)."), Some(c));
            continue;
        }
        if a < min_area(v.kind()) {
            push(Severity::Warning, format!("{} çok küçük: {a:.1} m² (önerilen en az {:.0} m²).", v.name(), min_area(v.kind())), Some(c));
        }
        let bb = Bounds::of(&v.face.net);
        if v.kind() == RoomKind::Corridor && bb.width().min(bb.height()) < 1000.0 {
            push(Severity::Warning, "Koridor net genişliği 100 cm'den az.".into(), Some(c));
        }
        if matches!(v.kind(), RoomKind::Living | RoomKind::Bedroom | RoomKind::MasterBedroom | RoomKind::Kitchen | RoomKind::Study) && windows[i] == 0 {
            push(Severity::Warning, format!("{} penceresiz; doğal ışık almıyor.", v.name()), Some(c));
        }
    }
    for r in floor.orphan_rooms() {
        push(Severity::Warning, format!("“{}” etiketi kapalı bir alana denk gelmiyor.", r.name), Some(r.seed));
    }
    // Duvar tutarlılığı.
    for w in &floor.walls {
        if w.length() < 100.0 {
            push(Severity::Warning, "10 cm'den kısa duvar parçası.".into(), Some(w.a));
        }
    }
    for (i, a) in floor.walls.iter().enumerate() {
        for b in floor.walls.iter().skip(i + 1) {
            let same_line = !a.is_curved() && !b.is_curved() && a.dir().cross(b.dir()).abs() < 0.01 && dist_to_segment((b.a + b.b) * 0.5, a.a, a.b) < 20.0;
            let same_arc = a.is_curved() && b.is_curved() && a.point_at(a.length() / 2.0).dist(b.point_at(b.length() / 2.0)) < 20.0;
            if same_line || same_arc {
                push(Severity::Warning, "Üst üste binen iki duvar var.".into(), Some((b.a + b.b) * 0.5));
            }
        }
    }
    // Mobilya çakışmaları.
    let doors: Vec<Vec<Pt>> = floor
        .openings
        .iter()
        .filter_map(|o| floor.wall(o.wall).map(|w| o.swing_zones(w)))
        .flatten()
        .collect();
    let walls: Vec<[Pt; 4]> = floor.walls.iter().flat_map(|w| w.quads(0.0, w.length(), w.thickness / 2.0)).collect();
    let solid: Vec<_> = floor.furniture.iter().filter(|f| f.kind.solid() && !f.kind.outdoor() && f.kind != FurnitureKind::Column).collect();
    for (i, f) in solid.iter().enumerate() {
        let c = f.corners();
        if doors.iter().any(|z| convex_overlap(&c, z, 40.0)) && f.kind != FurnitureKind::Stairs {
            push(Severity::Warning, format!("{} kapı açılma alanında.", f.kind.label()), Some(f.pos));
        }
        if walls.iter().any(|w| convex_overlap(&c, w, 40.0)) {
            push(Severity::Warning, format!("{} duvarla çakışıyor.", f.kind.label()), Some(f.pos));
        }
        for g in solid.iter().skip(i + 1) {
            if convex_overlap(&c, &g.corners(), 30.0) {
                push(Severity::Warning, format!("{} ile {} çakışıyor.", f.kind.label(), g.kind.label()), Some(f.pos));
            }
        }
    }
    if floor_count > 1 && !floor.furniture.iter().any(|f| f.kind == FurnitureKind::Stairs) && index + 1 < floor_count {
        push(Severity::Warning, format!("{}: merdiven nesnesi yerleştirilmemiş.", floor_name(index)), None);
    }
}
