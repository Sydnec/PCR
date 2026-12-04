//! Valeurs de référence de `test/collection.test.js` (« les doublons qu'on peut céder »).

use super::*;
use crate::{config::GameConfig, pokemon::dex::Nav};

const RATTATA: u16 = 19;
const RATTATAC: u16 = 20;
const ROUCOOL: u16 = 16;
const MACHOPEUR: u16 = 67;
const SALAMECHE: u16 = 4;

fn rows(list: &[(u16, usize, bool)]) -> BTreeMap<u16, Count> {
    count_by_species(list.iter().map(|(species, count, locked)| {
        (
            Owned {
                species: *species,
                shiny: false,
                locked: *locked,
            },
            i64::try_from(*count).expect("count"),
        )
    }))
}

fn listed(counts: &BTreeMap<u16, Count>, keep: bool) -> Vec<(u16, i64)> {
    let config = GameConfig::default();
    list(&config.pokemon, 1, counts, keep, &mut Edges::default())
        .into_iter()
        .map(|entry| (entry.species, entry.spare))
        .collect()
}

#[test]
fn only_a_free_extra_copy_is_a_duplicate() {
    let counts = rows(&[(RATTATA, 3, false), (ROUCOOL, 2, true)]);
    assert_eq!(listed(&counts, false), [(RATTATA, 2)]);
}

#[test]
fn the_reserve_keeps_what_missing_evolutions_need() {
    let counts = rows(&[(RATTATA, 3, false)]);
    assert_eq!(listed(&counts, false), [(RATTATA, 2)]);
    // Il manque Rattatac : un Rattata évolue, un se sacrifie, un reste.
    assert_eq!(listed(&counts, true), []);
    let complete = rows(&[(RATTATA, 3, false), (RATTATAC, 1, false)]);
    assert_eq!(listed(&complete, true), [(RATTATA, 2)]);
}

#[test]
fn a_trade_target_needs_nothing() {
    let config = GameConfig::default();
    let counts = rows(&[(MACHOPEUR, 3, false)]);
    let kept = reserve(&config.pokemon, 1, &counts, &mut Edges::default());
    assert_eq!(kept.get(&MACHOPEUR), Some(&Need::default()));
}

#[test]
fn a_two_step_lineage_pays_in_evolutions_of_evolutions() {
    let config = GameConfig::default();
    let counts = rows(&[(SALAMECHE, 6, false)]);
    let kept = reserve(&config.pokemon, 1, &counts, &mut Edges::default());
    let need = kept.get(&SALAMECHE).copied().expect("need");
    // Reptincel manque, et Dracaufeu derrière lui.
    assert!(
        need.evolutions >= 1 && need.sacrifices >= need.evolutions,
        "{need:?}"
    );
}

#[test]
fn locked_copies_evolve_and_stay_first() {
    // Deux verrouillés : l'un évolue, l'autre reste ; le sacrifice vient des libres.
    let counts = rows(&[(RATTATA, 2, true), (RATTATA, 2, false)]);
    let config = GameConfig::default();
    let found = list(&config.pokemon, 1, &counts, true, &mut Edges::default());
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].spare, found[0].reserved), (1, 1));
}

#[test]
fn holders_sort_by_spare_then_total_then_id() {
    let entry = |spare, total| Duplicate {
        species: RATTATA,
        count: Count {
            total,
            ..Count::default()
        },
        spare,
        reserved: 0,
    };
    let mut holders = vec![
        Holder {
            user: 3,
            duplicate: entry(2, 3),
        },
        Holder {
            user: 2,
            duplicate: entry(4, 5),
        },
        Holder {
            user: 1,
            duplicate: entry(2, 3),
        },
    ];
    sort_holders(&mut holders);
    let order: Vec<i64> = holders.iter().map(|holder| holder.user).collect();
    assert_eq!(order, [2, 1, 3]);
}

#[test]
fn lots_offer_free_normals_but_the_last_most_valuable_first() {
    let config = GameConfig::default();
    let counts = rows(&[
        (RATTATA, 3, false),
        (ROUCOOL, 1, false),
        (SALAMECHE, 2, false),
    ]);
    let lots = lots(&config.pokemon, &counts);
    let found: Vec<(u16, i64)> = lots.iter().map(|lot| (lot.species.id, lot.spare)).collect();
    assert!(found.contains(&(RATTATA, 2)));
    assert!(!found.iter().any(|(species, _)| *species == ROUCOOL));
    for pair in lots.windows(2) {
        assert!(pair[0].unit * pair[0].spare >= pair[1].unit * pair[1].spare);
    }
}

#[test]
fn every_button_reads_back_as_written() {
    for button in [
        Button::Page {
            scope: Scope::Trainer(7),
            page: 2,
            keep: true,
            nav: Nav::Next,
        },
        Button::Page {
            scope: Scope::Species(25),
            page: 0,
            keep: false,
            nav: Nav::Open,
        },
        Button::Lot {
            page: 1,
            keep: true,
        },
        Button::LotForm {
            species: 19,
            page: 1,
            keep: false,
        },
    ] {
        assert_eq!(Button::parse(&button.encode()), Some(button));
    }
    assert_eq!(Button::parse("pk:dupe|1|0|0|next"), None);
}
