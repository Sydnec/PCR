//! Valeurs de référence de `test/collection.test.js` (`tradeMatches`, `getTradePartners`,
//! `getSpeciesNeeders`).

use super::*;
use crate::{
    config::GameConfig,
    pokemon::{dex::Nav, duplicates::Owned},
};

const RATTATA: u16 = 19;
const ROUCOOL: u16 = 16;
const CHENIPAN: u16 = 10;
const ASPICOT: u16 = 13;
const PIAFABEC: u16 = 21;
const MACHOPEUR: u16 = 67;
const MACKOGNEUR: u16 = 68;

/// (espèce, nombre, shiny, verrouillé)
fn profile_of(rows: &[(u16, i64, bool, bool)], keep: bool) -> Profile {
    let config = GameConfig::default();
    let counts = duplicates::count_by_species(rows.iter().map(|(species, n, shiny, locked)| {
        (
            Owned {
                species: *species,
                shiny: *shiny,
                locked: *locked,
            },
            *n,
        )
    }));
    profile(&config.pokemon, 1, &counts, keep, &mut Edges::default())
}

fn plain(rows: &[(u16, i64)]) -> Profile {
    let rows: Vec<_> = rows.iter().map(|(s, n)| (*s, *n, false, false)).collect();
    profile_of(&rows, false)
}

fn species_of(list: &[Duplicate]) -> Vec<u16> {
    list.iter().map(|entry| entry.species).collect()
}

#[test]
fn each_gives_what_the_other_lacks() {
    let found = compare(
        &plain(&[(RATTATA, 2), (ROUCOOL, 1)]),
        &plain(&[(CHENIPAN, 2), (ROUCOOL, 1)]),
    );
    assert_eq!(species_of(&found.give), [RATTATA]);
    assert_eq!(species_of(&found.get), [CHENIPAN]);
    assert_eq!(found.swaps, 1);
    assert_eq!(found.give[0].spare, 1);
}

#[test]
fn what_the_other_already_has_does_not_count() {
    let found = compare(
        &plain(&[(RATTATA, 3)]),
        &plain(&[(RATTATA, 1), (CHENIPAN, 2)]),
    );
    assert!(found.give.is_empty());
    assert_eq!(found.swaps, 0);
}

#[test]
fn never_the_last_never_a_locked_one() {
    let mine = profile_of(
        &[
            (RATTATA, 1, false, false),
            (CHENIPAN, 1, false, true),
            (CHENIPAN, 1, false, false),
            (ASPICOT, 2, false, true),
            (PIAFABEC, 2, false, true),
            (PIAFABEC, 1, false, false),
        ],
        false,
    );
    let found = compare(&mine, &plain(&[(ROUCOOL, 1)]));
    assert_eq!(species_of(&found.give), [CHENIPAN, PIAFABEC]);
    let spare: Vec<i64> = found.give.iter().map(|entry| entry.spare).collect();
    assert_eq!(spare, [1, 1]);
}

#[test]
fn the_reserve_keeps_what_evolves() {
    let theirs = plain(&[(CHENIPAN, 2)]);
    assert_eq!(
        species_of(&compare(&plain(&[(RATTATA, 3)]), &theirs).give),
        [RATTATA]
    );
    let kept = profile_of(&[(RATTATA, 3, false, false)], true);
    assert!(compare(&kept, &theirs).give.is_empty());
}

#[test]
fn machoke_counts_like_any_species() {
    let found = compare(
        &plain(&[(MACHOPEUR, 2)]),
        &plain(&[(MACKOGNEUR, 1), (ROUCOOL, 1)]),
    );
    assert_eq!(species_of(&found.give), [MACHOPEUR]);
}

#[test]
fn free_shinies_are_signalled() {
    let mine = profile_of(
        &[
            (RATTATA, 1, false, false),
            (RATTATA, 1, true, false),
            (ROUCOOL, 1, false, false),
            (ROUCOOL, 1, true, true),
        ],
        false,
    );
    let found = compare(&mine, &plain(&[]));
    let shiny = |species| {
        found
            .give
            .iter()
            .find(|entry| entry.species == species)
            .map(Duplicate::free_shiny)
    };
    assert_eq!(shiny(RATTATA), Some(1));
    assert_eq!(shiny(ROUCOOL), Some(0));
}

#[test]
fn the_comparison_is_symmetric() {
    let a = plain(&[(RATTATA, 3), (ROUCOOL, 2), (CHENIPAN, 1)]);
    let b = plain(&[(CHENIPAN, 3), (ASPICOT, 2), (ROUCOOL, 1)]);
    let forward = compare(&a, &b);
    let backward = compare(&b, &a);
    assert_eq!(forward.give, backward.get);
    assert_eq!(forward.get, backward.give);
    assert_eq!(forward.swaps, forward.give.len().min(forward.get.len()));
    assert_eq!(compare(&plain(&[]), &plain(&[])), Match::default());
}

#[test]
fn partners_most_swaps_first_then_volume_then_id() {
    let mine = plain(&[(RATTATA, 3), (ROUCOOL, 2)]);
    let world = [
        (1, plain(&[(CHENIPAN, 2), (ROUCOOL, 1)])),
        (5, plain(&[(CHENIPAN, 2), (ROUCOOL, 1)])),
        (
            2,
            plain(&[(CHENIPAN, 2), (ASPICOT, 2), (PIAFABEC, 2), (ROUCOOL, 1)]),
        ),
        (3, plain(&[(RATTATA, 1), (ROUCOOL, 1), (CHENIPAN, 2)])),
        (4, plain(&[(ROUCOOL, 1)])),
        (6, plain(&[(CHENIPAN, 2), (ASPICOT, 2)])),
    ];
    let found = partners(&mine, world.iter().map(|(user, p)| (*user, p)));
    let shape: Vec<(i64, usize, usize, usize)> = found
        .iter()
        .map(|p| (p.user, p.swaps, p.give, p.get))
        .collect();
    assert_eq!(
        shape,
        [(6, 2, 2, 2), (2, 1, 1, 3), (1, 1, 1, 1), (5, 1, 1, 1)]
    );
    // Sans doublon à offrir, personne.
    assert!(partners(&plain(&[(4, 1)]), world.iter().map(|(u, p)| (*u, p))).is_empty());
}

#[test]
fn needers_trade_before_gift() {
    let mine = plain(&[(RATTATA, 3), (ROUCOOL, 1)]);
    let world = [
        (1, plain(&[(CHENIPAN, 2)])),
        (2, plain(&[(ROUCOOL, 1)])),
        (3, plain(&[(RATTATA, 1)])),
        (4, plain(&[(CHENIPAN, 2), (ASPICOT, 2)])),
    ];
    let offer = mine
        .offers
        .iter()
        .find(|entry| entry.species == RATTATA)
        .copied();
    assert_eq!(offer.map(|offer| offer.spare), Some(2));
    let found = needers(
        &mine,
        offer.as_ref(),
        RATTATA,
        world.iter().map(|(u, p)| (*u, p)),
    );
    let shape: Vec<(i64, Option<usize>)> = found.iter().map(|n| (n.user, n.back)).collect();
    assert_eq!(shape, [(4, Some(2)), (1, Some(1)), (2, Some(0))]);
    // Sans rien à donner : ni ordre ni retour.
    let found = needers(&mine, None, ASPICOT, world.iter().map(|(u, p)| (*u, p)));
    let shape: Vec<(i64, Option<usize>)> = found.iter().map(|n| (n.user, n.back)).collect();
    assert_eq!(shape, [(1, None), (2, None), (3, None)]);
}

#[test]
fn neither_oneself_nor_a_bot_is_compared() {
    assert_eq!(refusal(1, 1, false), Some(SELF));
    assert_eq!(refusal(1, 2, true), Some(BOT));
    assert_eq!(refusal(1, 2, false), None);
}

#[test]
fn every_button_reads_back_as_written() {
    for button in [
        Button::View {
            partner: 7,
            give: 19,
            get: 0,
            keep: true,
            page: 2,
            nav: Nav::Next,
        },
        Button::Give {
            partner: 7,
            get: 10,
            keep: false,
            page: 0,
        },
        Button::Get {
            partner: 7,
            give: 0,
            keep: true,
            page: 1,
        },
        Button::Partners {
            keep: true,
            page: 3,
            nav: Nav::Previous,
        },
        Button::Pick { keep: false },
        Button::Propose {
            partner: 9,
            give: 16,
            get: 19,
            keep: true,
        },
        Button::Needers {
            species: 25,
            keep: true,
            page: 0,
            nav: Nav::Open,
        },
    ] {
        assert_eq!(Button::parse(&button.encode()), Some(button));
        assert_eq!(duplicates::Button::parse(&button.encode()), None);
    }
}
