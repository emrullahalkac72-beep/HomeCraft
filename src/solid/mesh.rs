//! Temel cisimlerin yüzey ağı (pah/yuvarlatma dahil), ağ onarımı ve ölçümler.

use super::csg::*;
use crate::geometry::{pt, signed_area, Pt};
use std::collections::HashMap;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

fn key(p: P3) -> (i64, i64, i64) {
    let q = |v: f64| (v * 100.0).round() as i64;
    (q(p[0]), q(p[1]), q(p[2]))
}

/// Çakışan ardışık köşeleri atıp yüzeyi listeye ekler.
fn push(out: &mut Vec<Poly>, pts: &[P3], color: [u8; 3]) {
    let mut v: Vec<P3> = Vec::with_capacity(pts.len());
    for p in pts {
        if v.last().is_none_or(|q| key(*q) != key(*p)) {
            v.push(*p);
        }
    }
    while v.len() > 1 && key(v[0]) == key(v[v.len() - 1]) {
        v.pop();
    }
    if v.len() >= 3 {
        out.push(Poly { pts: v, color });
    }
}

/// Kutu: x,y ortalı, taban z=0. `bevel` > 0 ise tüm kenarlar pahlanır (1 dilim) veya yuvarlanır.
pub fn cuboid(w: f64, d: f64, h: f64, bevel: f64, seg: u32, color: [u8; 3]) -> Vec<Poly> {
    let (hx, hy, hz) = (w / 2.0, d / 2.0, h / 2.0);
    let r = bevel.min(hx.min(hy).min(hz) * 0.98).max(0.0);
    let mut out = Vec::new();
    let seg = seg.clamp(1, 12) as usize;
    if r < 0.05 {
        let c = |x: f64, y: f64, z: f64| [x * hx, y * hy, if z > 0.0 { h } else { 0.0 }];
        for f in [
            [c(-1., -1., 1.), c(1., -1., 1.), c(1., 1., 1.), c(-1., 1., 1.)],
            [c(-1., -1., -1.), c(-1., 1., -1.), c(1., 1., -1.), c(1., -1., -1.)],
            [c(1., -1., -1.), c(1., 1., -1.), c(1., 1., 1.), c(1., -1., 1.)],
            [c(-1., -1., -1.), c(-1., -1., 1.), c(-1., 1., 1.), c(-1., 1., -1.)],
            [c(-1., 1., -1.), c(-1., 1., 1.), c(1., 1., 1.), c(1., 1., -1.)],
            [c(-1., -1., -1.), c(1., -1., -1.), c(1., -1., 1.), c(-1., -1., 1.)],
        ] {
            push(&mut out, &f, color);
        }
        return out;
    }
    // Sekizde bir küre parçaları köşelere kaydırılır; aralarındaki şeritler kenar ve yüzleri oluşturur.
    let mut lats = Vec::new();
    for (sz, from) in [(-1.0, -FRAC_PI_2), (1.0, 0.0)] {
        for k in 0..=seg {
            lats.push((from + FRAC_PI_2 * k as f64 / seg as f64, sz));
        }
    }
    let mut lons = Vec::new();
    for (q, (sx, sy)) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].into_iter().enumerate() {
        for k in 0..=seg {
            lons.push((FRAC_PI_2 * (q as f64 + k as f64 / seg as f64), sx, sy));
        }
    }
    let at = |i: usize, j: usize| {
        let (la, sz) = lats[i];
        let (lo, sx, sy): (f64, f64, f64) = lons[j % lons.len()];
        [sx * (hx - r) + r * la.cos() * lo.cos(), sy * (hy - r) + r * la.cos() * lo.sin(), hz + sz * (hz - r) + r * la.sin()]
    };
    for i in 0..lats.len() - 1 {
        for j in 0..lons.len() {
            push(&mut out, &[at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)], color);
        }
    }
    let top: Vec<P3> = (0..lons.len()).map(|j| at(lats.len() - 1, j)).collect();
    let bottom: Vec<P3> = (0..lons.len()).rev().map(|j| at(0, j)).collect();
    push(&mut out, &top, color);
    push(&mut out, &bottom, color);
    out
}

/// (yarıçap, yükseklik) kesitini z ekseni çevresinde döndürür.
pub fn lathe(profile: &[(f64, f64)], sides: u32, color: [u8; 3]) -> Vec<Poly> {
    let n = sides.clamp(3, 96) as usize;
    let at = |i: usize, j: usize| {
        let (r, z) = profile[i];
        // Dört kenarlı kesit eksenlere hizalı kare olsun.
        let a = TAU * (j % n) as f64 / n as f64 + if n == 4 { PI / 4.0 } else { 0.0 };
        [r * a.cos(), r * a.sin(), z]
    };
    let mut out = Vec::new();
    for i in 0..profile.len() - 1 {
        for j in 0..n {
            push(&mut out, &[at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)], color);
        }
    }
    out
}

/// Kesitin iç köşelerini `bevel` kadar keser; `seg` > 1 ise yay biçiminde yuvarlar.
fn fillet(profile: &[(f64, f64)], bevel: f64, seg: u32) -> Vec<(f64, f64)> {
    let n = profile.len();
    if bevel < 0.05 || n < 3 {
        return profile.to_vec();
    }
    let seg = seg.clamp(1, 12);
    let mut out = vec![profile[0]];
    for i in 1..n - 1 {
        let (a, p, b) = (profile[i - 1], profile[i], profile[i + 1]);
        // Eksendeki noktalar köşe sayılmaz.
        if p.0 < 0.05 {
            out.push(p);
            continue;
        }
        let toward = |q: (f64, f64)| {
            let (dx, dz) = (q.0 - p.0, q.1 - p.1);
            let l = dx.hypot(dz);
            let d = bevel.min(l * 0.49);
            (p.0 + dx / l * d, p.1 + dz / l * d)
        };
        let (s, e) = (toward(a), toward(b));
        for k in 0..=seg {
            let t = k as f64 / seg as f64;
            if seg == 1 {
                out.push(if k == 0 { s } else { e });
            } else {
                let u = 1.0 - t;
                out.push((u * u * s.0 + 2.0 * u * t * p.0 + t * t * e.0, u * u * s.1 + 2.0 * u * t * p.1 + t * t * e.1));
            }
        }
    }
    out.push(profile[n - 1]);
    out
}

/// Silindir veya (kesik) koni.
pub fn cone(r: f64, r_top: f64, h: f64, sides: u32, bevel: f64, seg: u32, color: [u8; 3]) -> Vec<Poly> {
    let profile = [(0.0, 0.0), (r, 0.0), (r_top.max(0.0), h), (0.0, h)];
    lathe(&fillet(&profile, bevel, seg), sides, color)
}

pub fn sphere(r: f64, sides: u32, color: [u8; 3]) -> Vec<Poly> {
    let m = (sides.clamp(6, 64) / 2).max(4) as usize;
    let profile: Vec<(f64, f64)> = (0..=m)
        .map(|i| {
            let a = -FRAC_PI_2 + PI * i as f64 / m as f64;
            (if i == 0 || i == m { 0.0 } else { r * a.cos() }, r + r * a.sin())
        })
        .collect();
    lathe(&profile, sides, color)
}

pub fn torus(r: f64, tube: f64, sides: u32, color: [u8; 3]) -> Vec<Poly> {
    let tube = tube.min(r * 0.95);
    let m = 14;
    let profile: Vec<(f64, f64)> = (0..=m)
        .map(|i| {
            let a = TAU * (i % m) as f64 / m as f64;
            (r + tube * a.cos(), tube + tube * a.sin())
        })
        .collect();
    lathe(&profile, sides, color)
}

/// Plan çokgenini `h` kadar yükseltir; `bevel` alt ve üst kenarlara uygulanır.
pub fn extrude(points: &[Pt], h: f64, bevel: f64, seg: u32, color: [u8; 3]) -> Vec<Poly> {
    let mut base: Vec<Pt> = Vec::new();
    for p in points {
        if base.last().is_none_or(|q| q.dist(*p) > 0.5) {
            base.push(*p);
        }
    }
    while base.len() > 1 && base[0].dist(base[base.len() - 1]) <= 0.5 {
        base.pop();
    }
    let n = base.len();
    if n < 3 || h <= 0.0 {
        return Vec::new();
    }
    if signed_area(&base) < 0.0 {
        base.reverse();
    }
    let shortest = (0..n).map(|i| base[i].dist(base[(i + 1) % n])).fold(f64::MAX, f64::min);
    let b = bevel.min(shortest * 0.3).min(h * 0.49).max(0.0);
    let inset = |d: f64| -> Vec<Pt> {
        (0..n)
            .map(|i| {
                let (a, p, c) = (base[(i + n - 1) % n], base[i], base[(i + 1) % n]);
                let inward = |u: Pt, v: Pt| (v - u).norm().perp();
                let (mut n1, mut n2) = (inward(a, p), inward(p, c));
                // perp yönü içeriye bakmıyorsa çevir.
                let e = p - a;
                if e.cross(n1) < 0.0 {
                    n1 = n1 * -1.0;
                }
                if (c - p).cross(n2) < 0.0 {
                    n2 = n2 * -1.0;
                }
                let k = 1.0 + n1.x * n2.x + n1.y * n2.y;
                p + (n1 + n2) * (d / k.max(0.2))
            })
            .collect()
    };
    // (içeri kayma, yükseklik) halkaları, alttan üste.
    let mut rings: Vec<(f64, f64)> = Vec::new();
    if b < 0.05 {
        rings.extend([(0.0, 0.0), (0.0, h)]);
    } else {
        let seg = seg.clamp(1, 12);
        let arc: Vec<(f64, f64)> = (0..=seg)
            .map(|k| {
                let a = FRAC_PI_2 * k as f64 / seg as f64;
                (b * (1.0 - a.sin()), b * (1.0 - a.cos()))
            })
            .collect();
        rings.extend(arc.iter().copied());
        rings.extend(arc.iter().rev().map(|(d, z)| (*d, h - z)));
    }
    let mut out = Vec::new();
    let loops: Vec<Vec<P3>> = rings.iter().map(|(d, z)| inset(*d).iter().map(|p| [p.x, p.y, *z]).collect()).collect();
    for w in loops.windows(2) {
        for i in 0..n {
            let j = (i + 1) % n;
            let q = [w[0][i], w[0][j], w[1][j], w[1][i]];
            push(&mut out, &q, color);
        }
    }
    for (ring, up) in [(&loops[0], false), (&loops[loops.len() - 1], true)] {
        let flat: Vec<Pt> = ring.iter().map(|p| pt(p[0], p[1])).collect();
        let z = ring[0][2];
        let flat2: Vec<(f64, f64)> = flat.iter().map(|p| (p.x, p.y)).collect();
        for t in super::edit::ear_clip(&flat2) {
            let tri = [flat[t[0]], flat[t[1]], flat[t[2]]];
            let mut v: Vec<P3> = tri.iter().map(|p| [p.x, p.y, z]).collect();
            if (signed_area(&tri) > 0.0) != up {
                v.reverse();
            }
            push(&mut out, &v, color);
        }
    }
    out
}

/// Kenar ortasında kalan köşeleri (T birleşimleri) komşu yüzeylere ekleyip üçgenler:
/// sonuç, boolean işlemlerinden sonra da kapalı bir ağdır.
pub fn triangles(polys: &[Poly]) -> Vec<([P3; 3], [u8; 3])> {
    let mut index: HashMap<(i64, i64, i64), usize> = HashMap::new();
    let mut verts: Vec<P3> = Vec::new();
    let loops: Vec<Vec<usize>> = polys
        .iter()
        .map(|poly| {
            let mut ids: Vec<usize> = Vec::new();
            for p in &poly.pts {
                // Komşu kafeslere de bakarak yuvarlama sınırındaki ikizleri birleştir.
                let k = key(*p);
                let mut found = None;
                'search: for dx in -1..=1 {
                    for dy in -1..=1 {
                        for dz in -1..=1 {
                            if let Some(&i) = index.get(&(k.0 + dx, k.1 + dy, k.2 + dz)) {
                                if len(sub(verts[i], *p)) < 0.02 {
                                    found = Some(i);
                                    break 'search;
                                }
                            }
                        }
                    }
                }
                let i = found.unwrap_or_else(|| {
                    verts.push(*p);
                    index.insert(k, verts.len() - 1);
                    verts.len() - 1
                });
                if ids.last() != Some(&i) {
                    ids.push(i);
                }
            }
            if ids.len() > 1 && ids.first() == ids.last() {
                ids.pop();
            }
            ids
        })
        .collect();
    let mut order: Vec<usize> = (0..verts.len()).collect();
    order.sort_by(|a, b| verts[*a][0].total_cmp(&verts[*b][0]));
    let xs: Vec<f64> = order.iter().map(|&i| verts[i][0]).collect();
    let mut out = Vec::new();
    for (poly, ids) in polys.iter().zip(&loops) {
        if ids.len() < 3 {
            continue;
        }
        let mut full = Vec::new();
        let mut added = false;
        for k in 0..ids.len() {
            let (ia, ib) = (ids[k], ids[(k + 1) % ids.len()]);
            let (a, b) = (verts[ia], verts[ib]);
            full.push(ia);
            let d = sub(b, a);
            let l2 = dot(d, d);
            let lo = xs.partition_point(|x| *x < a[0].min(b[0]) - 0.02);
            let mut on: Vec<(f64, usize)> = Vec::new();
            for &i in order[lo..].iter() {
                let v = verts[i];
                if v[0] > a[0].max(b[0]) + 0.02 {
                    break;
                }
                if i == ia || i == ib {
                    continue;
                }
                let t = dot(sub(v, a), d) / l2;
                if t > 0.0 && t < 1.0 && len(sub(v, add(a, mul(d, t)))) < 0.02 {
                    on.push((t, i));
                }
            }
            on.sort_by(|x, y| x.0.total_cmp(&y.0));
            added |= !on.is_empty();
            full.extend(on.into_iter().map(|x| x.1));
        }
        if added {
            let c = mul(full.iter().fold([0.0; 3], |s, &i| add(s, verts[i])), 1.0 / full.len() as f64);
            for k in 0..full.len() {
                out.push(([c, verts[full[k]], verts[full[(k + 1) % full.len()]]], poly.color));
            }
        } else {
            for k in 1..full.len() - 1 {
                out.push(([verts[full[0]], verts[full[k]], verts[full[k + 1]]], poly.color));
            }
        }
    }
    out
}

/// Kapalı ağın hacmi (mm³).
pub fn volume(tris: &[([P3; 3], [u8; 3])]) -> f64 {
    tris.iter().map(|(t, _)| dot(t[0], cross(t[1], t[2]))).sum::<f64>() / 6.0
}

/// Her kenarın karşı yönlü eşi var mı?
pub fn is_closed(tris: &[([P3; 3], [u8; 3])]) -> bool {
    let mut edges: HashMap<((i64, i64, i64), (i64, i64, i64)), i32> = HashMap::new();
    for (t, _) in tris {
        for i in 0..3 {
            let (a, b) = (key(t[i]), key(t[(i + 1) % 3]));
            if a == b {
                continue;
            }
            if a < b {
                *edges.entry((a, b)).or_default() += 1;
            } else {
                *edges.entry((b, a)).or_default() -= 1;
            }
        }
    }
    edges.values().all(|v| *v == 0)
}
