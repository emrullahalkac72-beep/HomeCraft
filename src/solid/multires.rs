//! Çok çözünürlüklü ağ (Multires): taban ağ + her seviye için ayrıntı farkları.
//! Seviye `l` konumu = Catmull-Clark(seviye `l-1`) + `deltas[l]`. Bir seviyede yapılan köşe düzenlemeleri
//! o seviyenin farkı olarak saklanır; alt seviye değişince üst seviyeler buna uyar.

use super::csg::{self, P3};
use super::edit::MeshData;
use serde::{Deserialize, Serialize};
use std::hash::{Hash, Hasher};

pub const MAX_LEVEL: u32 = 5;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Multires {
    /// Görüntülenen seviye.
    pub level: u32,
    /// Seviye 0 topolojisi (konumlar `deltas[0]`da).
    pub base: MeshData,
    /// `deltas[0]`: taban konumları; `deltas[l]` (l ≥ 1): yumuşatılmış konumdan fark.
    pub deltas: Vec<Vec<P3>>,
    /// Görüntülenen seviyedeki yüz yapısının özeti (topoloji değişimini yakalamak için).
    pub sig: u64,
}

fn face_sig(faces: &[Vec<u32>]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    faces.hash(&mut h);
    h.finish()
}

fn build(base: &MeshData, deltas: &[Vec<P3>], lv: usize) -> Option<MeshData> {
    let mut m = MeshData { verts: deltas.first()?.clone(), faces: base.faces.clone(), face_finish: base.face_finish.clone(), multires: None };
    for l in 1..=lv {
        m.smooth_subdivide();
        let d = deltas.get(l)?;
        if m.verts.len() != d.len() {
            return None;
        }
        for (v, o) in m.verts.iter_mut().zip(d) {
            *v = csg::add(*v, *o);
        }
    }
    Some(m)
}

impl MeshData {
    /// (görüntülenen seviye, en yüksek seviye); Multires yoksa `None`.
    pub fn multires_info(&self) -> Option<(u32, u32)> {
        self.multires.as_ref().map(|m| (m.level, m.deltas.len() as u32 - 1))
    }

    /// Ağı Multires'e çevirir (seviye 0).
    pub fn multires_enable(&mut self) {
        if self.multires.is_some() {
            return;
        }
        let base = MeshData { verts: self.verts.clone(), faces: self.faces.clone(), face_finish: self.face_finish.clone(), multires: None };
        self.multires = Some(Box::new(Multires { level: 0, base, deltas: vec![self.verts.clone()], sig: face_sig(&self.faces) }));
    }

    /// Görüntülenen ağdaki değişiklikleri Multires verisine işler. Topoloji değiştiyse: seviye 0'da taban yenilenir
    /// (üst seviyeler silinir), üst seviyelerde Multires kaldırılır. Bir durum iletisi döndürebilir.
    pub fn multires_sync(&mut self) -> Option<String> {
        let mut mr = *self.multires.take()?;
        let lv = mr.level as usize;
        let same = face_sig(&self.faces) == mr.sig && mr.deltas.get(lv).is_some_and(|d| d.len() == self.verts.len());
        if same {
            if lv == 0 {
                mr.deltas[0] = self.verts.clone();
            } else {
                let prev = build(&mr.base, &mr.deltas, lv - 1).map(|mut p| {
                    p.smooth_subdivide();
                    p
                });
                match prev {
                    Some(p) if p.verts.len() == self.verts.len() => {
                        mr.deltas[lv] = self.verts.iter().zip(&p.verts).map(|(a, b)| csg::sub(*a, *b)).collect();
                    }
                    _ => return Some("Multires verisi tutarsız; kaldırıldı (ağ olduğu gibi kaldı).".into()),
                }
            }
            self.multires = Some(Box::new(mr));
            return None;
        }
        if lv == 0 {
            let lost = mr.deltas.len() > 1;
            mr.base = MeshData { verts: self.verts.clone(), faces: self.faces.clone(), face_finish: self.face_finish.clone(), multires: None };
            mr.deltas = vec![self.verts.clone()];
            mr.sig = face_sig(&self.faces);
            self.multires = Some(Box::new(mr));
            return lost.then(|| "Taban ağın topolojisi değişti; Multires üst seviyeleri sıfırlandı.".to_string());
        }
        Some("Üst seviyede topoloji değiştiği için Multires kaldırıldı (ağ olduğu gibi kaldı). Topolojiyi seviye 0'da düzenleyin.".into())
    }

    fn multires_show(&mut self, mut mr: Multires, lv: usize) -> Result<(), String> {
        let Some(m) = build(&mr.base, &mr.deltas, lv) else {
            return Err("Multires seviyesi kurulamadı.".into());
        };
        self.verts = m.verts;
        self.faces = m.faces;
        self.face_finish = m.face_finish;
        mr.level = lv as u32;
        mr.sig = face_sig(&self.faces);
        self.multires = Some(Box::new(mr));
        Ok(())
    }

    /// Seviyeye geçer (0..=en yüksek).
    pub fn multires_goto(&mut self, lv: u32) -> Result<(), String> {
        if let Some(msg) = self.multires_sync() {
            return Err(msg);
        }
        let Some(mr) = self.multires.take() else { return Err("Multires yok.".into()) };
        let top = mr.deltas.len() as u32 - 1;
        let lv = lv.min(top) as usize;
        let backup = (*mr).clone();
        self.multires_show(*mr, lv).map_err(|e| {
            self.multires = Some(Box::new(backup));
            e
        })
    }

    /// Yeni (en üst) seviye ekler ve ona geçer. Dönen: yeni seviye.
    pub fn multires_add_level(&mut self) -> Result<u32, String> {
        if let Some(msg) = self.multires_sync() {
            return Err(msg);
        }
        let Some(mut mr) = self.multires.take().map(|b| *b) else { return Err("Multires yok.".into()) };
        let top = mr.deltas.len() - 1;
        if top as u32 >= MAX_LEVEL {
            self.multires = Some(Box::new(mr));
            return Err(format!("En fazla {MAX_LEVEL} seviye eklenebilir."));
        }
        let Some(mut m) = build(&mr.base, &mr.deltas, top) else {
            self.multires = Some(Box::new(mr));
            return Err("Multires seviyesi kurulamadı.".into());
        };
        m.smooth_subdivide();
        mr.deltas.push(vec![[0.0; 3]; m.verts.len()]);
        self.multires_show(mr, top + 1)?;
        Ok(top as u32 + 1)
    }

    /// Görüntülenen seviyedeki ayrıntıyı (düzenlemeleri) siler; yüzey yumuşatılmış hâline döner.
    pub fn multires_reset_level(&mut self) -> Result<(), String> {
        if let Some(msg) = self.multires_sync() {
            return Err(msg);
        }
        let Some(mut mr) = self.multires.take().map(|b| *b) else { return Err("Multires yok.".into()) };
        let lv = mr.level as usize;
        if lv > 0 {
            let n = mr.deltas[lv].len();
            mr.deltas[lv] = vec![[0.0; 3]; n];
        }
        self.multires_show(mr, lv)
    }

    /// Görüntülenen seviyenin üstündeki seviyeleri siler.
    pub fn multires_trim(&mut self) -> Result<(), String> {
        if let Some(msg) = self.multires_sync() {
            return Err(msg);
        }
        let Some(mut mr) = self.multires.take().map(|b| *b) else { return Err("Multires yok.".into()) };
        let lv = mr.level as usize;
        mr.deltas.truncate(lv + 1);
        self.multires = Some(Box::new(mr));
        Ok(())
    }

    /// Görüntülenen seviyeyi kalıcı ağ yapar (Multires biter).
    pub fn multires_apply(&mut self) {
        self.multires_sync();
        self.multires = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solid::mesh;

    fn cube() -> MeshData {
        MeshData::from_polys(&mesh::cuboid(1000.0, 1000.0, 1000.0, 0.0, 1, [1, 2, 3]))
    }

    #[test]
    fn seviye_ekle_gec_ve_ayrinti_korunur() {
        let mut m = cube();
        m.multires_enable();
        let f0 = m.faces.len();
        assert_eq!(m.multires_add_level().unwrap(), 1);
        assert_eq!(m.faces.len(), 24);
        assert_eq!(m.multires_add_level().unwrap(), 2);
        assert_eq!(m.faces.len(), 96);
        // Seviye 2'de bir köşeyi oynat, seviye 0'a dön, tekrar 2'ye çık: ayrıntı korunmalı.
        m.verts[5][2] += 123.0;
        let moved = m.verts[5];
        m.multires_goto(0).unwrap();
        assert_eq!(m.faces.len(), f0);
        m.multires_goto(2).unwrap();
        assert!(csg::len(csg::sub(m.verts[5], moved)) < 1e-6, "{:?} {:?}", m.verts[5], moved);
    }

    #[test]
    fn alt_seviye_duzenlemesi_ustu_surukler() {
        let mut m = cube();
        m.multires_enable();
        m.multires_add_level().unwrap();
        let before = m.verts.clone();
        m.multires_goto(0).unwrap();
        for v in &mut m.verts {
            v[2] += 500.0;
        }
        m.multires_goto(1).unwrap();
        assert!(m.verts.iter().zip(&before).all(|(a, b)| (a[2] - b[2] - 500.0).abs() < 1e-6));
    }

    #[test]
    fn ust_seviyede_topoloji_degisirse_kalkar() {
        let mut m = cube();
        m.multires_enable();
        m.multires_add_level().unwrap();
        m.faces.pop();
        assert!(m.multires_sync().is_some());
        assert!(m.multires.is_none());
    }

    #[test]
    fn uygula_kalici_yapar_ve_seviye_sifirlanir() {
        let mut m = cube();
        m.multires_enable();
        m.multires_add_level().unwrap();
        m.verts[3][0] += 77.0;
        m.multires_reset_level().unwrap();
        // Ayrıntı silindi: ağ yumuşatılmış küpün aynısı.
        let mut s = cube();
        s.smooth_subdivide();
        assert!(m.verts.iter().zip(&s.verts).all(|(a, b)| csg::len(csg::sub(*a, *b)) < 1e-6));
        m.multires_apply();
        assert!(m.multires.is_none() && m.faces.len() == 24);
    }

    #[test]
    fn multires_seri_hale_gelir() {
        let mut m = cube();
        m.multires_enable();
        m.multires_add_level().unwrap();
        let s = serde_json::to_string(&m).unwrap();
        let back: MeshData = serde_json::from_str(&s).unwrap();
        assert_eq!(back, m);
    }
}
