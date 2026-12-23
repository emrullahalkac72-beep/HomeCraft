//! Taşıyıcı sistem: duvar planından kolon ve kiriş üretimi.
//! Kullanıcı yalnız kolon, yalnız kiriş ya da ikisini birden seçer.

use crate::furniture::{Furniture, FurnitureKind};
use crate::geometry::*;
use crate::project::{Floor, Project, StructureMode, StructureSettings};
use crate::walls::WallKind;

/// Aynı düğüm sayılacak en büyük uzaklık (mm).
const MERGE: f64 = 150.0;
/// Bir düğümün bir duvarın üzerinde sayılacağı uzaklık (mm).
const ON_WALL: f64 = 120.0;
/// Bundan kısa kiriş üretilmez.
const MIN_BEAM: f64 = 300.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    pub pos: Pt,
    pub rot: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Beam {
    pub a: Pt,
    pub b: Pt,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StructurePlan {
    pub columns: Vec<Column>,
    pub beams: Vec<Beam>,
}

struct Node {
    p: Pt,
    rot: f64,
    hits: usize,
    exterior: bool,
    forced: bool,
}

/// Yolu eşit yay uzunluklu `n` parçaya böler (uçlar dahil).
fn resample(path: &[Pt], n: usize) -> Vec<Pt> {
    let total: f64 = path.windows(2).map(|s| s[0].dist(s[1])).sum();
    let mut out = vec![path[0]];
    let mut walked = 0.0;
    let mut seg = 0;
    for i in 1..n {
        let target = total * i as f64 / n as f64;
        while seg + 1 < path.len() - 1 && walked + path[seg].dist(path[seg + 1]) < target {
            walked += path[seg].dist(path[seg + 1]);
            seg += 1;
        }
        let len = path[seg].dist(path[seg + 1]).max(1e-9);
        out.push(path[seg].lerp(path[seg + 1], ((target - walked) / len).clamp(0.0, 1.0)));
    }
    out.push(*path.last().unwrap());
    out
}

fn wall_angle(a: Pt, b: Pt) -> f64 {
    let deg = (b.y - a.y).atan2(b.x - a.x).to_degrees().rem_euclid(90.0);
    if deg > 89.5 || deg < 0.5 {
        0.0
    } else {
        deg
    }
}

/// Kattaki duvarlara göre kolon ve kiriş yerlerini hesaplar.
pub fn plan(floor: &Floor, s: &StructureSettings) -> StructurePlan {
    let span = s.span.max(1000.0);
    let walls: Vec<_> = floor.walls.iter().filter(|w| w.kind != WallKind::Railing && w.kind != WallKind::Garden && w.length() >= MIN_BEAM).collect();
    let mut nodes: Vec<Node> = Vec::new();
    let mut wall_nodes: Vec<Vec<usize>> = Vec::new();
    for w in &walls {
        let n = (w.length() / span).ceil().max(1.0) as usize;
        let pts = if w.is_curved() || s.mode.columns() { resample(&w.path(), n) } else { vec![w.a, w.b] };
        let mut ids = Vec::new();
        for (i, p) in pts.iter().enumerate() {
            let end = i == 0 || i + 1 == pts.len();
            let id = match nodes.iter().position(|q| q.p.dist(*p) <= MERGE) {
                Some(id) => id,
                None => {
                    nodes.push(Node { p: *p, rot: wall_angle(w.a, w.b), hits: 0, exterior: false, forced: false });
                    nodes.len() - 1
                }
            };
            nodes[id].hits += 1;
            nodes[id].exterior |= w.kind == WallKind::Exterior;
            nodes[id].forced |= !end;
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        wall_nodes.push(ids);
    }
    // T birleşimleri: bir duvarın ucu başka bir duvarın ortasına denk gelir.
    for (wi, w) in walls.iter().enumerate() {
        if w.is_curved() {
            continue;
        }
        for (ni, node) in nodes.iter_mut().enumerate() {
            if !wall_nodes[wi].contains(&ni) && dist_to_segment(node.p, w.a, w.b) <= ON_WALL {
                node.hits += 1;
                node.exterior |= w.kind == WallKind::Exterior;
                wall_nodes[wi].push(ni);
            }
        }
    }
    // Dış duvar düğümleri, uzun duvarların ara noktaları ve üç veya daha fazla duvarın birleştiği düğümler.
    let is_column = |n: &Node| n.forced || n.exterior || n.hits >= 3;
    let mut out = StructurePlan::default();
    if s.mode.columns() {
        out.columns = nodes.iter().filter(|n| is_column(n)).map(|n| Column { pos: n.p, rot: n.rot }).collect();
    }
    if s.mode.beams() {
        let mut done: Vec<(usize, usize)> = Vec::new();
        for (wi, w) in walls.iter().enumerate() {
            let own = &wall_nodes[wi];
            let first = own.first().copied();
            let last = own.iter().copied().find(|&i| nodes[i].p.dist(w.b) <= MERGE);
            let mut list: Vec<usize> = own.iter().copied().filter(|&i| is_column(&nodes[i]) || Some(i) == first || Some(i) == last).collect();
            // Yay duvarda sıra yol boyuncadır; düz duvarda a'dan uzaklığa göre.
            if !w.is_curved() {
                list.sort_by(|&x, &y| nodes[x].p.dot(w.dir()).total_cmp(&nodes[y].p.dot(w.dir())));
            } else {
                let path = w.path();
                let key = |i: usize| path.iter().enumerate().min_by(|a, b| a.1.dist(nodes[i].p).total_cmp(&b.1.dist(nodes[i].p))).map_or(0, |x| x.0);
                list.sort_by_key(|&i| key(i));
            }
            for pair in list.windows(2) {
                let (i, j) = (pair[0], pair[1]);
                let key = (i.min(j), i.max(j));
                if nodes[i].p.dist(nodes[j].p) < MIN_BEAM || done.contains(&key) {
                    continue;
                }
                done.push(key);
                out.beams.push(Beam { a: nodes[i].p, b: nodes[j].p });
            }
        }
    }
    out
}

fn is_structural(k: FurnitureKind) -> bool {
    matches!(k, FurnitureKind::Column | FurnitureKind::Beam)
}

/// Kolon/kiriş nesnesi oluşturur.
pub fn make_column(id: u64, pos: Pt, rot: f64, s: &StructureSettings, height: f64) -> Furniture {
    let mut f = Furniture::new(id, FurnitureKind::Column, pos, rot);
    f.w = s.col_w;
    f.d = s.col_d;
    f.h = height;
    f
}

pub fn make_beam(id: u64, a: Pt, b: Pt, s: &StructureSettings) -> Furniture {
    let mut f = Furniture::new(id, FurnitureKind::Beam, a.lerp(b, 0.5), (b.y - a.y).atan2(b.x - a.x).to_degrees());
    f.w = a.dist(b);
    f.d = s.beam_w;
    f.h = s.beam_h;
    f
}

/// Seçilen katlardaki kolon ve kirişleri yeniden üretir. (kolon, kiriş) sayısını döndürür.
pub fn generate(project: &mut Project, floors: &[usize]) -> (usize, usize) {
    let s = project.structure.clone();
    let height = project.settings.wall_height;
    let (mut nc, mut nb) = (0, 0);
    for &fi in floors {
        let Some(floor) = project.floors.get(fi) else { continue };
        let p = plan(floor, &s);
        let mut made = Vec::new();
        for c in &p.columns {
            made.push(make_column(project.new_id(), c.pos, c.rot, &s, height));
        }
        for b in &p.beams {
            made.push(make_beam(project.new_id(), b.a, b.b, &s));
        }
        nc += p.columns.len();
        nb += p.beams.len();
        let floor = &mut project.floors[fi];
        floor.furniture.retain(|f| !is_structural(f.kind));
        floor.furniture.extend(made);
    }
    (nc, nb)
}

/// Seçilen katlardaki tüm kolon ve kirişleri siler.
pub fn clear(project: &mut Project, floors: &[usize]) -> usize {
    let mut n = 0;
    for &fi in floors {
        if let Some(f) = project.floors.get_mut(fi) {
            let before = f.furniture.len();
            f.furniture.retain(|x| !is_structural(x.kind));
            n += before - f.furniture.len();
        }
    }
    n
}

pub fn mode_summary(mode: StructureMode) -> &'static str {
    match mode {
        StructureMode::Columns => "Duvar köşe ve birleşimlerine, uzun duvarlara açıklık aralığında kolon konur.",
        StructureMode::Beams => "Duvar eksenleri boyunca, birleşimlerde bölünen kirişler çizilir.",
        StructureMode::Both => "Kolonlar konur ve aralarına duvar boyunca kirişler çizilir.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::walls::Wall;

    fn room() -> Floor {
        let c = [pt(0.0, 0.0), pt(5000.0, 0.0), pt(5000.0, 4000.0), pt(0.0, 4000.0)];
        let mut f = Floor::default();
        for i in 0..4 {
            f.walls.push(Wall::straight(i as u64 + 1, c[i], c[(i + 1) % 4], 250.0, WallKind::Exterior));
        }
        f
    }

    #[test]
    fn dikdortgen_kolon_ve_kiris() {
        let f = room();
        let p = plan(&f, &StructureSettings::default());
        assert_eq!(p.columns.len(), 6, "{:?}", p.columns);
        assert_eq!(p.beams.len(), 6);
        let only_c = plan(&f, &StructureSettings { mode: StructureMode::Columns, ..Default::default() });
        assert_eq!((only_c.columns.len(), only_c.beams.len()), (6, 0));
        let only_b = plan(&f, &StructureSettings { mode: StructureMode::Beams, ..Default::default() });
        assert_eq!((only_b.columns.len(), only_b.beams.len()), (0, 4));
    }

    #[test]
    fn t_birlesimi_kolon_ve_kiris_boler() {
        let mut f = room();
        f.walls.push(Wall::straight(9, pt(1000.0, 0.0), pt(1000.0, 4000.0), 100.0, WallKind::Interior));
        let p = plan(&f, &StructureSettings::default());
        assert!(p.columns.iter().any(|c| c.pos.dist(pt(1000.0, 0.0)) < 1.0));
        assert!(p.columns.iter().any(|c| c.pos.dist(pt(1000.0, 4000.0)) < 1.0));
        assert!(p.beams.iter().any(|b| b.a.dist(pt(1000.0, 0.0)) < 1.0 || b.b.dist(pt(1000.0, 0.0)) < 1.0));
        let covered: f64 = p.beams.iter().filter(|b| b.a.y.abs() < 1.0 && b.b.y.abs() < 1.0).map(|b| b.a.dist(b.b)).sum();
        assert!((covered - 5000.0).abs() < 1.0, "{covered}");
    }

    #[test]
    fn uret_ve_temizle() {
        let mut p = Project::default();
        p.floors[0] = room();
        let (c, b) = generate(&mut p, &[0]);
        assert_eq!((c, b), (6, 6));
        assert_eq!(p.floors[0].furniture.len(), 12);
        // Yeniden üretince çoğalmaz.
        generate(&mut p, &[0]);
        assert_eq!(p.floors[0].furniture.len(), 12);
        let beam = p.floors[0].furniture.iter().find(|f| f.kind == FurnitureKind::Beam).unwrap();
        assert!((beam.d - 250.0).abs() < 1e-6 && (beam.h - 400.0).abs() < 1e-6);
        assert_eq!(clear(&mut p, &[0]), 12);
    }
}
