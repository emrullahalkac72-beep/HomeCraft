//! Mobilya, donatı ve yapı elemanı (merdiven, kolon, kiriş) kütüphanesi.
//! Her nesne yerel koordinatta (merkez 0,0; +y ön yüz) 2B sembol ve 3B kutulardan oluşur.

use crate::geometry::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FurnitureKind {
    DoubleBed,
    SingleBed,
    Nightstand,
    Wardrobe,
    Desk,
    Chair,
    Bookshelf,
    Sofa,
    Armchair,
    CoffeeTable,
    TvUnit,
    DiningTable4,
    DiningTable6,
    KitchenCounter,
    KitchenSink,
    Stove,
    Fridge,
    Dishwasher,
    WashingMachine,
    Washbasin,
    Toilet,
    Shower,
    Bathtub,
    ShoeCabinet,
    Car,
    Plant,
    Stairs,
    Column,
    Beam,
}

/// 3B kutu: yerel (x0,y0,x1,y1) taban, z0..z1 yükseklik (mm) ve renk.
pub type Box3 = ([f64; 4], f64, f64, [u8; 3]);

impl FurnitureKind {
    pub const ALL: [FurnitureKind; 29] = [
        Self::DoubleBed,
        Self::SingleBed,
        Self::Nightstand,
        Self::Wardrobe,
        Self::Desk,
        Self::Chair,
        Self::Bookshelf,
        Self::Sofa,
        Self::Armchair,
        Self::CoffeeTable,
        Self::TvUnit,
        Self::DiningTable4,
        Self::DiningTable6,
        Self::KitchenCounter,
        Self::KitchenSink,
        Self::Stove,
        Self::Fridge,
        Self::Dishwasher,
        Self::WashingMachine,
        Self::Washbasin,
        Self::Toilet,
        Self::Shower,
        Self::Bathtub,
        Self::ShoeCabinet,
        Self::Car,
        Self::Plant,
        Self::Stairs,
        Self::Column,
        Self::Beam,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::DoubleBed => "Çift kişilik yatak",
            Self::SingleBed => "Tek kişilik yatak",
            Self::Nightstand => "Komodin",
            Self::Wardrobe => "Gardırop",
            Self::Desk => "Çalışma masası",
            Self::Chair => "Sandalye",
            Self::Bookshelf => "Kitaplık",
            Self::Sofa => "Üçlü koltuk",
            Self::Armchair => "Tekli koltuk",
            Self::CoffeeTable => "Sehpa",
            Self::TvUnit => "TV ünitesi",
            Self::DiningTable4 => "4 kişilik yemek masası",
            Self::DiningTable6 => "6 kişilik yemek masası",
            Self::KitchenCounter => "Mutfak tezgâhı ve dolap",
            Self::KitchenSink => "Evye dolabı",
            Self::Stove => "Ocak / fırın",
            Self::Fridge => "Buzdolabı",
            Self::Dishwasher => "Bulaşık makinesi",
            Self::WashingMachine => "Çamaşır makinesi",
            Self::Washbasin => "Lavabo",
            Self::Toilet => "Klozet",
            Self::Shower => "Duşakabin",
            Self::Bathtub => "Küvet",
            Self::ShoeCabinet => "Portmanto",
            Self::Car => "Otomobil",
            Self::Plant => "Saksı bitkisi",
            Self::Stairs => "Merdiven",
            Self::Column => "Kolon",
            Self::Beam => "Kiriş",
        }
    }

    pub fn category(self) -> &'static str {
        match self {
            Self::DoubleBed | Self::SingleBed | Self::Nightstand | Self::Wardrobe => "Yatak odası",
            Self::Desk | Self::Chair | Self::Bookshelf => "Çalışma",
            Self::Sofa | Self::Armchair | Self::CoffeeTable | Self::TvUnit | Self::Plant => "Salon",
            Self::DiningTable4 | Self::DiningTable6 => "Yemek",
            Self::KitchenCounter | Self::KitchenSink | Self::Stove | Self::Fridge | Self::Dishwasher => "Mutfak",
            Self::WashingMachine | Self::Washbasin | Self::Toilet | Self::Shower | Self::Bathtub => "Banyo",
            Self::ShoeCabinet | Self::Car => "Antre / Garaj",
            Self::Stairs | Self::Column | Self::Beam => "Yapı elemanları",
        }
    }

    /// (genişlik, derinlik, yükseklik) mm.
    pub fn size(self) -> (f64, f64, f64) {
        match self {
            Self::DoubleBed => (1600.0, 2000.0, 550.0),
            Self::SingleBed => (900.0, 2000.0, 550.0),
            Self::Nightstand => (450.0, 400.0, 500.0),
            Self::Wardrobe => (1600.0, 600.0, 2200.0),
            Self::Desk => (1400.0, 700.0, 750.0),
            Self::Chair => (450.0, 450.0, 900.0),
            Self::Bookshelf => (900.0, 300.0, 1900.0),
            Self::Sofa => (2100.0, 900.0, 800.0),
            Self::Armchair => (850.0, 850.0, 800.0),
            Self::CoffeeTable => (1000.0, 600.0, 420.0),
            Self::TvUnit => (1800.0, 400.0, 500.0),
            Self::DiningTable4 => (1300.0, 1600.0, 750.0),
            Self::DiningTable6 => (1800.0, 1800.0, 750.0),
            Self::KitchenCounter => (1200.0, 600.0, 900.0),
            Self::KitchenSink => (800.0, 600.0, 900.0),
            Self::Stove => (600.0, 600.0, 900.0),
            Self::Fridge => (700.0, 700.0, 1850.0),
            Self::Dishwasher => (600.0, 600.0, 850.0),
            Self::WashingMachine => (600.0, 600.0, 850.0),
            Self::Washbasin => (600.0, 450.0, 850.0),
            Self::Toilet => (400.0, 650.0, 800.0),
            Self::Shower => (900.0, 900.0, 2000.0),
            Self::Bathtub => (1700.0, 750.0, 580.0),
            Self::ShoeCabinet => (900.0, 350.0, 1900.0),
            Self::Car => (1850.0, 4500.0, 1500.0),
            Self::Plant => (400.0, 400.0, 1100.0),
            Self::Stairs => (1100.0, 3600.0, 2900.0),
            Self::Column => (300.0, 300.0, 2900.0),
            Self::Beam => (3000.0, 250.0, 400.0),
        }
    }

    /// Zemindeki diğer nesnelerle çakışması anlamsız olanlar (tavandaki kiriş) hariç.
    pub fn solid(self) -> bool {
        self != Self::Beam
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Furniture {
    pub id: u64,
    pub kind: FurnitureKind,
    pub pos: Pt,
    pub rot: f64,
    pub w: f64,
    pub d: f64,
    pub h: f64,
}

/// 2B sembol parçası (yerel koordinat).
pub enum Glyph {
    Poly(Vec<Pt>, bool),
    Line(Pt, Pt),
    Circle(Pt, f64),
}

impl Furniture {
    pub fn new(id: u64, kind: FurnitureKind, pos: Pt, rot: f64) -> Self {
        let (w, d, h) = kind.size();
        Self { id, kind, pos, rot, w, d, h }
    }
    pub fn corners(&self) -> [Pt; 4] {
        oriented_rect(self.pos, self.w, self.d, self.rot)
    }
    pub fn world(&self, p: Pt) -> Pt {
        (self.pos + p).rotate_about(self.pos, self.rot)
    }
    pub fn hit(&self, p: Pt) -> bool {
        point_in_polygon(p, &self.corners())
    }

    /// Ölçeklenebilir 2B sembol. Koordinatlar w×d kutusuna oranlıdır.
    pub fn glyphs(&self) -> Vec<Glyph> {
        use FurnitureKind as K;
        let (w, d) = (self.w, self.d);
        let at = |x: f64, y: f64| pt((x - 0.5) * w, (y - 0.5) * d);
        let rect = |x0, y0, x1, y1| Glyph::Poly(vec![at(x0, y0), at(x1, y0), at(x1, y1), at(x0, y1)], false);
        let line = |x0, y0, x1, y1| Glyph::Line(at(x0, y0), at(x1, y1));
        let circle = |x, y, r: f64| Glyph::Circle(at(x, y), r * w.min(d));
        let mut g = vec![Glyph::Poly(vec![at(0.0, 0.0), at(1.0, 0.0), at(1.0, 1.0), at(0.0, 1.0)], true)];
        match self.kind {
            K::DoubleBed => g.extend([rect(0.08, 0.05, 0.46, 0.22), rect(0.54, 0.05, 0.92, 0.22), line(0.0, 0.32, 1.0, 0.32)]),
            K::SingleBed => g.extend([rect(0.15, 0.05, 0.85, 0.22), line(0.0, 0.32, 1.0, 0.32)]),
            K::Nightstand | K::Plant => g.push(circle(0.5, 0.5, 0.3)),
            K::Wardrobe => g.extend([line(0.5, 0.0, 0.5, 1.0), line(0.0, 0.0, 0.5, 1.0), line(0.5, 0.0, 1.0, 1.0)]),
            K::Desk => g.extend([rect(0.35, 0.1, 0.65, 0.3)]),
            K::Chair => g.push(line(0.0, 0.2, 1.0, 0.2)),
            K::Bookshelf | K::ShoeCabinet => g.extend([line(0.33, 0.0, 0.33, 1.0), line(0.66, 0.0, 0.66, 1.0)]),
            K::Sofa => g.extend([line(0.0, 0.25, 1.0, 0.25), line(0.08, 0.25, 0.08, 1.0), line(0.92, 0.25, 0.92, 1.0), line(0.36, 0.25, 0.36, 1.0), line(0.64, 0.25, 0.64, 1.0)]),
            K::Armchair => g.extend([line(0.0, 0.25, 1.0, 0.25), line(0.18, 0.25, 0.18, 1.0), line(0.82, 0.25, 0.82, 1.0)]),
            K::CoffeeTable => g.push(rect(0.1, 0.15, 0.9, 0.85)),
            K::TvUnit => g.push(line(0.15, 0.5, 0.85, 0.5)),
            K::DiningTable4 | K::DiningTable6 => {
                g.clear();
                let n = if self.kind == K::DiningTable6 { 3 } else { 2 };
                g.push(rect(0.05, 0.28, 0.95, 0.72));
                for i in 0..n {
                    let x = (i as f64 + 0.5) / n as f64;
                    let hw = 0.32 / n as f64;
                    g.push(rect(x - hw, 0.02, x + hw, 0.24));
                    g.push(rect(x - hw, 0.76, x + hw, 0.98));
                }
            }
            K::KitchenCounter => g.push(line(0.0, 0.92, 1.0, 0.92)),
            K::KitchenSink => g.extend([rect(0.15, 0.18, 0.85, 0.82), circle(0.5, 0.5, 0.07)]),
            K::Stove => g.extend([circle(0.28, 0.28, 0.16), circle(0.72, 0.28, 0.16), circle(0.28, 0.72, 0.16), circle(0.72, 0.72, 0.16)]),
            K::Fridge => g.extend([line(0.0, 0.9, 1.0, 0.9), line(0.1, 0.9, 0.1, 1.0)]),
            K::Dishwasher => g.extend([line(0.0, 0.85, 1.0, 0.85), line(0.0, 0.0, 1.0, 0.85)]),
            K::WashingMachine => g.extend([circle(0.5, 0.55, 0.32), line(0.0, 0.15, 1.0, 0.15)]),
            K::Washbasin => g.extend([circle(0.5, 0.55, 0.36), circle(0.5, 0.18, 0.06)]),
            K::Toilet => {
                g.clear();
                g.push(rect(0.0, 0.0, 1.0, 0.28));
                g.push(Glyph::Poly(
                    (0..20)
                        .map(|i| {
                            let a = i as f64 / 20.0 * std::f64::consts::TAU;
                            at(0.5 + 0.42 * a.cos(), 0.64 + 0.36 * a.sin())
                        })
                        .collect(),
                    true,
                ));
            }
            K::Shower => g.extend([line(0.0, 0.0, 1.0, 1.0), line(1.0, 0.0, 0.0, 1.0), circle(0.5, 0.5, 0.06)]),
            K::Bathtub => g.extend([rect(0.06, 0.1, 0.94, 0.9), circle(0.15, 0.5, 0.07)]),
            K::Car => g.extend([rect(0.08, 0.28, 0.92, 0.44), rect(0.08, 0.66, 0.92, 0.76), line(0.08, 0.44, 0.08, 0.66), line(0.92, 0.44, 0.92, 0.66)]),
            K::Stairs => {
                let steps = (d / 280.0).round().max(3.0) as usize;
                for i in 1..steps {
                    let y = i as f64 / steps as f64;
                    g.push(line(0.0, y, 1.0, y));
                }
                g.extend([line(0.5, 0.95, 0.5, 0.05), line(0.5, 0.05, 0.3, 0.14), line(0.5, 0.05, 0.7, 0.14)]);
            }
            K::Column => g.extend([line(0.0, 0.0, 1.0, 1.0), line(1.0, 0.0, 0.0, 1.0)]),
            K::Beam => {
                g.clear();
                g.extend([line(0.0, 0.0, 1.0, 0.0), line(0.0, 1.0, 1.0, 1.0), line(0.0, 0.5, 1.0, 0.5)]);
            }
        }
        g
    }

    pub fn boxes(&self) -> Vec<Box3> {
        use FurnitureKind as K;
        let (w, d, h) = (self.w, self.d, self.h);
        let b = |x0: f64, y0: f64, x1: f64, y1: f64, z0: f64, z1: f64, c: [u8; 3]| -> Box3 {
            ([(x0 - 0.5) * w, (y0 - 0.5) * d, (x1 - 0.5) * w, (y1 - 0.5) * d], z0 * h, z1 * h, c)
        };
        let wood = [166, 124, 82];
        let dark = [92, 70, 52];
        let white = [236, 238, 240];
        let fabric = [88, 118, 150];
        let steel = [176, 184, 190];
        match self.kind {
            K::DoubleBed | K::SingleBed => vec![b(0.0, 0.0, 1.0, 1.0, 0.0, 0.6, dark), b(0.02, 0.04, 0.98, 0.98, 0.6, 1.0, [225, 225, 235]), b(0.0, 0.0, 1.0, 0.04, 0.0, 1.8, dark)],
            K::Desk | K::DiningTable4 | K::DiningTable6 | K::CoffeeTable => {
                let (y0, y1) = if matches!(self.kind, K::DiningTable4 | K::DiningTable6) { (0.28, 0.72) } else { (0.0, 1.0) };
                let mut v = vec![b(0.03, y0, 0.97, y1, 0.92, 1.0, wood)];
                for (x, y) in [(0.05, y0), (0.89, y0), (0.05, y1 - 0.08), (0.89, y1 - 0.08)] {
                    v.push(b(x, y, x + 0.06, y + 0.08, 0.0, 0.92, dark));
                }
                if y0 > 0.0 {
                    let n = if self.kind == K::DiningTable6 { 3 } else { 2 };
                    for i in 0..n {
                        let x = (i as f64 + 0.5) / n as f64;
                        let hw = 0.3 / n as f64;
                        v.push(b(x - hw, 0.04, x + hw, 0.22, 0.0, 0.6, dark));
                        v.push(b(x - hw, 0.78, x + hw, 0.96, 0.0, 0.6, dark));
                    }
                }
                v
            }
            K::Chair => vec![b(0.0, 0.0, 1.0, 1.0, 0.45, 0.52, wood), b(0.0, 0.0, 1.0, 0.1, 0.52, 1.0, wood), b(0.1, 0.1, 0.9, 0.9, 0.0, 0.45, dark)],
            K::Sofa | K::Armchair => vec![b(0.0, 0.0, 1.0, 1.0, 0.0, 0.5, fabric), b(0.0, 0.0, 1.0, 0.25, 0.5, 1.0, fabric), b(0.0, 0.25, 0.1, 1.0, 0.5, 0.72, fabric), b(0.9, 0.25, 1.0, 1.0, 0.5, 0.72, fabric)],
            K::TvUnit => vec![b(0.0, 0.0, 1.0, 1.0, 0.0, 1.0, dark), b(0.2, 0.3, 0.8, 0.42, 1.1, 2.5, [25, 28, 32])],
            K::Wardrobe | K::Bookshelf | K::ShoeCabinet | K::Nightstand => vec![b(0.0, 0.0, 1.0, 1.0, 0.0, 1.0, wood)],
            K::KitchenCounter | K::KitchenSink | K::Stove | K::Dishwasher => {
                let top = if self.kind == K::Stove { [40, 42, 46] } else { [120, 120, 124] };
                vec![b(0.0, 0.0, 1.0, 0.95, 0.0, 0.94, white), b(0.0, 0.0, 1.0, 1.0, 0.94, 1.0, top)]
            }
            K::Fridge => vec![b(0.0, 0.0, 1.0, 1.0, 0.0, 1.0, steel)],
            K::WashingMachine => vec![b(0.0, 0.0, 1.0, 1.0, 0.0, 1.0, white), b(0.2, 1.0, 0.8, 1.02, 0.25, 0.7, steel)],
            K::Washbasin => vec![b(0.3, 0.1, 0.7, 0.6, 0.0, 0.85, white), b(0.0, 0.0, 1.0, 1.0, 0.85, 1.0, white)],
            K::Toilet => vec![b(0.0, 0.0, 1.0, 0.28, 0.0, 1.0, white), b(0.1, 0.28, 0.9, 1.0, 0.0, 0.52, white)],
            K::Shower => vec![b(0.0, 0.0, 1.0, 1.0, 0.0, 0.05, white), b(0.0, 0.97, 1.0, 1.0, 0.05, 1.0, [150, 200, 215])],
            K::Bathtub => vec![b(0.0, 0.0, 1.0, 1.0, 0.0, 0.85, white), b(0.06, 0.1, 0.94, 0.9, 0.85, 0.86, [170, 210, 230])],
            K::Car => vec![b(0.0, 0.0, 1.0, 1.0, 0.18, 0.62, [170, 50, 45]), b(0.06, 0.3, 0.94, 0.75, 0.62, 1.0, [120, 160, 180]), b(0.0, 0.1, 1.0, 0.25, 0.0, 0.3, [30, 30, 30]), b(0.0, 0.72, 1.0, 0.87, 0.0, 0.3, [30, 30, 30])],
            K::Plant => vec![b(0.25, 0.25, 0.75, 0.75, 0.0, 0.3, [150, 90, 60]), b(0.0, 0.0, 1.0, 1.0, 0.3, 1.0, [70, 130, 70])],
            K::Stairs => {
                let steps = (d / 280.0).round().max(3.0) as usize;
                (0..steps)
                    .map(|i| {
                        let y1 = 1.0 - i as f64 / steps as f64;
                        let y0 = 1.0 - (i + 1) as f64 / steps as f64;
                        b(0.0, y0, 1.0, y1, 0.0, (i + 1) as f64 / steps as f64, [190, 180, 165])
                    })
                    .collect()
            }
            K::Column => vec![b(0.0, 0.0, 1.0, 1.0, 0.0, 1.0, [150, 150, 150])],
            // Kiriş tavan altında asılıdır (z kat yüksekliğine göre renderer'da kaydırılır).
            K::Beam => vec![b(0.0, 0.0, 1.0, 1.0, 0.0, 1.0, [140, 140, 140])],
        }
    }
}
