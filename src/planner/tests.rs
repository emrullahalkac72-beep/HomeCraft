use super::*;
use crate::constraints::{analyze_floors, Severity};

fn run(input: &PlanInput) -> PlanResult {
    let mut id = 0;
    generate(input, 4, &mut || {
        id += 1;
        id
    })
    .unwrap_or_else(|e| panic!("{e:?}"))
}

fn assert_sound(input: &PlanInput) {
    let r = run(input);
    assert!(!r.alternatives.is_empty());
    for alt in &r.alternatives {
        let issues = analyze_floors(&alt.floors);
        let errors: Vec<_> = issues.iter().filter(|i| i.severity == Severity::Error).map(|i| &i.message).collect();
        assert!(errors.is_empty(), "{} / {:?}: {:?} {:?}", alt.title, input.total_area, errors, alt.warnings);
    }
}

#[test]
fn yol_haritasi_ornegi_uc_alternatif_uretir() {
    let input = PlanInput {
        total_area: 150.0,
        bedrooms: 3,
        bathrooms: 2,
        wcs: 1,
        laundry: true,
        terrace: true,
        large_living: true,
        ..Default::default()
    };
    let r = run(&input);
    assert!(r.alternatives.len() >= 3, "{}", r.alternatives.len());
    assert_sound(&input);
    let names: Vec<_> = r.alternatives[0].floors[0].rooms.iter().map(|r| r.name.clone()).collect();
    for want in ["Salon", "Mutfak", "Antre", "Teras", "Çamaşır / Teknik", "WC"] {
        assert!(names.iter().any(|n| n == want), "{want} yok: {names:?}");
    }
}

#[test]
fn farkli_buyuklukler_gecerli_plan_verir() {
    for (area, beds, baths, floors) in [(45.0, 1, 1, 1), (75.0, 2, 1, 1), (100.0, 3, 1, 1), (220.0, 4, 2, 1), (180.0, 3, 2, 2), (400.0, 6, 3, 2), (300.0, 4, 3, 3)] {
        let input = PlanInput { total_area: area, bedrooms: beds, bathrooms: baths, floors, open_kitchen: area < 80.0, wcs: u32::from(area > 80.0), laundry: area > 80.0, ..Default::default() };
        assert_sound(&input);
    }
}

#[test]
fn garaj_balkon_depo_calisma() {
    let input = PlanInput { total_area: 190.0, garage: true, balcony: true, storage: true, study: true, ..Default::default() };
    assert_sound(&input);
}

#[test]
fn birden_fazla_balkon_uretilir() {
    let input = PlanInput { total_area: 200.0, balcony: true, balcony_count: 3, terrace: false, bedrooms: 4, ..Default::default() };
    assert_sound(&input);
    let plan = run(&input);
    let n = plan.alternatives[0].floors.iter().flat_map(|f| f.rooms.iter()).filter(|r| r.kind == RoomKind::Balcony).count();
    assert!(n >= 2, "balkon sayısı {n}");
}

#[test]
fn oda_alanlari_toplami_proje_alanini_asmaz() {
    let input = PlanInput { total_area: 130.0, terrace: false, ..Default::default() };
    for a in run(&input).alternatives {
        let net: f64 = a.areas.iter().map(|x| x.3).sum();
        assert!(net < 130.0 && net > 130.0 * 0.82, "{net}");
    }
}

#[test]
fn imkansiz_girdi_anlasilir_hata_verir() {
    let input = PlanInput { total_area: 35.0, bedrooms: 5, ..Default::default() };
    let e = validate(&input).unwrap_err();
    assert!(e[0].contains("en az"), "{e:?}");
    assert!(validate(&PlanInput { total_area: 900.0, ..Default::default() }).is_err());
}

#[test]
fn katlar_arasi_merdiven_hizali() {
    let input = PlanInput { total_area: 200.0, floors: 2, bathrooms: 2, ..Default::default() };
    for a in run(&input).alternatives {
        let stair = |f: &Floor| f.rooms.iter().find(|r| r.kind == RoomKind::Stairwell).map(|r| r.seed).unwrap();
        assert!(stair(&a.floors[0]).dist(stair(&a.floors[1])) < 800.0);
    }
}

fn block(n: usize, apt: Apartment, floors: u32) -> PlanInput {
    PlanInput { mode: PlanMode::Block, apartments: vec![apt; n], block_floors: floors, ..Default::default() }
}

#[test]
fn apartman_katinda_daireler_gecerli() {
    for n in [1, 2, 3, 4, 6, 8] {
        for (area, beds) in [(65.0, 1), (100.0, 2), (135.0, 3)] {
            let input = block(n, Apartment { area, bedrooms: beds, ..Default::default() }, 3);
            let r = generate(&input, 3, &mut {
                let mut id = 0;
                move || {
                    id += 1;
                    id
                }
            })
            .unwrap_or_else(|e| panic!("{n} daire {area} m²: {e:?}"));
            let a = &r.alternatives[0];
            assert_eq!(a.floors.len(), 3);
            let errors: Vec<_> = analyze_floors(&a.floors).into_iter().filter(|i| i.severity == Severity::Error).map(|i| i.message).collect();
            assert!(errors.is_empty(), "{n} daire {area} m²: {errors:?} {:?}", a.warnings);
            let dark: Vec<_> = analyze_floors(&a.floors).into_iter().filter(|i| i.message.contains("penceresiz")).map(|i| i.message).collect();
            assert!(dark.is_empty(), "{n} daire {area} m²: {dark:?}");
            for u in 1..=n as u32 {
                let rooms: Vec<_> = a.floors[0].rooms.iter().filter(|r| r.unit == u).collect();
                assert!(rooms.iter().any(|r| r.kind == RoomKind::Living), "D{u} salonsuz");
                assert_eq!(rooms.iter().filter(|r| matches!(r.kind, RoomKind::Bedroom | RoomKind::MasterBedroom)).count(), beds as usize);
            }
            // Her kattaki her oda etiketi bir kapalı alana denk gelir.
            for f in &a.floors {
                assert!(f.orphan_rooms().is_empty(), "{:?}", f.orphan_rooms());
            }
        }
    }
}

#[test]
fn farkli_daire_karmasi_ve_ayni_dis_olcu() {
    let mut input = block(4, Apartment::default(), 1);
    input.apartments[0] = Apartment { area: 130.0, bedrooms: 3, bathrooms: 2, ..Default::default() };
    input.apartments[3] = Apartment { area: 70.0, bedrooms: 1, open_kitchen: true, ..Default::default() };
    let mut id = 0;
    let mut next = || {
        id += 1;
        id
    };
    let first = generate(&input, 1, &mut next).unwrap().alternatives.remove(0);
    let frame = Frame::of(&first.floors[0]).expect("ölçü");
    // Başka karışımla aynı dış ölçüde ikinci kat: merdiven yerinde kalır.
    let mut second = block(4, Apartment::default(), 1);
    second.frame = Some(frame);
    let other = generate(&second, 1, &mut next).unwrap().alternatives.remove(0);
    assert_eq!(Frame::of(&other.floors[0]), Some(frame));
}
