//! Les doublons lus en base (valeurs de `test/collection.test.js` en v1).

use pcr_core::pokemon::species;

use super::*;
use crate::testing::TestApp;

const NOW: &str = "2026-11-27T12:00:00Z";
const RATTATA: u16 = 19;
const RATTATAC: u16 = 20;

async fn give(t: &TestApp, user: i64, species: u16, count: usize, locked: bool) {
    for _ in 0..count {
        t.sql(format!(
            "INSERT INTO pokemon_owned (user_id, species_id, is_shiny, sex, origin, locked, obtained_at)
             VALUES ({user}, {species}, 0, 'M', 'capture', {}, 1)",
            i64::from(locked)
        ))
        .await;
    }
}

fn rattata() -> &'static Species {
    species::get(RATTATA).expect("rattata")
}

#[tokio::test]
async fn holders_come_most_spare_first_then_by_id() {
    let t = TestApp::new("duplicates-holders", NOW).await;
    give(&t, 2, RATTATA, 5, false).await;
    give(&t, 1, RATTATA, 3, false).await;
    give(&t, 3, RATTATA, 3, false).await;
    give(&t, 4, RATTATA, 1, false).await;
    let found = holders(&t.app, rattata(), false).await.expect("holders");
    let order: Vec<(i64, i64)> = found
        .iter()
        .map(|holder| (holder.user, holder.duplicate.spare))
        .collect();
    assert_eq!(order, [(2, 4), (1, 2), (3, 2)]);
    t.close().await;
}

#[tokio::test]
async fn with_the_reserve_the_descendants_are_read_too() {
    let t = TestApp::new("duplicates-reserve", NOW).await;
    give(&t, 1, RATTATA, 3, false).await;
    give(&t, 2, RATTATA, 3, false).await;
    give(&t, 2, RATTATAC, 1, false).await;
    let found = holders(&t.app, rattata(), true).await.expect("holders");
    let users: Vec<i64> = found.iter().map(|holder| holder.user).collect();
    // Le dresseur 1 doit garder ses Rattata pour compléter son Pokédex.
    assert_eq!(users, [2]);
    t.close().await;
}

#[tokio::test]
async fn a_trainer_s_duplicates_and_lots_leave_locked_and_last_copies() {
    let t = TestApp::new("duplicates-trainer", NOW).await;
    give(&t, 1, RATTATA, 3, false).await;
    give(&t, 1, 16, 2, true).await;
    let found = trainer(&t.app, 1, false).await.expect("trainer");
    let list: Vec<(u16, i64)> = found
        .list
        .iter()
        .map(|entry| (entry.species, entry.spare))
        .collect();
    assert_eq!(list, [(RATTATA, 2)]);
    let lots: Vec<(u16, i64)> = found
        .lots
        .iter()
        .map(|lot| (lot.species.id, lot.spare))
        .collect();
    assert_eq!(lots, [(RATTATA, 2)]);
    assert!(
        trainer(&t.app, 1, true)
            .await
            .expect("kept")
            .list
            .is_empty()
    );
    t.close().await;
}
