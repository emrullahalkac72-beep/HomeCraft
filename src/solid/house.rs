//! Evin 3B modelleme cisimlerine dönüştürülmesi: duvar, döşeme, kapı/pencere, mobilya ve çatı.

use super::{boolean, mesh, BoolOp, MeshData, Poly, Shape, Solid, P3};
use crate::doors_windows::OpeningKind;
use crate::furniture::FurnitureKind;
use crate::geometry::{pt, Bounds, Pt};
use crate::project::{floor_name, Project, RoofKind};
use crate::renderer_3d::SLAB;
use crate::walls::{joined_polygon, WallKind};

/// Aktarılan cisimlerin ad öneki; yeniden aktarmada bunlar değiştirilir.
pub const PREFIX: &str = "Ev · ";

pub struct ImportOptions {
    pub furniture: bool,
    pub roof: bool,
    pub doors_windows: bool,
    /// `Some(kat)`: yalnız o kat.
    pub only_floor: Option<usize>,
}

impl Default for ImportOptions {
    fn default() -> Self {
        Self { furniture: true, roof: true, doors_windows: true, only_floor: None }
    }
}

const WALL: [u8; 3] = [236, 232, 224];
const EXT: [u8; 3] = [224, 208, 184];
const SLAB_COLOR: [u8; 3] = [190, 186, 178];
const GLASS: [u8; 3] = [130, 190, 230];
const DOOR: [u8; 3] = [150, 105, 70];
const ROOF: [u8; 3] = [168, 82, 62];

fn solid(project: &mut Project, name: String, shape: Shape, color: [u8; 3], pos: P3) -> Solid {
    let id = project.new_id();
    let mut s = Solid::new(id, format!("{PREFIX}{name}"), shape);
    s.color = color;
    s.pos = pos;
    s
}

fn mesh_solid(project: &mut Project, name: String, polys: Vec<Poly>, color: [u8; 3], pos: P3) -> Option<Solid> {
    let data = MeshData::from_polys(&polys);
    (!data.faces.is_empty()).then(|| solid(project, name, Shape::Mesh(data), color, pos))
}

/// Tek bir tesisat elemanını (priz, kombi, klima…) düzenlenebilir cisim olarak üretir.
pub fn mep_solid(project: &mut Project, kind: crate::furniture::FurnitureKind, pos: P3) -> Option<Solid> {
    let f = crate::furniture::Furniture::new(0, kind, pt(0.0, 0.0), 0.0);
    let mut polys = Vec::new();
    let mut color = crate::mep::color(kind);
    for (r, z0, z1, c) in f.boxes() {
        color = c;
        let base = [pt(r[0], r[1]), pt(r[2], r[1]), pt(r[2], r[3]), pt(r[0], r[3])];
        for mut p in mesh::extrude(&base, (z1 - z0).max(1.0), 0.0, 1, c) {
            for q in &mut p.pts {
                q[2] += z0;
            }
            polys.push(p);
        }
    }
    let name = format!("Tesisat · {}", kind.label());
    mesh_solid(project, name, polys, color, [pos[0], pos[1], pos[2] + f.z])
}

/// Evdeki tüm öğeleri cisim olarak üretir (projeye eklemez; kimlikler alınır).
pub fn house_solids(project: &mut Project, opt: &ImportOptions) -> Vec<Solid> {
    let h = project.settings.wall_height;
    let level = h + SLAB;
    let floors = project.floors.clone();
    let mut out = Vec::new();
    for (fi, floor) in floors.iter().enumerate() {
        if opt.only_floor.is_some_and(|o| o != fi) {
            continue;
        }
        let z = fi as f64 * level;
        let fname = floor_name(fi);
        // Döşemeler.
        for (n, v) in floor.room_views().iter().enumerate() {
            if v.face.axis.len() < 3 {
                continue;
            }
            let b = Bounds::of(&v.face.axis);
            let c = b.center();
            let label = v.room.map_or(format!("Alan {}", n + 1), |r| r.name.clone());
            let shape = Shape::Extrude { points: v.face.axis.iter().map(|p| *p - c).collect(), h: SLAB, bevel: 0.0, segments: 1 };
            out.push(solid(project, format!("{fname} · Döşeme · {label}"), shape, SLAB_COLOR, [c.x, c.y, z - SLAB]));
        }
        // Duvarlar (açıklıklar boolean ile oyulur).
        for (n, w) in floor.walls.iter().enumerate() {
            let height = w.kind.fixed_height().unwrap_or(h);
            let poly = joined_polygon(&floor.walls, w);
            if poly.len() < 3 {
                continue;
            }
            let c = Bounds::of(&poly).center();
            let shape = Shape::Extrude { points: poly.iter().map(|p| *p - c).collect(), h: height, bevel: 0.0, segments: 1 };
            let color = if w.kind == WallKind::Exterior { EXT } else { WALL };
            let wall = solid(project, format!("{fname} · Duvar {}", n + 1), shape, color, [c.x, c.y, z]);
            let mut holes = Vec::new();
            let mut fill = Vec::new();
            for o in floor.openings.iter().filter(|o| o.wall == w.id && w.kind != WallKind::Railing) {
                let sill = o.sill.min(height - 50.0).max(0.0);
                let top = (o.sill + o.height).min(height);
                if top - sill < 50.0 {
                    continue;
                }
                let at = w.point_at(o.offset);
                let t = w.tangent_at(o.offset);
                let angle = t.y.atan2(t.x).to_degrees();
                let hole = Shape::Box { w: o.width, d: w.thickness + 80.0, h: top - sill, bevel: 0.0, segments: 1 };
                let id = project.new_id();
                let mut hs = Solid::new(id, "Açıklık".into(), hole);
                hs.pos = [at.x, at.y, z + sill];
                hs.rot = [0.0, 0.0, angle];
                holes.push(hs);
                if opt.doors_windows && o.kind != OpeningKind::Passage {
                    let (shape, color, label, lift) = if o.kind.is_window() {
                        (Shape::Box { w: o.width - 80.0, d: 40.0, h: (top - sill - 80.0).max(10.0), bevel: 0.0, segments: 1 }, GLASS, "Pencere", sill + 40.0)
                    } else if matches!(o.kind, OpeningKind::SlidingDoor | OpeningKind::BalconyDoor) {
                        (Shape::Box { w: o.width - 60.0, d: 40.0, h: (top - sill - 40.0).max(10.0), bevel: 0.0, segments: 1 }, GLASS, "Cam kapı", sill)
                    } else {
                        (Shape::Box { w: o.width - 40.0, d: 45.0, h: (top - sill - 20.0).max(10.0), bevel: 0.0, segments: 1 }, DOOR, "Kapı", sill)
                    };
                    let mut leaf = solid(project, format!("{fname} · {label} {}", fill.len() + 1 + n * 100), shape, color, [at.x, at.y, z + lift]);
                    leaf.rot = [0.0, 0.0, angle];
                    fill.push(leaf);
                }
            }
            if holes.is_empty() {
                out.push(wall);
            } else {
                let mut parts = vec![wall.clone()];
                parts.extend(holes);
                let id = project.new_id();
                match boolean(id, BoolOp::Difference, parts) {
                    Ok(mut cut) => {
                        cut.name = wall.name.clone();
                        cut.color = wall.color;
                        out.push(cut);
                    }
                    Err(_) => out.push(wall),
                }
            }
            out.extend(fill);
        }
        // Mobilya, merdiven, kolon, kiriş.
        let has_above = |p: Pt| floors.get(fi + 1).is_some_and(|up| up.room_views().iter().any(|v| crate::geometry::point_in_polygon(p, &v.face.axis)));
        for f in &floor.furniture {
            let structural = f.kind.is_stairs() || matches!(f.kind, FurnitureKind::Column | FurnitureKind::Beam);
            if !opt.furniture && !structural {
                continue;
            }
            let mut f = f.clone();
            let mut lift = f.z;
            match f.kind {
                k if k.is_stairs() => {
                    if floors.len() > 1 && (fi + 1 >= floors.len() || !has_above(f.pos)) {
                        continue;
                    }
                    f.h = if fi + 1 < floors.len() { level } else { 1.0 };
                }
                FurnitureKind::Column => f.h = h,
                FurnitureKind::Beam => lift = h - f.h,
                _ => {}
            }
            let mut polys = Vec::new();
            let mut color = [190, 190, 185];
            for (poly, z0, z1, c) in f.prisms() {
                color = c;
                let base: Vec<Pt> = poly.iter().map(|p| f.world(*p)).collect();
                for mut p in mesh::extrude(&base, (z1 - z0).max(1.0), 0.0, 1, c) {
                    for q in &mut p.pts {
                        q[2] += z0;
                    }
                    polys.push(p);
                }
            }
            if let Some(s) = mesh_solid(project, format!("{fname} · {}", f.kind.label()), polys, color, [0.0, 0.0, z + lift + 3.0]) {
                out.push(s);
            }
        }
    }
    if opt.roof {
        for (top, _, r) in crate::materials::roofs(project) {
            if !r.is_valid() || opt.only_floor.is_some_and(|o| o != top) {
                continue;
            }
            out.extend(roof_solids(project, project.roof, project.roof_pitch, r, top as f64 * level + h));
        }
    }
    out
}

fn roof_solids(project: &mut Project, kind: RoofKind, pitch: f64, r: Bounds, z: f64) -> Vec<Solid> {
    let over = 400.0;
    let (x0, y0, x1, y1) = (r.min.x - over, r.min.y - over, r.max.x + over, r.max.y + over);
    let base = [pt(x0, y0), pt(x1, y0), pt(x1, y1), pt(x0, y1)];
    let thickness = if kind == RoofKind::Flat { 200.0 } else { 80.0 };
    let mut out = Vec::new();
    let c = r.center();
    let slab = Shape::Extrude { points: base.iter().map(|p| *p - c).collect(), h: thickness, bevel: 0.0, segments: 1 };
    out.push(solid(project, "Çatı döşemesi".into(), slab, [190, 180, 165], [c.x, c.y, z]));
    if kind == RoofKind::Flat {
        return out;
    }
    let z = z + thickness;
    if let Some(faces) = crate::roofs::extra_roof(kind, pitch, x0, y0, x1, y1) {
        for (tone, name, color) in [
            (crate::roofs::Tone::Roof, "Çatı", ROOF),
            (crate::roofs::Tone::Wall, "Çatı alın duvarı", [224, 208, 184]),
            (crate::roofs::Tone::Glass, "Çatı camı", [150, 200, 222]),
        ] {
            let polys: Vec<Poly> = faces.iter().filter(|(_, t)| *t == tone).map(|(pts, _)| Poly { pts: pts.iter().map(|p| [p[0], p[1], z + p[2]]).collect(), color }).collect();
            if let Some(s) = mesh_solid(project, name.into(), polys, color, [0.0; 3]) {
                out.push(s);
            }
        }
        return out;
    }
    let along_x = x1 - x0 >= y1 - y0;
    let half = if along_x { (y1 - y0) / 2.0 } else { (x1 - x0) / 2.0 };
    let rise = half * pitch.clamp(5.0, 60.0).to_radians().tan();
    let inset = if kind == RoofKind::Hip { half } else { 0.0 };
    let p = |x: f64, y: f64, dz: f64| -> P3 { [x, y, z + dz] };
    let (r0, r1) = if along_x {
        let my = (y0 + y1) / 2.0;
        (p(x0 + inset, my, rise), p(x1 - inset, my, rise))
    } else {
        let mx = (x0 + x1) / 2.0;
        (p(mx, y0 + inset, rise), p(mx, y1 - inset, rise))
    };
    let (a, b, cc, d) = (p(x0, y0, 0.0), p(x1, y0, 0.0), p(x1, y1, 0.0), p(x0, y1, 0.0));
    let faces: Vec<Vec<P3>> = if along_x {
        vec![vec![a, b, r1, r0], vec![cc, d, r0, r1], vec![d, a, r0], vec![b, cc, r1], vec![d, cc, b, a]]
    } else {
        vec![vec![d, a, r0, r1], vec![b, cc, r1, r0], vec![a, b, r0], vec![cc, d, r1], vec![d, cc, b, a]]
    };
    let polys: Vec<Poly> = faces.into_iter().map(|pts| Poly { pts, color: ROOF }).collect();
    if let Some(s) = mesh_solid(project, "Çatı".into(), polys, ROOF, [0.0; 3]) {
        out.push(s);
    }
    out
}
