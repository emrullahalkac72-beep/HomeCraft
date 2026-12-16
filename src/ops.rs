//! Komutla düzenleme: yapay zekânın veya çevrimdışı komutun istediği değişiklikler burada
//! uygulanır. Her işlem bir kopya üzerinde denenir; oda kaybolur veya kullanılamaz hale
//! gelirse reddedilir ve plan değişmez.

use crate::assistant::lower_tr;
use crate::constraints::{analyze_floors, Severity};
use crate::doors_windows::{placement_error, Opening, OpeningKind};
use crate::geometry::*;
use crate::planner::furnish::furnish_floor;
use crate::project::{floor_name, Floor, Project, Room, RoomKind};
use crate::walls::{Wall, WallKind};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Left,
    Right,
    Top,
    Bottom,
}

impl Dir {
    const ALL: [Dir; 4] = [Dir::Right, Dir::Bottom, Dir::Left, Dir::Top];
    pub fn label(self) -> &'static str {
        match self {
            Dir::Left => "sol",
            Dir::Right => "sağ",
            Dir::Top => "üst",
            Dir::Bottom => "alt",
        }
    }
    pub fn parse(s: &str) -> Option<Dir> {
        match s {
            "sol" => Some(Dir::Left),
            "sag" | "sağ" => Some(Dir::Right),
            "ust" | "üst" => Some(Dir::Top),
            "alt" => Some(Dir::Bottom),
            _ => None,
        }
    }
    fn vertical_wall(self) -> bool {
        matches!(self, Dir::Left | Dir::Right)
    }
    /// Odayı büyüten yön işareti.
    fn sign(self) -> f64 {
        if matches!(self, Dir::Right | Dir::Bottom) {
            1.0
        } else {
            -1.0
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    Resize { room: String, dir: Option<Dir>, amount: f64 },
    Rename { room: String, name: String },
    SetKind { room: String, kind: RoomKind },
    AddWindow { room: String, dir: Option<Dir>, width: Option<f64> },
    RemoveWindows { room: String, dir: Option<Dir> },
    /// `other` yoksa dışarıya açılan kapı.
    AddDoor { room: String, other: Option<String> },
    RemoveDoor { room: String, other: Option<String> },
    Merge { room: String, other: String },
    /// `vertical`: bölme duvarı düşey.
    Split { room: String, vertical: bool, ratio: f64, name: String, kind: RoomKind },
    Furnish { room: String },
}

impl Op {
    pub fn describe(&self) -> String {
        let side = |d: &Option<Dir>| d.map_or(String::new(), |d| format!(" ({} duvar)", d.label()));
        match self {
            Op::Resize { room, dir, amount } => {
                format!("{room}: {:.2} m {}{}", amount.abs() / 1000.0, if *amount >= 0.0 { "büyüt" } else { "küçült" }, side(dir))
            }
            Op::Rename { room, name } => format!("{room}: adı “{name}” olsun"),
            Op::SetKind { room, kind } => format!("{room}: işlevi {} olsun", kind.label()),
            Op::AddWindow { room, dir, .. } => format!("{room}: pencere ekle{}", side(dir)),
            Op::RemoveWindows { room, dir } => format!("{room}: pencereleri kaldır{}", side(dir)),
            Op::AddDoor { room, other } => format!("{room}: {} kapı ekle", other.as_ref().map_or("dışarıya".into(), |o| format!("{o} ile arasına"))),
            Op::RemoveDoor { room, other } => format!("{room}: {}kapıyı kaldır", other.as_ref().map_or(String::new(), |o| format!("{o} arasındaki "))),
            Op::Merge { room, other } => format!("{room} ile {other} birleşsin"),
            Op::Split { room, name, .. } => format!("{room}: bölüp “{name}” ekle"),
            Op::Furnish { room } => format!("{room}: mobilyaları yeniden yerleştir"),
        }
    }
}

fn kind_of(text: &str) -> Option<RoomKind> {
    let t = lower_tr(text).replace('_', " ");
    RoomKind::ALL.into_iter().find(|k| lower_tr(k.label()) == t)
}

/// Model yanıtındaki `islemler` dizisini çözer; anlaşılamayanlar ikinci listede döner.
pub fn parse_ops(value: &Value) -> (Vec<Op>, Vec<String>) {
    let mut ops = Vec::new();
    let mut bad = Vec::new();
    for item in value.as_array().into_iter().flatten().take(30) {
        let text = |k: &str| item[k].as_str().map(str::trim).filter(|s| !s.is_empty()).map(String::from);
        let dir = item["yon"].as_str().and_then(Dir::parse);
        let room = text("oda");
        let other = text("komsu");
        let op = (|| {
            let room = room?;
            Some(match item["op"].as_str()? {
                "oda_boyutlandir" => Op::Resize { room, dir, amount: item["miktar_m"].as_f64().filter(|v| v.is_finite() && v.abs() > 0.009)?.clamp(-10.0, 10.0) * 1000.0 },
                "oda_adi" => Op::Rename { room, name: text("yeni_ad")?.chars().take(60).collect() },
                "oda_islevi" => Op::SetKind { room, kind: kind_of(&text("islev")?)? },
                "pencere_ekle" => Op::AddWindow { room, dir, width: item["genislik_m"].as_f64().map(|w| w.clamp(0.4, 4.0) * 1000.0) },
                "pencere_sil" => Op::RemoveWindows { room, dir },
                "kapi_ekle" => Op::AddDoor { room, other },
                "kapi_sil" => Op::RemoveDoor { room, other },
                "oda_birlestir" => Op::Merge { room, other: other? },
                "oda_bol" => {
                    let kind = text("islev").and_then(|k| kind_of(&k)).unwrap_or(RoomKind::Other);
                    Op::Split {
                        room,
                        vertical: item["eksen"].as_str() != Some("yatay"),
                        ratio: item["oran"].as_f64().unwrap_or(0.5).clamp(0.2, 0.8),
                        name: text("yeni_ad").unwrap_or_else(|| kind.label().to_string()),
                        kind,
                    }
                }
                "mobilya_yerlestir" => Op::Furnish { room },
                _ => return None,
            })
        })();
        match op {
            Some(op) => ops.push(op),
            None => bad.push(item.to_string()),
        }
    }
    (ops, bad)
}

// ---------------------------------------------------------------- Oda ve sınır bilgisi

/// Adı eşleşen oda: önce tam ad, sonra tek aday veren kısmi ad.
pub fn find_room<'a>(floor: &'a Floor, name: &str) -> Result<(&'a Room, Vec<Pt>), String> {
    let views = floor.room_views();
    let rooms: Vec<(&Room, Vec<Pt>)> = views.into_iter().filter_map(|v| v.room.map(|r| (r, v.face.axis))).collect();
    let wanted = lower_tr(name.trim());
    let exact: Vec<usize> = (0..rooms.len()).filter(|i| lower_tr(&rooms[*i].0.name) == wanted).collect();
    let found = if exact.is_empty() { (0..rooms.len()).filter(|i| lower_tr(&rooms[*i].0.name).contains(&wanted)).collect() } else { exact };
    match found.as_slice() {
        [i] => Ok(rooms[*i].clone()),
        [] => Err(format!("“{name}” adlı oda bu katta yok.")),
        many => Err(format!("“{name}” birden çok odaya uyuyor: {}.", many.iter().map(|i| rooms[*i].0.name.as_str()).collect::<Vec<_>>().join(", "))),
    }
}

/// Oda çevresindeki duvar parçaları: (duvar, başlangıç, bitiş) duvar üzerindeki mesafeler.
pub fn boundary(floor: &Floor, axis: &[Pt]) -> Vec<(u64, f64, f64)> {
    let mut out: Vec<(u64, f64, f64)> = Vec::new();
    for i in 0..axis.len() {
        let (p, q) = (axis[i], axis[(i + 1) % axis.len()]);
        let mid = p.lerp(q, 0.5);
        let Some(w) = floor.walls.iter().find(|w| w.project(mid).1 <= 5.0 && w.project(p).1 <= 5.0 && w.project(q).1 <= 5.0) else { continue };
        let (a, b) = (w.project(p).0, w.project(q).0);
        let (lo, hi) = (a.min(b), a.max(b));
        match out.iter_mut().find(|s| s.0 == w.id && lo <= s.2 + 5.0 && hi >= s.1 - 5.0) {
            Some(s) => (s.1, s.2) = (s.1.min(lo), s.2.max(hi)),
            None => out.push((w.id, lo, hi)),
        }
    }
    out
}

/// Parçanın oda dikdörtgeninin hangi kenarında olduğu.
pub fn side_of(floor: &Floor, axis: &[Pt], seg: &(u64, f64, f64)) -> Option<Dir> {
    let w = floor.wall(seg.0)?;
    let m = w.point_at((seg.1 + seg.2) / 2.0);
    let b = Bounds::of(axis);
    let d = [(m.x - b.min.x).abs(), (m.x - b.max.x).abs(), (m.y - b.min.y).abs(), (m.y - b.max.y).abs()];
    let dirs = [Dir::Left, Dir::Right, Dir::Top, Dir::Bottom];
    (0..4).min_by(|i, j| d[*i].total_cmp(&d[*j])).map(|i| dirs[i])
}

fn room_area(floor: &Floor, id: u64) -> Option<(f64, f64)> {
    floor.room_views().iter().find(|v| v.room.is_some_and(|r| r.id == id)).map(|v| {
        let b = Bounds::of(&v.face.net);
        (area(&v.face.net), b.width().min(b.height()))
    })
}

/// Açıklığı duvarda geçerli en yakın konuma oturtur.
fn settle(o: &mut Opening, walls: &[Wall], others: &[Opening]) -> bool {
    let Some(w) = walls.iter().find(|w| w.id == o.wall) else { return false };
    let half = o.width / 2.0;
    let base = o.offset.clamp(half, (w.length() - half).max(half));
    for step in 0..=12 {
        for sign in [1.0, -1.0] {
            o.offset = base + sign * step as f64 * 100.0;
            if placement_error(o, w, walls, others).is_none() {
                return true;
            }
        }
    }
    false
}

fn resettle(floor: &mut Floor, before: &Floor, notes: &mut Vec<String>) {
    let mut kept: Vec<Opening> = Vec::new();
    for mut o in std::mem::take(&mut floor.openings) {
        if let (Some(old), Some(new)) = (before.wall(o.wall), floor.wall(o.wall)) {
            let prev = before.openings.iter().find(|p| p.id == o.id).map(|p| p.center(old));
            if let Some(c) = prev {
                o.offset = new.project(c).0;
            }
        }
        if settle(&mut o, &floor.walls, &kept) {
            kept.push(o);
        } else {
            notes.push(format!("Sığmadığı için bir {} kaldırıldı.", lower_tr(o.kind.label())));
        }
    }
    floor.openings = kept;
}

/// Yapay zekânın planı görebilmesi için katın ölçü, komşuluk, kapı, pencere ve mobilya dökümü.
pub fn describe_floor(floor: &Floor) -> String {
    let rooms: Vec<(&Room, Vec<Pt>, Vec<Pt>)> = floor.room_views().into_iter().filter_map(|v| v.room.map(|r| (r, v.face.axis, v.face.net))).take(60).collect();
    let segs: Vec<Vec<(u64, f64, f64)>> = rooms.iter().map(|r| boundary(floor, &r.1)).collect();
    let origin = floor.bounds().min;
    let mut out = String::new();
    for (i, (room, axis, net)) in rooms.iter().enumerate() {
        let b = Bounds::of(net);
        out.push_str(&format!(
            "- {} [{}]: {:.2} x {:.2} m (genişlik x derinlik), {:.1} m², sol üst köşe x={:.1} y={:.1}",
            room.name,
            room.kind.label(),
            b.width() / 1000.0,
            b.height() / 1000.0,
            area(net) / 1e6,
            (b.min.x - origin.x) / 1000.0,
            (b.min.y - origin.y) / 1000.0
        ));
        let list = |mut v: Vec<String>| {
            v.sort();
            v.dedup();
            if v.is_empty() { "yok".to_string() } else { v.join(", ") }
        };
        let exterior = segs[i]
            .iter()
            .filter(|s| floor.wall(s.0).is_some_and(|w| w.kind == WallKind::Exterior))
            .filter_map(|s| side_of(floor, axis, s).map(|d| d.label().to_string()))
            .collect();
        let neighbors = (0..rooms.len()).filter(|j| *j != i && !shared(floor, axis, &rooms[*j].1).is_empty()).map(|j| rooms[j].0.name.clone()).collect();
        let (mut doors, mut windows) = (Vec::new(), Vec::new());
        for o in openings_on(floor, &segs[i]) {
            if o.kind.is_window() {
                let side = segs[i].iter().find(|s| s.0 == o.wall).and_then(|s| side_of(floor, axis, s)).map_or("", Dir::label);
                windows.push(format!("{side} {:.2} m", o.width / 1000.0));
            } else {
                let to = (0..rooms.len()).find(|j| *j != i && openings_on(floor, &segs[*j]).any(|x| x.id == o.id)).map_or("dışarı", |j| rooms[j].0.name.as_str());
                doors.push(format!("{} → {to} {:.2} m", lower_tr(o.kind.label()), o.width / 1000.0));
            }
        }
        let furniture = floor.furniture.iter().filter(|f| point_in_polygon(f.pos, net)).map(|f| lower_tr(f.kind.label())).collect();
        let windows = if windows.is_empty() { "yok".to_string() } else { windows.join(", ") };
        let doors = if doors.is_empty() { "yok".to_string() } else { doors.join(", ") };
        out.push_str(&format!(
            "; dış duvar: {}; komşu: {}; kapı: {doors}; pencere: {windows}; mobilya: {}\n",
            list(exterior),
            list(neighbors),
            list(furniture)
        ));
    }
    out
}

/// Her kapı ve geçişin bağladığı odalar.
fn door_links(floor: &Floor) -> Vec<(u64, Vec<u64>)> {
    let rooms: Vec<(u64, Vec<(u64, f64, f64)>)> = floor.room_views().iter().filter_map(|v| v.room.map(|r| (r.id, boundary(floor, &v.face.axis)))).collect();
    floor
        .openings
        .iter()
        .filter(|o| !o.kind.is_window())
        .map(|o| {
            let mut linked: Vec<u64> = rooms.iter().filter(|r| openings_on(floor, &r.1).any(|x| x.id == o.id)).map(|r| r.0).collect();
            linked.sort();
            (o.id, linked)
        })
        .collect()
}

/// Duvar kayınca başka odalara açılır hale gelen kapıları eski odalarının arasına geri taşır.
fn restore_doors(floor: &mut Floor, links: &[(u64, Vec<u64>)], next_id: &mut dyn FnMut() -> u64) -> Result<(), String> {
    for (id, rooms) in links {
        if door_links(floor).iter().any(|l| l.0 == *id && &l.1 == rooms) {
            continue;
        }
        let kind = floor.openings.iter().find(|o| o.id == *id).map(|o| (o.kind, o.width));
        floor.openings.retain(|o| o.id != *id);
        let axis: Vec<Vec<Pt>> = rooms.iter().filter_map(|r| floor.room_views().iter().find(|v| v.room.is_some_and(|x| x.id == *r)).map(|v| v.face.axis.clone())).collect();
        let segs = match axis.as_slice() {
            [a, b] => shared(floor, a, b),
            [a] => boundary(floor, a).into_iter().filter(|s| floor.wall(s.0).is_some_and(|w| w.kind == WallKind::Exterior)).collect(),
            _ => Vec::new(),
        };
        let placed = kind.is_some_and(|(k, w)| place(floor, &segs, k, &[w, w.min(900.0), 800.0, 700.0], next_id));
        if !placed {
            return Err("Bu kaydırmada bir kapıya yer kalmıyor.".into());
        }
    }
    Ok(())
}

fn errors(floor: &Floor) -> Vec<String> {
    analyze_floors(std::slice::from_ref(floor)).into_iter().filter(|i| i.severity == Severity::Error).map(|i| i.message).collect()
}

/// Değişiklikle ortaya çıkan ilk yeni hata.
fn new_error(before: &Floor, after: &Floor) -> Option<String> {
    let old = errors(before);
    errors(after).into_iter().find(|e| !old.contains(e))
}

// ---------------------------------------------------------------- İşlemler

/// `side` kenarındaki duvar hattını odayı `amount` mm büyütecek yönde kaydırır.
fn shift_side(floor: &Floor, axis: &[Pt], side: Dir, amount: f64) -> Result<Floor, String> {
    let b = Bounds::of(axis);
    let line = match side {
        Dir::Left => b.min.x,
        Dir::Right => b.max.x,
        Dir::Top => b.min.y,
        Dir::Bottom => b.max.y,
    };
    let vertical = side.vertical_wall();
    let across = |p: Pt| if vertical { p.x } else { p.y };
    let along = |p: Pt| if vertical { p.y } else { p.x };
    let on_line = |p: Pt| (across(p) - line).abs() <= 5.0;
    let (lo, hi) = if vertical { (b.min.y, b.max.y) } else { (b.min.x, b.max.x) };
    let span = |w: &Wall| (along(w.a).min(along(w.b)), along(w.a).max(along(w.b)));
    let lined: Vec<&Wall> = floor.walls.iter().filter(|w| !w.is_curved() && on_line(w.a) && on_line(w.b)).collect();
    let (mut from, mut to) = (lo, hi);
    let mut found = false;
    loop {
        let mut grew = false;
        for w in &lined {
            let (s, e) = span(w);
            if e > from + 5.0 && s < to - 5.0 {
                found = true;
            }
            if e >= from - 5.0 && s <= to + 5.0 && (s < from - 0.5 || e > to + 0.5) {
                (from, to) = (from.min(s), to.max(e));
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }
    if !found {
        return Err("Bu kenarda taşınabilecek düz bir duvar yok.".into());
    }
    let target = line + side.sign() * amount;
    let mut out = floor.clone();
    for w in &mut out.walls {
        let curved = w.is_curved();
        for p in [&mut w.a, &mut w.b] {
            if on_line(*p) && along(*p) >= from - 5.0 && along(*p) <= to + 5.0 {
                if curved {
                    return Err("Kenara yay duvar bağlı; bu kenar otomatik taşınamaz.".into());
                }
                if vertical {
                    p.x = target;
                } else {
                    p.y = target;
                }
            }
        }
        if w.length() < 50.0 {
            return Err("Bu kadar kaydırınca bir duvar yok oluyor.".into());
        }
    }
    Ok(out)
}

struct Resized {
    floor: Floor,
    changed: Vec<(u64, f64, f64)>,
    notes: Vec<String>,
}

fn try_resize(floor: &Floor, id: u64, axis: &[Pt], side: Dir, amount: f64, next_id: &mut dyn FnMut() -> u64) -> Result<Resized, String> {
    let old: Vec<(u64, Vec<Pt>, f64)> = floor.room_views().iter().filter_map(|v| v.room.map(|r| (r.id, v.face.net.clone(), v.area()))).collect();
    let mut out = shift_side(floor, axis, side, amount)?;
    let mut notes = Vec::new();
    resettle(&mut out, floor, &mut notes);
    // Etiketleri yeni yüzlere, en çok örtüşenden başlayarak eşle.
    let faces = crate::walls::detect_faces(&out.walls);
    if faces.len() != crate::walls::detect_faces(&floor.walls).len() {
        return Err("Bu miktarda kaydırma odaların biçimini bozuyor.".into());
    }
    let mut pairs = Vec::new();
    for (rid, poly, _) in &old {
        let bb = Bounds::of(poly);
        for (f, face) in faces.iter().enumerate() {
            let n = (0..400)
                .map(|i| pt(bb.min.x + bb.width() * ((i % 20) as f64 + 0.5) / 20.0, bb.min.y + bb.height() * ((i / 20) as f64 + 0.5) / 20.0))
                .filter(|p| point_in_polygon(*p, poly) && point_in_polygon(*p, &face.net))
                .count();
            if n > 0 {
                pairs.push((n, *rid, f));
            }
        }
    }
    pairs.sort_by(|a, b| b.0.cmp(&a.0));
    let mut taken = vec![false; faces.len()];
    let mut done = std::collections::HashSet::new();
    for (_, rid, f) in pairs {
        if !taken[f] && done.insert(rid) {
            taken[f] = true;
            if let Some(r) = out.rooms.iter_mut().find(|r| r.id == rid) {
                r.seed = label_point(&faces[f].net);
            }
        }
    }
    restore_doors(&mut out, &door_links(floor), next_id)?;
    if let Some(e) = new_error(floor, &out) {
        return Err(format!("Bu değişiklik soruna yol açıyor: {e}"));
    }
    let mut changed = Vec::new();
    for (rid, _, before) in &old {
        let Some((after, narrow)) = room_area(&out, *rid) else { return Err("Bu miktarda kaydırma bir odayı yok ediyor.".into()) };
        if (after - before).abs() > 10_000.0 {
            if after < *before && (after < 1_000_000.0 || narrow < 700.0) {
                let name = floor.rooms.iter().find(|r| r.id == *rid).map_or("Oda", |r| r.name.as_str());
                return Err(format!("{name} kullanılamayacak kadar daralıyor."));
            }
            changed.push((*rid, *before, after));
        }
    }
    match changed.iter().find(|c| c.0 == id) {
        Some(c) if (c.2 - c.1) * amount > 0.0 => Ok(Resized { floor: out, changed, notes }),
        _ => Err("Bu kenarı kaydırmak oda alanını istenen yönde değiştirmiyor.".into()),
    }
}

fn resize(floor: &mut Floor, room: &str, dir: Option<Dir>, amount: f64, next_id: &mut dyn FnMut() -> u64) -> Result<String, String> {
    let (r, axis) = find_room(floor, room)?;
    let (id, name) = (r.id, r.name.clone());
    let exterior = |side: Dir| {
        boundary(floor, &axis).iter().any(|s| side_of(floor, &axis, s) == Some(side) && floor.wall(s.0).is_some_and(|w| w.kind == WallKind::Exterior))
    };
    let result = match dir {
        Some(d) => try_resize(floor, id, &axis, d, amount, next_id)?,
        None => {
            // Dış ölçüyü koruyan ve en az odayı etkileyen iç duvarı seç.
            let mut tries: Vec<Resized> = Dir::ALL.into_iter().filter(|d| !exterior(*d)).filter_map(|d| try_resize(floor, id, &axis, d, amount, next_id).ok()).collect();
            tries.sort_by_key(|t| (t.notes.len(), t.changed.len()));
            if tries.is_empty() {
                return Err(format!("{name} iç duvarlar kaydırılarak bu kadar değiştirilemiyor. Yön belirtin (sağ, sol, üst, alt) veya miktarı azaltın."));
            }
            tries.remove(0)
        }
    };
    let Resized { floor: mut out, changed, mut notes } = result;
    // Ölçüsü değişen mobilyalı odaları yeniden döşe.
    let affected: Vec<Vec<Pt>> = floor.room_views().iter().filter(|v| v.room.is_some_and(|r| changed.iter().any(|c| c.0 == r.id))).map(|v| v.face.net.clone()).collect();
    let furnished: Vec<u64> = out
        .room_views()
        .iter()
        .filter_map(|v| v.room.map(|r| r.id))
        .filter(|rid| {
            changed.iter().any(|c| c.0 == *rid)
                && floor.room_views().iter().any(|v| v.room.is_some_and(|r| r.id == *rid) && floor.furniture.iter().any(|f| point_in_polygon(f.pos, &v.face.net)))
        })
        .collect();
    out.furniture.retain(|f| !affected.iter().any(|poly| point_in_polygon(f.pos, poly)));
    refurnish(&mut out, &furnished, next_id);
    let list: Vec<String> = changed
        .iter()
        .filter_map(|c| out.rooms.iter().find(|r| r.id == c.0).map(|r| format!("{} {:.1} → {:.1} m²", r.name, c.1 / 1e6, c.2 / 1e6)))
        .collect();
    *floor = out;
    notes.insert(0, list.join(", "));
    Ok(notes.join(" "))
}

/// Yalnız verilen odalara mobilya yerleştirir.
fn refurnish(floor: &mut Floor, rooms: &[u64], next_id: &mut dyn FnMut() -> u64) {
    if rooms.is_empty() {
        return;
    }
    let polys: Vec<Vec<Pt>> = floor.room_views().iter().filter(|v| v.room.is_some_and(|r| rooms.contains(&r.id))).map(|v| v.face.net.clone()).collect();
    let mut copy = floor.clone();
    furnish_floor(&mut copy, next_id);
    let new: Vec<_> = copy.furniture.into_iter().skip(floor.furniture.len()).filter(|f| polys.iter().any(|p| point_in_polygon(f.pos, p))).collect();
    floor.furniture.extend(new);
}

/// Verilen parçalardan birine, sığan ilk genişlikle açıklık ekler.
fn place(floor: &mut Floor, segs: &[(u64, f64, f64)], kind: OpeningKind, widths: &[f64], next_id: &mut dyn FnMut() -> u64) -> bool {
    let mut segs = segs.to_vec();
    segs.sort_by(|a, b| (b.2 - b.1).total_cmp(&(a.2 - a.1)));
    for &width in widths {
        for &(wall, from, to) in &segs {
            let Some(w) = floor.wall(wall) else { continue };
            let (lo, hi) = (from + width / 2.0 + 100.0, to - width / 2.0 - 100.0);
            if hi < lo {
                continue;
            }
            let mid = (from + to) / 2.0;
            for step in 0..60 {
                let offset = mid + if step % 2 == 0 { 1.0 } else { -1.0 } * ((step + 1) / 2) as f64 * 100.0;
                if offset < lo - 0.5 || offset > hi + 0.5 {
                    continue;
                }
                let mut o = Opening::new(0, wall, offset, kind);
                o.width = width;
                if placement_error(&o, w, &floor.walls, &floor.openings).is_none() {
                    o.id = next_id();
                    floor.openings.push(o);
                    return true;
                }
            }
        }
    }
    false
}

/// İki odanın ortak duvar parçaları.
fn shared(floor: &Floor, a: &[Pt], b: &[Pt]) -> Vec<(u64, f64, f64)> {
    let other = boundary(floor, b);
    boundary(floor, a)
        .iter()
        .flat_map(|s| {
            other.iter().filter(move |t| t.0 == s.0).filter_map(move |t| {
                let (lo, hi) = (s.1.max(t.1), s.2.min(t.2));
                (hi - lo > 100.0).then_some((s.0, lo, hi))
            })
        })
        .collect()
}

fn openings_on<'a>(floor: &'a Floor, segs: &'a [(u64, f64, f64)]) -> impl Iterator<Item = &'a Opening> {
    floor.openings.iter().filter(move |o| segs.iter().any(|s| s.0 == o.wall && o.offset >= s.1 && o.offset <= s.2))
}

fn merge(floor: &mut Floor, room: &str, other: &str, next_id: &mut dyn FnMut() -> u64) -> Result<String, String> {
    let (a, axis_a) = find_room(floor, room)?;
    let (b, axis_b) = find_room(floor, other)?;
    let (keep, drop, name) = (a.id, b.id, format!("{} ile {}", a.name, b.name));
    let segs = shared(floor, &axis_a, &axis_b);
    if keep == drop || segs.is_empty() {
        return Err(format!("{name} komşu değil."));
    }
    let mut out = floor.clone();
    for (wall, lo, hi) in segs {
        let Some(i) = out.walls.iter().position(|w| w.id == wall) else { continue };
        let w = out.walls[i].clone();
        if w.is_curved() {
            return Err("Ortak duvar yay biçiminde; birleştirilemiyor.".into());
        }
        out.walls.remove(i);
        for (from, to) in [(0.0, lo), (hi, w.length())] {
            if to - from < 50.0 {
                continue;
            }
            let id = next_id();
            out.walls.push(Wall { id, a: w.point_at(from), b: w.point_at(to), ..w.clone() });
            for o in out.openings.iter_mut().filter(|o| o.wall == wall && o.offset >= from && o.offset <= to) {
                o.wall = id;
                o.offset -= from;
            }
        }
        out.openings.retain(|o| o.wall != wall);
    }
    out.rooms.retain(|r| r.id != drop);
    let merged = out.room_views().iter().filter(|v| v.room.is_some_and(|r| r.id == keep)).map(|v| (label_point(&v.face.net), v.area())).next();
    let Some((seed, size)) = merged else { return Err(format!("{name} birleştirilemedi.")) };
    if let Some(r) = out.rooms.iter_mut().find(|r| r.id == keep) {
        r.seed = seed;
    }
    *floor = out;
    Ok(format!("{name} birleşti: {:.1} m².", size / 1e6))
}

fn split(floor: &mut Floor, room: &str, vertical: bool, ratio: f64, new_name: &str, kind: RoomKind, next_id: &mut dyn FnMut() -> u64) -> Result<String, String> {
    let (r, axis) = find_room(floor, room)?;
    let (id, name, unit, block) = (r.id, r.name.clone(), r.unit, r.block);
    let b = Bounds::of(&axis);
    if area(&axis) < b.width() * b.height() * 0.98 {
        return Err(format!("{name} dikdörtgen değil; otomatik bölünemiyor."));
    }
    if (if vertical { b.width() } else { b.height() }) * ratio.min(1.0 - ratio) < 800.0 {
        return Err(format!("{name} bölmek için fazla dar."));
    }
    let snap = |v: f64| (v / 50.0).round() * 50.0;
    let (p, q) = if vertical {
        let x = snap(b.min.x + b.width() * ratio);
        (pt(x, b.min.y), pt(x, b.max.y))
    } else {
        let y = snap(b.min.y + b.height() * ratio);
        (pt(b.min.x, y), pt(b.max.x, y))
    };
    let mut out = floor.clone();
    out.walls.push(Wall::straight(next_id(), p, q, WallKind::Interior.default_thickness(), WallKind::Interior));
    let mut notes = Vec::new();
    resettle(&mut out, floor, &mut notes);
    let inside: Vec<Pt> = out
        .room_views()
        .iter()
        .filter(|v| {
            let c = label_point(&v.face.net);
            point_in_polygon(c, &axis)
        })
        .map(|v| label_point(&v.face.net))
        .collect();
    if inside.len() != 2 {
        return Err(format!("{name} bölünemedi."));
    }
    if let Some(r) = out.rooms.iter_mut().find(|r| r.id == id) {
        r.seed = inside[0];
    }
    let mut new = Room::new(next_id(), new_name, kind, inside[1]);
    // Blok ve daire öneki yeni odaya da geçer.
    if let Some((prefix, _)) = name.rsplit_once(" · ") {
        if !new.name.contains(" · ") {
            new.name = format!("{prefix} · {new_name}");
        }
    }
    (new.unit, new.block) = (unit, block);
    let new_id = new.id;
    out.rooms.push(new);
    // İki bölüm arasında geçiş kapısı.
    let views: Vec<(u64, Vec<Pt>)> = out.room_views().iter().filter_map(|v| v.room.map(|r| (r.id, v.face.axis.clone()))).collect();
    let poly = |k: u64| views.iter().find(|v| v.0 == k).map(|v| v.1.clone()).unwrap_or_default();
    let segs = shared(&out, &poly(id), &poly(new_id));
    if !place(&mut out, &segs, OpeningKind::SingleDoor, &[900.0, 800.0, 700.0], next_id) {
        notes.push("Araya kapı sığmadı.".into());
    }
    *floor = out;
    notes.insert(0, format!("{name} ikiye bölündü."));
    Ok(notes.join(" "))
}

fn apply_one(floor: &mut Floor, op: &Op, next_id: &mut dyn FnMut() -> u64) -> Result<String, String> {
    match op {
        Op::Resize { room, dir, amount } => resize(floor, room, *dir, *amount, next_id),
        Op::Rename { room, name } => {
            let id = find_room(floor, room)?.0.id;
            let r = floor.rooms.iter_mut().find(|r| r.id == id).ok_or("Oda bulunamadı.")?;
            let old = std::mem::replace(&mut r.name, name.clone());
            Ok(format!("{old} → {name}."))
        }
        Op::SetKind { room, kind } => {
            let id = find_room(floor, room)?.0.id;
            let r = floor.rooms.iter_mut().find(|r| r.id == id).ok_or("Oda bulunamadı.")?;
            (r.kind, r.floor_material) = (*kind, kind.floor());
            Ok(format!("{} artık {}.", r.name, kind.label()))
        }
        Op::AddWindow { room, dir, width } => {
            let (r, axis) = find_room(floor, room)?;
            let name = r.name.clone();
            let segs: Vec<_> = boundary(floor, &axis)
                .into_iter()
                .filter(|s| floor.wall(s.0).is_some_and(|w| w.kind == WallKind::Exterior) && (dir.is_none() || side_of(floor, &axis, s) == *dir))
                .collect();
            if segs.is_empty() {
                return Err(format!("{name} için bu yönde dış duvar yok."));
            }
            let widths = width.map_or(vec![1400.0, 1000.0, 600.0], |w| vec![w]);
            if place(floor, &segs, OpeningKind::Window, &widths, next_id) {
                Ok(format!("{name}: pencere eklendi."))
            } else {
                Err(format!("{name}: dış duvarda boş yer yok."))
            }
        }
        Op::RemoveWindows { room, dir } => {
            let (r, axis) = find_room(floor, room)?;
            let name = r.name.clone();
            let segs: Vec<_> = boundary(floor, &axis).into_iter().filter(|s| dir.is_none() || side_of(floor, &axis, s) == *dir).collect();
            let ids: Vec<u64> = openings_on(floor, &segs).filter(|o| o.kind.is_window()).map(|o| o.id).collect();
            if ids.is_empty() {
                return Err(format!("{name}: kaldırılacak pencere yok."));
            }
            floor.openings.retain(|o| !ids.contains(&o.id));
            Ok(format!("{name}: {} pencere kaldırıldı.", ids.len()))
        }
        Op::AddDoor { room, other } => {
            let (r, axis) = find_room(floor, room)?;
            let name = r.name.clone();
            let (segs, kind) = match other {
                Some(o) => {
                    let (_, b) = find_room(floor, o)?;
                    (shared(floor, &axis, &b), OpeningKind::SingleDoor)
                }
                None => (boundary(floor, &axis).into_iter().filter(|s| floor.wall(s.0).is_some_and(|w| w.kind == WallKind::Exterior)).collect(), OpeningKind::EntranceDoor),
            };
            if segs.is_empty() {
                return Err(format!("{name}: kapı için uygun ortak duvar yok."));
            }
            if place(floor, &segs, kind, &[900.0, 800.0, 700.0], next_id) {
                Ok(format!("{name}: kapı eklendi."))
            } else {
                Err(format!("{name}: duvarda kapı için yer yok."))
            }
        }
        Op::RemoveDoor { room, other } => {
            let (r, axis) = find_room(floor, room)?;
            let name = r.name.clone();
            let segs = match other {
                Some(o) => shared(floor, &axis, &find_room(floor, o)?.1),
                None => boundary(floor, &axis),
            };
            let ids: Vec<u64> = openings_on(floor, &segs).filter(|o| !o.kind.is_window()).map(|o| o.id).collect();
            match ids.as_slice() {
                [id] => {
                    floor.openings.retain(|o| o.id != *id);
                    Ok(format!("{name}: kapı kaldırıldı."))
                }
                [] => Err(format!("{name}: kaldırılacak kapı yok.")),
                _ => Err(format!("{name}: birden çok kapı var; komşu odayı belirtin.")),
            }
        }
        Op::Merge { room, other } => merge(floor, room, other, next_id),
        Op::Split { room, vertical, ratio, name, kind } => split(floor, room, *vertical, *ratio, name, *kind, next_id),
        Op::Furnish { room } => {
            let (r, axis) = find_room(floor, room)?;
            let (id, name) = (r.id, r.name.clone());
            floor.furniture.retain(|f| !point_in_polygon(f.pos, &axis));
            refurnish(floor, &[id], next_id);
            Ok(format!("{name}: mobilyalar yenilendi."))
        }
    }
}

#[derive(Debug, Default)]
pub struct Report {
    pub done: Vec<String>,
    pub failed: Vec<String>,
}

impl Report {
    pub fn text(&self) -> String {
        let mut out: Vec<String> = self.done.iter().map(|d| format!("✔ {d}")).collect();
        out.extend(self.failed.iter().map(|f| format!("✖ {f}")));
        out.join("\n")
    }
}

/// İşlemleri sırayla uygular. `all_floors`: aynı işlemler diğer katlarda da denenir.
pub fn apply(project: &mut Project, floor: usize, ops: &[Op], all_floors: bool) -> Report {
    let mut report = Report::default();
    let count = project.floors.len();
    let targets: Vec<usize> = if all_floors { (0..count).collect() } else { vec![floor.min(count.saturating_sub(1))] };
    for k in targets {
        for op in ops {
            let mut copy = project.floors[k].clone();
            let mut result = apply_one(&mut copy, op, &mut || project.new_id());
            if let (Ok(message), Some(problem)) = (&result, new_error(&project.floors[k], &copy)) {
                // Birleştirme ve bölme planı bozuyorsa geri çevrilir; diğerleri kullanıcının isteğidir.
                result = match op {
                    Op::Merge { .. } | Op::Split { .. } => Err(format!("Uygulanmadı: {problem}")),
                    _ => Ok(format!("{message} Uyarı: {problem}")),
                };
            }
            let prefix = if all_floors { format!("{}: ", floor_name(k)) } else { String::new() };
            match result {
                Ok(m) => {
                    project.floors[k] = copy;
                    report.done.push(format!("{prefix}{m}"));
                }
                Err(e) => report.failed.push(format!("{prefix}{e}")),
            }
        }
    }
    report
}

// ---------------------------------------------------------------- Çevrimdışı komutlar

/// Küçük harfe çevirir ve Türkçe harfleri sadeleştirir: "Büyüt" ile "buyut" aynıdır.
fn fold(text: &str) -> String {
    lower_tr(text)
        .chars()
        .map(|c| match c {
            'ç' => 'c',
            'ğ' => 'g',
            'ı' => 'i',
            'ö' => 'o',
            'ş' => 's',
            'ü' => 'u',
            c => c,
        })
        .collect()
}

/// Türkçe ekleri tolere eden ad kökü: "mutfak" → "mutfa", "yatak odası" → "yatak oda".
fn stem(name: &str) -> String {
    let base = fold(name.rsplit('·').next().unwrap_or(name).trim());
    if let Some(s) = base.strip_suffix("odasi") {
        return format!("{s}oda");
    }
    match base.strip_suffix('k') {
        Some(s) if s.chars().count() > 3 => s.to_string(),
        _ => base,
    }
}

/// Metinde adı geçen odalar, metindeki sırasıyla.
fn mentioned(floor: &Floor, text: &str) -> Result<Vec<String>, String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let unit = words.iter().enumerate().find_map(|(i, w)| {
        let n = w.strip_prefix('d').and_then(|n| n.parse::<u32>().ok());
        n.or_else(|| (*w == "daire").then(|| words.get(i + 1).and_then(|n| n.trim_end_matches(['\'', '.']).parse().ok())).flatten())
    });
    let letter = |w: &str| w.chars().next().filter(|c| w.chars().count() == 1 && ('a'..='h').contains(c)).map(|c| c as u32 - 'a' as u32 + 1);
    let block = words.iter().enumerate().find_map(|(i, w)| {
        // "b blok" veya "b-d2".
        let spoken = (i > 0 && w.starts_with("blo")).then(|| letter(words[i - 1])).flatten();
        spoken.or_else(|| w.split_once("-d").and_then(|(l, n)| n.parse::<u32>().ok().and(letter(l))))
    });
    let unit = unit.or_else(|| words.iter().find_map(|w| w.split_once("-d").and_then(|(_, n)| n.parse().ok())));
    let mut rooms: Vec<&Room> = floor.rooms.iter().filter(|r| unit.is_none_or(|u| r.unit == u) && block.is_none_or(|b| r.block == b)).collect();
    rooms.sort_by_key(|r| std::cmp::Reverse(stem(&r.name).len()));
    let mut taken = text.to_string();
    let mut found: Vec<(usize, String)> = Vec::new();
    let mut seen = Vec::new();
    for r in &rooms {
        let s = stem(&r.name);
        if s.len() < 3 || seen.contains(&s) {
            continue;
        }
        if let Some(at) = taken.find(&s) {
            let same: Vec<&str> = rooms.iter().filter(|x| stem(&x.name) == s).map(|x| x.name.as_str()).collect();
            if same.len() > 1 {
                let hint = if same.iter().any(|n| n.matches(" · ").count() > 1) { "Blok ve daireyi de yazın (ör. “B blok D2 …”)." } else if same[0].contains(" · ") && same[0].chars().nth(1) == Some(' ') { "Bloğu da yazın (ör. “B blok …”)." } else { "Daireyi de yazın (ör. “D2 …”)." };
                return Err(format!("Hangisi? {}. {hint}", same.join(", ")));
            }
            found.push((at, r.name.clone()));
            taken.replace_range(at..at + s.len(), &"#".repeat(s.len()));
        }
        seen.push(s);
    }
    found.sort_by_key(|f| f.0);
    Ok(found.into_iter().map(|f| f.1).collect())
}

/// "salonu 1 metre büyüt" gibi çizimi doğrudan değiştiren komutlar. `Ok(None)`: bu tür bir komut değil.
pub fn parse_command(floor: &Floor, input: &str) -> Result<Option<Vec<Op>>, String> {
    let text = fold(input).replace(['’', '\''], " ").replace(',', ".");
    let words: Vec<&str> = text.split_whitespace().map(|w| w.trim_end_matches('.')).collect();
    let amount = words.iter().enumerate().find_map(|(i, w)| {
        let unit = |u: &str| match u {
            "m" | "metre" | "mt" => Some(1000.0),
            "cm" | "santim" | "santimetre" => Some(10.0),
            _ => None,
        };
        let split = w.find(|c: char| c.is_alphabetic()).unwrap_or(w.len());
        let number: f64 = w[..split].parse().ok().or_else(|| (*w == "yarim").then_some(0.5)).or_else(|| (*w == "bir").then_some(1.0))?;
        let suffix = if split < w.len() { &w[split..] } else { words.get(i + 1).copied().unwrap_or("") };
        unit(suffix).map(|k| number * k)
    });
    let has = |list: &[&str]| words.iter().any(|w| list.iter().any(|s| w.starts_with(s)));
    let grow = has(&["buyut", "genislet", "uzat"]);
    let shrink = has(&["kucult", "daralt", "kisalt"]);
    let resize = amount.is_some() && (grow || shrink);
    let window = has(&["pencere"]) && has(&["ekle", "koy", "sil", "kaldir"]);
    let door = has(&["kapi"]) && (has(&["ekle", "koy", "sil", "kaldir"]) || words.contains(&"ac"));
    if has(&["olustur", "tasarla", "uret"]) {
        return Ok(None);
    }
    let merge = has(&["birlestir"]);
    let split = has(&["bol"]) && !has(&["bolum"]);
    if floor.walls.is_empty() || !(resize || window || door || merge || split) {
        return Ok(None);
    }
    let rooms = mentioned(floor, &text)?;
    let Some(room) = rooms.first().cloned() else {
        let names: Vec<&str> = floor.rooms.iter().map(|r| r.name.as_str()).collect();
        return Err(format!("Komutta bu kattaki bir oda adı bulamadım. Odalar: {}.", names.join(", ")));
    };
    let other = rooms.get(1).cloned();
    let dir = words.iter().find_map(|w| match *w {
        "saga" | "sagdan" | "sag" => Some(Dir::Right),
        "sola" | "soldan" | "sol" => Some(Dir::Left),
        "yukari" | "yukariya" | "uste" | "ustten" | "ust" => Some(Dir::Top),
        "asagi" | "asagiya" | "alta" | "alttan" | "alt" => Some(Dir::Bottom),
        _ => None,
    });
    let remove = has(&["sil", "kaldir"]);
    let op = if resize {
        Op::Resize { room, dir, amount: amount.unwrap_or(0.0).min(10_000.0) * if shrink { -1.0 } else { 1.0 } }
    } else if window && remove {
        Op::RemoveWindows { room, dir }
    } else if window {
        Op::AddWindow { room, dir, width: None }
    } else if door && remove {
        Op::RemoveDoor { room, other }
    } else if door {
        Op::AddDoor { room, other }
    } else if merge {
        Op::Merge { room, other: other.ok_or("Birleştirmek için iki oda adı yazın.")? }
    } else {
        Op::Split { room, vertical: !has(&["yatay"]), ratio: 0.5, name: "Yeni Oda".into(), kind: RoomKind::Other }
    };
    Ok(Some(vec![op]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planner::{generate, PlanInput, PlanMode};

    fn project(mode: PlanMode) -> Project {
        let input = PlanInput { mode, block_floors: 2, ..Default::default() };
        let mut p = Project::default();
        let r = generate(&input, 1, &mut || p.new_id()).unwrap();
        p.floors = r.alternatives[0].floors.clone();
        p
    }

    fn size(p: &Project, name: &str) -> f64 {
        let v = p.floors[0].room_views();
        v.iter().find(|v| v.name() == name).unwrap_or_else(|| panic!("{name} yok")).area() / 1e6
    }

    fn run(p: &mut Project, command: &str) -> Report {
        let ops = parse_command(&p.floors[0], command).unwrap().expect("komut");
        apply(p, 0, &ops, false)
    }

    fn faults(p: &Project) -> Vec<String> {
        analyze_floors(&p.floors).into_iter().filter(|i| i.severity == Severity::Error).map(|i| i.message).collect()
    }

    #[test]
    fn salon_komutla_buyur_ve_kuculur() {
        let mut p = project(PlanMode::House);
        let start = size(&p, "Salon");
        let count = p.floors[0].room_views().len();
        let report = run(&mut p, "salonu 50 cm büyüt");
        assert!(report.failed.is_empty(), "{}", report.text());
        assert!(size(&p, "Salon") > start + 0.5, "{}", report.text());
        assert_eq!(p.floors[0].room_views().len(), count);
        assert!(p.floors[0].orphan_rooms().is_empty());
        let report = run(&mut p, "salonu 0,5 metre küçült");
        assert!(report.failed.is_empty(), "{}", report.text());
        assert!((size(&p, "Salon") - start).abs() < 1.5);
    }

    #[test]
    fn apartmanda_daire_belirtilmeli_ve_dis_olcu_korunur() {
        let mut p = project(PlanMode::Block);
        assert!(parse_command(&p.floors[0], "salonu 1 metre büyüt").unwrap_err().contains("Hangisi"));
        let width = p.floors[0].bounds().width();
        let start = size(&p, "D2 · Salon");
        let report = run(&mut p, "D2 salonu 30 cm büyüt");
        assert!(report.failed.is_empty(), "{}", report.text());
        assert!(size(&p, "D2 · Salon") > start);
        assert!((p.floors[0].bounds().width() - width).abs() < 1.0);
        assert!(faults(&p).is_empty(), "{:?}", faults(&p));
    }

    #[test]
    fn imkansiz_istek_plani_bozmaz() {
        let mut p = project(PlanMode::House);
        let before = serde_json::to_string(&p.floors).unwrap();
        let report = run(&mut p, "salonu 9 metre küçült");
        assert!(report.done.is_empty() && !report.failed.is_empty());
        assert_eq!(serde_json::to_string(&p.floors).unwrap(), before);
    }

    #[test]
    fn pencere_kapi_bolme_birlestirme() {
        let mut p = project(PlanMode::House);
        let count = p.floors[0].room_views().len();
        let windows = |p: &Project| p.floors[0].openings.iter().filter(|o| o.kind.is_window()).count();
        let start = windows(&p);
        assert!(run(&mut p, "salon pencerelerini kaldır").failed.is_empty());
        assert!(windows(&p) < start);
        let report = run(&mut p, "salona pencere ekle");
        assert!(report.failed.is_empty(), "{}", report.text());
        let report = run(&mut p, "salonu ikiye böl");
        assert!(report.failed.is_empty(), "{}", report.text());
        assert_eq!(p.floors[0].room_views().len(), count + 1);
        let report = run(&mut p, "salon ile yeni oda birleştir");
        assert!(report.failed.is_empty(), "{}", report.text());
        assert_eq!(p.floors[0].room_views().len(), count);
        assert!(p.floors[0].orphan_rooms().is_empty());
    }

    #[test]
    fn dokum_olcu_kapi_pencere_icerir() {
        let p = project(PlanMode::House);
        let text = describe_floor(&p.floors[0]);
        assert_eq!(text.lines().count(), p.floors[0].room_views().len(), "{text}");
        let salon = text.lines().find(|l| l.starts_with("- Salon")).unwrap();
        for part in ["genişlik x derinlik", "m²", "komşu:", "kapı:", "pencere:"] {
            assert!(salon.contains(part), "{salon}");
        }
        assert!(salon.contains("→") && !salon.contains("pencere: yok"), "{salon}");
    }

    #[test]
    fn uretim_komutu_duzenleme_sayilmaz() {
        let p = project(PlanMode::House);
        assert!(parse_command(&p.floors[0], "120 m² ev oluştur, balkon kapısı ekle").unwrap().is_none());
        assert!(parse_command(&p.floors[0], "salonu büyüt").unwrap().is_none());
        assert_eq!(parse_command(&p.floors[0], "SALONU 1 m buyut").unwrap(), parse_command(&p.floors[0], "salonu 1 metre büyüt").unwrap());
        assert!(parse_command(&p.floors[0], "antreye pencere ekle").unwrap().is_some());
        assert!(parse_command(&p.floors[0], "odaya pencere ekle").unwrap_err().contains("Salon"));
    }

    #[test]
    fn cok_bloklu_planda_komut_bloga_gider() {
        let mut input = PlanInput { mode: PlanMode::Block, block_floors: 2, ..Default::default() };
        input.set_block_count(2);
        let mut p = Project::default();
        let r = generate(&input, 1, &mut || p.new_id()).unwrap();
        p.floors = r.alternatives[0].floors.clone();
        assert!(parse_command(&p.floors[0], "D2 salonu 30 cm büyüt").unwrap_err().contains("B blok"));
        let (a, b) = (size(&p, "A · D2 · Salon"), size(&p, "B · D2 · Salon"));
        for command in ["B blok D2 salonu 30 cm büyüt", "B-D3 yatak odası 2 yi ikiye böl"] {
            let report = run(&mut p, command);
            assert!(report.failed.is_empty(), "{command}: {}", report.text());
        }
        assert!(size(&p, "B · D2 · Salon") > b);
        assert_eq!(size(&p, "A · D2 · Salon"), a);
        assert!(p.floors[0].rooms.iter().any(|r| r.name == "B · D3 · Yeni Oda" && r.block == 2));
        assert!(faults(&p).is_empty(), "{:?}", faults(&p));
    }

    #[test]
    fn model_islemleri_cozulur() {
        let v = serde_json::json!([
            {"op": "oda_boyutlandir", "oda": "Salon", "yon": "sag", "miktar_m": 1},
            {"op": "oda_islevi", "oda": "Salon", "islev": "yatak odası"},
            {"op": "bilinmeyen", "oda": "Salon"},
            {"op": "kapi_ekle"}
        ]);
        let (ops, bad) = parse_ops(&v);
        assert_eq!(ops.len(), 2);
        assert_eq!(bad.len(), 2);
        assert_eq!(ops[0], Op::Resize { room: "Salon".into(), dir: Some(Dir::Right), amount: 1000.0 });
    }
}
