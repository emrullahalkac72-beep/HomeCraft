//! Kapı, pencere ve duvar açıklıkları. Her açıklık bir duvara bağlıdır;
//! konumu duvar başlangıcından merkeze olan mesafedir, duvar taşınınca birlikte gider.

use crate::geometry::*;
use crate::walls::{Wall, WallKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OpeningKind {
    EntranceDoor,
    SingleDoor,
    DoubleDoor,
    SlidingDoor,
    BalconyDoor,
    Passage,
    Window,
    SlidingWindow,
    SmallWindow,
    FrenchWindow,
}

impl OpeningKind {
    pub const ALL: [OpeningKind; 10] = [
        Self::SingleDoor,
        Self::DoubleDoor,
        Self::SlidingDoor,
        Self::EntranceDoor,
        Self::BalconyDoor,
        Self::Passage,
        Self::Window,
        Self::SlidingWindow,
        Self::SmallWindow,
        Self::FrenchWindow,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::EntranceDoor => "Dış (giriş) kapısı",
            Self::SingleDoor => "Tek kanatlı iç kapı",
            Self::DoubleDoor => "Çift kanatlı kapı",
            Self::SlidingDoor => "Sürgülü kapı",
            Self::BalconyDoor => "Balkon kapısı",
            Self::Passage => "Kapısız geçiş",
            Self::Window => "Çift açılım pencere",
            Self::SlidingWindow => "Sürme pencere",
            Self::SmallWindow => "Vasistas (küçük)",
            Self::FrenchWindow => "Boydan pencere",
        }
    }
    pub fn is_window(self) -> bool {
        matches!(self, Self::Window | Self::SlidingWindow | Self::SmallWindow | Self::FrenchWindow)
    }
    pub fn is_door(self) -> bool {
        !self.is_window()
    }
    pub fn swings(self) -> bool {
        matches!(self, Self::EntranceDoor | Self::SingleDoor | Self::DoubleDoor | Self::BalconyDoor)
    }
    /// (genişlik, yükseklik, denizlik) mm.
    pub fn defaults(self) -> (f64, f64, f64) {
        match self {
            Self::EntranceDoor => (1000.0, 2200.0, 0.0),
            Self::SingleDoor => (900.0, 2100.0, 0.0),
            Self::DoubleDoor => (1500.0, 2100.0, 0.0),
            Self::SlidingDoor => (1400.0, 2100.0, 0.0),
            Self::BalconyDoor => (900.0, 2200.0, 0.0),
            Self::Passage => (1100.0, 2200.0, 0.0),
            Self::Window => (1400.0, 1300.0, 900.0),
            Self::SlidingWindow => (2000.0, 1300.0, 900.0),
            Self::SmallWindow => (600.0, 600.0, 1600.0),
            Self::FrenchWindow => (1800.0, 2100.0, 100.0),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Opening {
    pub id: u64,
    pub wall: u64,
    pub offset: f64,
    pub width: f64,
    pub height: f64,
    pub sill: f64,
    pub kind: OpeningKind,
    /// Menteşe tarafını değiştirir.
    #[serde(default)]
    pub flip_hinge: bool,
    /// Açılma yönünü (duvarın diğer yüzüne) değiştirir.
    #[serde(default)]
    pub flip_swing: bool,
}

impl Opening {
    pub fn new(id: u64, wall: u64, offset: f64, kind: OpeningKind) -> Self {
        let (width, height, sill) = kind.defaults();
        Self { id, wall, offset, width, height, sill, kind, flip_hinge: false, flip_swing: false }
    }
    pub fn endpoints(&self, w: &Wall) -> (Pt, Pt) {
        (w.point_at(self.offset - self.width / 2.0), w.point_at(self.offset + self.width / 2.0))
    }
    pub fn center(&self, w: &Wall) -> Pt {
        w.point_at(self.offset)
    }
    /// Açılan kanatların (menteşe, kapalı uç, açık uç) listesi.
    pub fn leaves(&self, w: &Wall) -> Vec<(Pt, Pt, Pt)> {
        if !self.kind.swings() {
            return Vec::new();
        }
        let (mut p, mut q) = self.endpoints(w);
        if self.flip_hinge {
            std::mem::swap(&mut p, &mut q);
        }
        let side = if self.flip_swing { -1.0 } else { 1.0 };
        let n = w.tangent_at(self.offset).perp() * side;
        let face = n * (w.thickness / 2.0);
        let (p, q) = (p + face, q + face);
        if self.kind == OpeningKind::DoubleDoor {
            let m = p.lerp(q, 0.5);
            let r = self.width / 2.0;
            vec![(p, m, p + n * r), (q, m, q + n * r)]
        } else {
            vec![(p, q, p + n * self.width)]
        }
    }
    /// Kapı süpürme alanı (çakışma kontrolü için dışbükey yaklaşım).
    pub fn swing_zones(&self, w: &Wall) -> Vec<Vec<Pt>> {
        self.leaves(w)
            .into_iter()
            .map(|(hinge, closed, open)| {
                let r = hinge.dist(closed);
                let a = (closed - hinge).norm();
                let b = (open - hinge).norm();
                let mid = hinge + (a + b).norm() * r;
                vec![hinge, closed, mid, open]
            })
            .collect()
    }
}

/// Açıklığın duvara uygunluğunu denetler; sorun varsa Türkçe açıklama döner.
pub fn placement_error(o: &Opening, w: &Wall, walls: &[Wall], others: &[Opening]) -> Option<String> {
    if w.kind == WallKind::Railing {
        return Some("Korkuluk üzerine kapı/pencere yerleştirilemez.".into());
    }
    if o.width < 300.0 || o.height < 300.0 {
        return Some("Açıklık ölçüleri en az 30 cm olmalıdır.".into());
    }
    if o.offset - o.width / 2.0 < 0.0 || o.offset + o.width / 2.0 > w.length() + EPS {
        return Some(format!("{} duvar sınırlarını aşıyor.", o.kind.label()));
    }
    if others
        .iter()
        .any(|p| p.id != o.id && p.wall == o.wall && (p.offset - o.offset).abs() < (p.width + o.width) / 2.0 - EPS)
    {
        return Some("Aynı duvarda iki açıklık çakışıyor.".into());
    }
    let (from, to) = (o.offset - o.width / 2.0, o.offset + o.width / 2.0);
    for other in walls.iter().filter(|x| x.id != w.id) {
        for end in [other.a, other.b] {
            let (at, dist) = w.project(end);
            let joins = dist <= if w.is_curved() { 5.0 } else { EPS };
            let along = other.tangent_at(if end == other.a { 0.0 } else { other.length() });
            if joins && along.cross(w.tangent_at(at)).abs() > 0.2 {
                let h = other.thickness / 2.0;
                if at > from - h + EPS && at < to + h - EPS {
                    return Some(format!("{} bir duvar birleşimine denk geliyor.", o.kind.label()));
                }
            }
        }
    }
    if o.kind == OpeningKind::EntranceDoor && w.kind != WallKind::Exterior {
        return Some("Giriş kapısı dış duvarda olmalıdır.".into());
    }
    None
}

/// Duvar üzerinde `p` noktasına en yakın geçerli ofset (kenarlara taşmayacak şekilde).
pub fn offset_for(w: &Wall, p: Pt, width: f64) -> f64 {
    let t = w.project(p).0;
    let lo = width / 2.0 + 50.0;
    let hi = w.length() - width / 2.0 - 50.0;
    if hi < lo {
        w.length() / 2.0
    } else {
        ((t / 10.0).round() * 10.0).clamp(lo, hi)
    }
}
