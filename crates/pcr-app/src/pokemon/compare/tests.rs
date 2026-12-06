//! La comparaison lue en base : mêmes résultats que sur les lignes (`test/collection.test.js`).

use pcr_core::pokemon::species;

use super::*;
use crate::testing::TestApp;

const NOW: &str = "2026-11-27T12:00:00Z";
const RATTATA: u16 = 19;
const ROUCOOL: u16 = 16;
const CHENIPAN: u16 = 10;

async fn give(t: &TestApp, user: i64, species: u16, count: usize) {
    for _ in 0..count {
        t.sql(format!(
            "INSERT INTO pokemon_owned (user_id, species_id, is_shiny, sex, origin, obtained_at)
             VALUES ({user}, {species}, 0, 'M', 'capture', 1)"
        ))
        .await;
    }
}

#[tokio::test]
async fn read_from_the_base_the_comparison_matches_the_rules() {
    let t = TestApp::new("compare-base", NOW).await;
    give(&t, 1, RATTATA, 2).await;
    give(&t, 1, ROUCOOL, 1).await;
    give(&t, 2, CHENIPAN, 2).await;
    give(&t, 2, ROUCOOL, 1).await;
    give(&t, 3, ROUCOOL, 1).await;
    let found = matches(&t.app, 1, 2, false).await.expect("matches");
    assert_eq!((found.give.len(), found.get.len(), found.swaps), (1, 1, 1));
    assert_eq!(
        matches(&t.app, 1, 1, false).await.expect("self"),
        Match::default()
    );
    let found = partners(&t.app, 1, false).await.expect("partners");
    assert_eq!(found.offers, 1);
    let users: Vec<i64> = found.list.iter().map(|p| p.user).collect();
    assert_eq!(users, [2]);
    // Un dresseur sans Pokémon n'a rien à offrir.
    assert_eq!(partners(&t.app, 9, false).await.expect("none").offers, 0);
    let rattata = species::get(RATTATA).expect("rattata");
    let found = needers(&t.app, 1, rattata, false).await.expect("needers");
    assert_eq!(found.offer.map(|offer| offer.spare), Some(1));
    let shape: Vec<(i64, Option<usize>)> = found.list.iter().map(|n| (n.user, n.back)).collect();
    assert_eq!(shape, [(2, Some(1)), (3, Some(0))]);
    t.close().await;
}
