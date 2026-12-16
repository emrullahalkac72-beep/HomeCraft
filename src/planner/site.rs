//! Çok bloklu site: her blok ayrı bir apartman olarak üretilir, sonra aynı arsaya sıra sıra
//! yerleştirilip kat kat birleştirilir. Bloklar farklı kat ve daire sayısında olabilir.

use super::*;
use crate::geometry::{pt, Pt};
use crate::project::{floor_name, Floor};

pub const MAX_BLOCKS: usize = 8;

/// Blok harfi: 1 → "A".
pub fn block_letter(block: u32) -> char {
    (b'A' + (block.saturating_sub(1) % 26) as u8) as char
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct BlockPlan {
    pub apartments: Vec<Apartment>,
    pub floors: u32,
    /// Tek kat yeniden üretilirken korunacak ölçü ve kat holünün yeri.
    #[serde(skip)]
    pub keep: Option<(Frame, Pt)>,
    /// Bu blok üretilen katta yok (daha alçak).
    #[serde(skip)]
    pub skip: bool,
}

impl Default for BlockPlan {
    fn default() -> Self {
        Self { apartments: vec![Apartment::default(); 4], floors: 4, keep: None, skip: false }
    }
}

impl PlanInput {
    pub fn block_count(&self) -> usize {
        1 + self.extra_blocks.len()
    }

    /// Yeni bloklar son bloğun kopyası olarak eklenir.
    pub fn set_block_count(&mut self, n: usize) {
        let n = n.clamp(1, MAX_BLOCKS);
        let last = self.extra_blocks.last().cloned().unwrap_or(BlockPlan { apartments: self.apartments.clone(), floors: self.block_floors, keep: None, skip: false });
        self.extra_blocks.resize(n - 1, last);
    }

    /// `i`. bloğun daireleri ve kat sayısı (0 = A blok).
    pub fn block_mut(&mut self, i: usize) -> (&mut Vec<Apartment>, &mut u32) {
        match i.checked_sub(1).filter(|j| *j < self.extra_blocks.len()) {
            Some(j) => {
                let b = &mut self.extra_blocks[j];
                (&mut b.apartments, &mut b.floors)
            }
            None => (&mut self.apartments, &mut self.block_floors),
        }
    }

    pub fn all_blocks(&self) -> Vec<BlockPlan> {
        let first = BlockPlan { apartments: self.apartments.clone(), floors: self.block_floors, keep: self.first_keep, skip: self.first_skip };
        std::iter::once(first).chain(self.extra_blocks.iter().cloned()).collect()
    }
}

/// Kattaki her şeyi taşır (açıklıklar duvarla birlikte gelir).
fn shift(f: &mut Floor, d: Pt) {
    for w in &mut f.walls {
        (w.a, w.b) = (w.a + d, w.b + d);
    }
    f.rooms.iter_mut().for_each(|r| r.seed = r.seed + d);
    f.furniture.iter_mut().for_each(|x| x.pos = x.pos + d);
}

pub(super) fn generate(input: &PlanInput, count: usize, next_id: &mut dyn FnMut() -> u64) -> Result<PlanResult, Vec<String>> {
    if input.block_count() > MAX_BLOCKS {
        return Err(vec![format!("En fazla {MAX_BLOCKS} blok yapılabilir.")]);
    }
    let blocks = input.all_blocks();
    let mut warnings = Vec::new();
    let mut results = Vec::new();
    for (i, b) in blocks.iter().enumerate() {
        if b.skip {
            continue;
        }
        let number = i as u32 + 1;
        let letter = block_letter(number);
        let mut sub = input.clone();
        sub.extra_blocks = Vec::new();
        sub.apartments = b.apartments.clone();
        sub.block_floors = b.floors;
        sub.frame = b.keep.map(|k| k.0);
        let r = super::block::generate(&sub, count, next_id).map_err(|e| e.into_iter().map(|m| format!("{letter} blok: {m}")).collect::<Vec<_>>())?;
        warnings.extend(r.warnings.into_iter().map(|m| format!("{letter} blok: {m}")));
        results.push((number, b.clone(), r.alternatives));
    }
    let most = results.iter().map(|r| r.2.len()).max().unwrap_or(0);
    if most == 0 {
        return Err(vec!["Üretilecek blok yok.".into()]);
    }
    let gap = input.block_gap.clamp(4.0, 50.0) * 1000.0;
    let per_row = input.blocks_per_row.clamp(1, MAX_BLOCKS as u32) as usize;
    let alternatives = (0..most.min(count))
        .map(|k| {
            let mut picks: Vec<(u32, Option<(Frame, Pt)>, Alternative)> = results.iter().map(|(n, b, alts)| (*n, b.keep, alts[k.min(alts.len() - 1)].clone())).collect();
            // Yerleşim: sıra sıra, ön cepheler aynı hizada.
            let boxes: Vec<_> = picks.iter().map(|p| p.2.floors[0].bounds()).collect();
            let mut offsets = Vec::new();
            let mut top = 0.0;
            for row in boxes.chunks(per_row) {
                let depth = row.iter().map(|b| b.height()).fold(0.0, f64::max);
                let mut x = 0.0;
                for b in row {
                    offsets.push(pt(x - b.min.x, top + depth - b.max.y));
                    x += b.width() + gap;
                }
                top += depth + gap;
            }
            let height = picks.iter().map(|p| p.2.floors.len()).max().unwrap_or(1);
            let mut floors: Vec<Floor> = (0..height).map(|i| Floor { name: floor_name(i), ..Default::default() }).collect();
            let (mut areas, mut notes, mut score) = (Vec::new(), Vec::new(), None::<Score>);
            let mut total = 0.0;
            for (i, (number, keep, alt)) in picks.iter_mut().enumerate() {
                let letter = block_letter(*number);
                let offset = match keep {
                    // Mevcut kat holünün yerine oturt.
                    Some((_, anchor)) => Frame::hall_corner(&alt.floors[0]).map_or(offsets[i], |p| *anchor - p),
                    None => offsets[i],
                };
                for (level, mut f) in std::mem::take(&mut alt.floors).into_iter().enumerate() {
                    shift(&mut f, offset);
                    for r in &mut f.rooms {
                        r.block = *number;
                        r.name = format!("{letter} · {}", r.name);
                    }
                    let out = &mut floors[level];
                    out.walls.append(&mut f.walls);
                    out.openings.append(&mut f.openings);
                    out.rooms.append(&mut f.rooms);
                    out.furniture.append(&mut f.furniture);
                }
                areas.extend(alt.areas.drain(..).map(|(f, name, target, net)| (f, format!("{letter} · {name}"), target, net)));
                notes.extend(alt.warnings.drain(..).map(|m| format!("{letter} blok: {m}")));
                total += alt.score.total;
                score.get_or_insert(alt.score);
            }
            let mut score = score.unwrap_or_default();
            score.total = total / picks.len() as f64;
            let flats: usize = blocks.iter().filter(|b| !b.skip).map(|b| b.apartments.len() * if input.only_active_floor { 1 } else { b.floors as usize }).sum();
            let title = format!("{}. {} blok · {flats} daire{}", k + 1, picks.len(), if input.only_active_floor { " (bu katta)" } else { "" });
            Alternative { title, floors, score, areas, warnings: notes, target: None }
        })
        .collect();
    Ok(PlanResult { alternatives, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constraints::{analyze_floors, Severity};
    use crate::planner::generate as plan;
    use crate::project::Project;

    fn site(blocks: usize) -> PlanInput {
        let mut i = PlanInput { mode: PlanMode::Block, block_floors: 3, blocks_per_row: 2, ..Default::default() };
        i.set_block_count(blocks);
        i
    }

    #[test]
    fn farkli_bloklar_hatasiz_ve_ayri_durur() {
        let mut input = site(3);
        *input.block_mut(1).1 = 5;
        input.block_mut(2).0.truncate(2);
        *input.block_mut(2).1 = 2;
        let mut p = Project::default();
        let r = plan(&input, 4, &mut || p.new_id()).unwrap();
        let a = &r.alternatives[0];
        assert_eq!(a.floors.len(), 5);
        let errors: Vec<_> = analyze_floors(&a.floors).into_iter().filter(|i| i.severity == Severity::Error).map(|i| i.message).collect();
        assert!(errors.is_empty(), "{errors:?}");
        for f in &a.floors {
            assert!(f.orphan_rooms().is_empty());
            assert!(f.room_views().iter().all(|v| v.room.is_some()), "{}", f.name);
        }
        let on = |level: usize| a.floors[level].rooms.iter().map(|r| r.block).collect::<std::collections::BTreeSet<_>>().into_iter().collect::<Vec<_>>();
        assert_eq!(on(0), [1, 2, 3]);
        assert_eq!(on(2), [1, 2]);
        assert_eq!(on(4), [2]);
        assert!(a.floors[0].rooms.iter().any(|r| r.name == "C · D2 · Salon"), "{:?}", a.floors[0].rooms.iter().map(|r| &r.name).collect::<Vec<_>>());
        // Kimlikler benzersiz.
        let mut ids: Vec<u64> = a.floors.iter().flat_map(|f| f.walls.iter().map(|w| w.id).chain(f.rooms.iter().map(|r| r.id)).chain(f.openings.iter().map(|o| o.id))).collect();
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n);
    }

    #[test]
    fn sekiz_blok_ve_hata_iletisi() {
        let mut p = Project::default();
        assert!(plan(&site(8), 1, &mut || p.new_id()).is_ok());
        let mut bad = site(2);
        bad.block_mut(1).0[0].area = 900.0;
        let e = plan(&bad, 1, &mut || p.new_id()).unwrap_err();
        assert!(e[0].starts_with("B blok:"), "{e:?}");
    }
}
