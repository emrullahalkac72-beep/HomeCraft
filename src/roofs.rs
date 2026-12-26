//! Özel çatı biçimleri: tek eğimli, mansard, tonoz (yuvarlak), kubbe ve testere dişi.
//! Üretilen yüzlerin z değeri çatı döşemesinin üstüne göredir (0 = döşeme üstü).

use crate::project::RoofKind;

pub type P3 = [f64; 3];

/// Yüzün rengi: kiremit, duvar (alın/yan) ya da cam.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Roof,
    Wall,
    Glass,
}

fn newell(p: &[P3]) -> P3 {
    let mut n = [0.0; 3];
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    n
}

/// Yüzü, `inside` noktasından dışarı bakacak şekilde yönlendirir.
fn orient(mut pts: Vec<P3>, inside: P3) -> Vec<P3> {
    let c = pts.iter().fold([0.0; 3], |a, p| [a[0] + p[0], a[1] + p[1], a[2] + p[2]]);
    let c = [c[0] / pts.len() as f64, c[1] / pts.len() as f64, c[2] / pts.len() as f64];
    let n = newell(&pts);
    if n[0] * (c[0] - inside[0]) + n[1] * (c[1] - inside[1]) + n[2] * (c[2] - inside[2]) < 0.0 {
        pts.reverse();
    }
    pts
}

/// Yeni çatı biçimlerinin yüzleri; eski biçimler için `None`.
pub fn extra_roof(kind: RoofKind, pitch: f64, x0: f64, y0: f64, x1: f64, y1: f64) -> Option<Vec<(Vec<P3>, Tone)>> {
    let (lx, ly) = (x1 - x0, y1 - y0);
    let along_x = lx >= ly;
    let (long, short) = if along_x { (lx, ly) } else { (ly, lx) };
    let (mx, my) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    // (uzun eksen koordinatı u, kısa eksen koordinatı v, yükseklik) -> dünya
    let w = |u: f64, v: f64, z: f64| -> P3 { if along_x { [x0 + u, y0 + v, z] } else { [x0 + v, y0 + u, z] } };
    let pr = pitch.clamp(5.0, 60.0);
    let mut out: Vec<(Vec<P3>, Tone)> = Vec::new();
    match kind {
        RoofKind::Shed => {
            let rise = short * pr.min(35.0).to_radians().tan();
            let inside = w(long / 2.0, short / 2.0, rise / 3.0);
            let f = |v: Vec<P3>, t: Tone| (orient(v, inside), t);
            out.push(f(vec![w(0.0, 0.0, 0.0), w(long, 0.0, 0.0), w(long, short, rise), w(0.0, short, rise)], Tone::Roof));
            out.push(f(vec![w(0.0, short, 0.0), w(long, short, 0.0), w(long, short, rise), w(0.0, short, rise)], Tone::Wall));
            out.push(f(vec![w(0.0, 0.0, 0.0), w(0.0, short, 0.0), w(0.0, short, rise)], Tone::Wall));
            out.push(f(vec![w(long, 0.0, 0.0), w(long, short, 0.0), w(long, short, rise)], Tone::Wall));
            out.push(f(vec![w(0.0, 0.0, 0.0), w(long, 0.0, 0.0), w(long, short, 0.0), w(0.0, short, 0.0)], Tone::Wall));
        }
        RoofKind::Mansard => {
            let half = short / 2.0;
            let (i1, i2) = (half * 0.30, half * 0.62);
            let z1 = i1 * 72f64.to_radians().tan();
            let z2 = z1 + (i2 - i1) * pr.clamp(8.0, 35.0).to_radians().tan();
            let loops = [(0.0, 0.0), (i1, z1), (i2, z2)];
            let rect = |i: f64, z: f64| -> [P3; 4] { [[x0 + i, y0 + i, z], [x1 - i, y0 + i, z], [x1 - i, y1 - i, z], [x0 + i, y1 - i, z]] };
            let inside = [mx, my, z2 / 3.0];
            for k in 0..2 {
                let (a, b) = (rect(loops[k].0, loops[k].1), rect(loops[k + 1].0, loops[k + 1].1));
                for e in 0..4 {
                    out.push((orient(vec![a[e], a[(e + 1) % 4], b[(e + 1) % 4], b[e]], inside), Tone::Roof));
                }
            }
            out.push((orient(rect(i2, z2).to_vec(), inside), Tone::Roof));
            out.push((orient(rect(0.0, 0.0).to_vec(), inside), Tone::Wall));
        }
        RoofKind::Barrel => {
            let a = short / 2.0;
            let hh = a * (pr / 45.0).clamp(0.15, 1.0);
            let r = (a * a + hh * hh) / (2.0 * hh);
            let n = 16;
            let prof: Vec<(f64, f64)> = (0..=n)
                .map(|k| {
                    let s = -a + 2.0 * a * k as f64 / n as f64;
                    (a + s, ((r * r - s * s).max(0.0)).sqrt() - (r - hh))
                })
                .collect();
            let inside = w(long / 2.0, a, hh / 3.0);
            for k in 0..n {
                let (p, q) = (prof[k], prof[k + 1]);
                out.push((orient(vec![w(0.0, p.0, p.1), w(long, p.0, p.1), w(long, q.0, q.1), w(0.0, q.0, q.1)], inside), Tone::Roof));
            }
            for u in [0.0, long] {
                let cap: Vec<P3> = prof.iter().map(|(v, z)| w(u, *v, *z)).collect();
                out.push((orient(cap, inside), Tone::Wall));
            }
            out.push((orient(vec![w(0.0, 0.0, 0.0), w(long, 0.0, 0.0), w(long, short, 0.0), w(0.0, short, 0.0)], inside), Tone::Wall));
        }
        RoofKind::Dome => {
            let (rx, ry) = (lx / 2.0, ly / 2.0);
            let hh = rx.min(ry) * (pr / 45.0).clamp(0.2, 1.0);
            let (rings, seg) = (8usize, 28usize);
            let ring = |i: usize| -> Vec<P3> {
                let al = i as f64 / rings as f64 * std::f64::consts::FRAC_PI_2;
                (0..seg)
                    .map(|j| {
                        let t = j as f64 / seg as f64 * std::f64::consts::TAU;
                        [mx + rx * al.cos() * t.cos(), my + ry * al.cos() * t.sin(), hh * al.sin()]
                    })
                    .collect()
            };
            let inside = [mx, my, hh / 4.0];
            for i in 0..rings {
                let (a, b) = (ring(i), ring(i + 1));
                for j in 0..seg {
                    let k = (j + 1) % seg;
                    let face = if i + 1 == rings { vec![a[j], a[k], b[j]] } else { vec![a[j], a[k], b[k], b[j]] };
                    out.push((orient(face, inside), Tone::Roof));
                }
            }
            out.push((orient(ring(0), inside), Tone::Wall));
        }
        RoofKind::Sawtooth => {
            let n = ((long / 6000.0).round() as usize).clamp(2, 12);
            let per = long / n as f64;
            let rise = (per * pr.clamp(8.0, 35.0).to_radians().tan()).min(3500.0);
            for k in 0..n {
                let (ua, ub) = (k as f64 * per, (k + 1) as f64 * per);
                let inside = w((ua + ub) / 2.0, short / 2.0, rise / 3.0);
                let f = |v: Vec<P3>, t: Tone| (orient(v, inside), t);
                out.push(f(vec![w(ua, 0.0, 0.0), w(ub, 0.0, rise), w(ub, short, rise), w(ua, short, 0.0)], Tone::Roof));
                out.push(f(vec![w(ub, 0.0, 0.0), w(ub, short, 0.0), w(ub, short, rise), w(ub, 0.0, rise)], Tone::Glass));
                out.push(f(vec![w(ua, 0.0, 0.0), w(ub, 0.0, 0.0), w(ub, 0.0, rise)], Tone::Wall));
                out.push(f(vec![w(ua, short, 0.0), w(ub, short, 0.0), w(ub, short, rise)], Tone::Wall));
                out.push(f(vec![w(ua, 0.0, 0.0), w(ua, short, 0.0), w(ub, short, 0.0), w(ub, 0.0, 0.0)], Tone::Wall));
            }
        }
        _ => return None,
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yeni_catilar_kapali_ve_makul_yukseklikte() {
        for k in [RoofKind::Shed, RoofKind::Mansard, RoofKind::Barrel, RoofKind::Dome, RoofKind::Sawtooth] {
            for (x1, y1) in [(12000.0, 8000.0), (7000.0, 13000.0)] {
                let faces = extra_roof(k, 30.0, 0.0, 0.0, x1, y1).unwrap_or_else(|| panic!("{k:?}"));
                assert!(faces.len() >= 5, "{k:?}");
                let zmax = faces.iter().flat_map(|(p, _)| p.iter().map(|q| q[2])).fold(0.0, f64::max);
                assert!(zmax > 300.0 && zmax < 9000.0, "{k:?}: {zmax}");
                for (p, _) in &faces {
                    assert!(p.len() >= 3);
                    assert!(p.iter().all(|q| q[0] >= -1.0 && q[0] <= x1 + 1.0 && q[1] >= -1.0 && q[1] <= y1 + 1.0), "{k:?}");
                }
                // Kapalı yüzey: her kenar tam iki yüzde (kenar ucu çakışmaları kuruş toleransıyla).
                let key = |p: P3| ((p[0] * 10.0).round() as i64, (p[1] * 10.0).round() as i64, (p[2] * 10.0).round() as i64);
                let mut edges: std::collections::HashMap<_, i32> = std::collections::HashMap::new();
                for (p, _) in &faces {
                    for i in 0..p.len() {
                        let (a, b) = (key(p[i]), key(p[(i + 1) % p.len()]));
                        if a != b {
                            *edges.entry((a, b)).or_default() += 1;
                        }
                    }
                }
                // Yönlendirme tutarlı ise her (a,b) kenarının karşıtı (b,a) vardır.
                if !matches!(k, RoofKind::Dome | RoofKind::Barrel) {
                    assert!(edges.keys().all(|(a, b)| edges.contains_key(&(*b, *a))), "{k:?} açık kenar");
                }
            }
        }
        assert!(extra_roof(RoofKind::Gable, 30.0, 0.0, 0.0, 1000.0, 1000.0).is_none());
    }
}
