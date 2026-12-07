//! La mue de bout en bout : Ningale devient Ninjask et Munja sort, réservé à son dresseur ; une
//! rencontre déjà en cours refuse l'évolution sans rien prendre.

use pcr_db::pokemon::spawn::Status;
use rand::{SeedableRng as _, rngs::StdRng};

use super::super::*;
use crate::testing::TestApp;

const ASH: i64 = 1;
/// La 3ᵉ génération est ouverte.
const NOW: &str = "2027-01-02T12:00:00Z";
const NINGALE: u16 = 290;
const NINJASK: u16 = 291;
const MUNJA: u16 = 292;

fn request(pokemon: i64) -> Request<'static> {
    Request {
        pokemon,
        species: NINGALE,
        target: None,
        path: Path::Plain,
        confirmed: false,
    }
}

async fn setup(name: &str) -> TestApp {
    let t = TestApp::new(name, NOW).await;
    for id in 1..=3 {
        t.sql(format!(
            "INSERT INTO pokemon_owned (id, user_id, species_id, sex, origin, obtained_at)
             VALUES ({id}, {ASH}, {NINGALE}, 'M', 'capture', {id})"
        ))
        .await;
    }
    t.sql(format!(
        "INSERT INTO points (user_id, balance) VALUES ({ASH}, 5000)"
    ))
    .await;
    t
}

#[tokio::test]
async fn nincada_becomes_ninjask_and_shedinja_appears_for_its_trainer() {
    let t = setup("shed-appears").await;
    let mut rng = StdRng::seed_from_u64(7);
    let result = evolve(&t.app, ASH, request(3), &mut rng).await;
    let Ok(Outcome::Evolved(done)) = result else {
        panic!("expected an evolution, got {result:?}");
    };
    assert_eq!(done.to.id, NINJASK);
    let touch = done.shed.expect("Munja");
    assert_eq!(touch.species.id, MUNJA);
    assert_eq!(touch.spawn.status, Status::Fishing);
    assert_eq!(touch.spawn.reserved_for, Some(ASH));
    assert!(!touch.spawn.fished);
    t.close().await;
}

#[tokio::test]
async fn a_pending_encounter_refuses_the_evolution_and_takes_nothing() {
    let t = setup("shed-pending").await;
    t.sql(format!(
        "INSERT INTO pokemon_spawns (species_id, catch_rate, rarity, status, fished, reserved_for,
                                     cast_cost, spawned_at, flees_at)
         VALUES (129, 255, 'COMMUN', 'FISHING', 1, {ASH}, 100, 1, 9999999999999)"
    ))
    .await;
    let mut rng = StdRng::seed_from_u64(7);
    let refused = evolve(&t.app, ASH, request(3), &mut rng).await;
    let Err(UseCaseError::Refused(refusal)) = refused else {
        panic!("expected a refusal, got {refused:?}");
    };
    assert_eq!(
        refusal.text(),
        pcr_core::pokemon::shed::pending("Ningale", "Munja")
    );
    assert_eq!(
        t.scalar(format!(
            "SELECT count(*) FROM pokemon_owned WHERE species_id = {NINGALE}"
        ))
        .await,
        3
    );
    assert_eq!(
        t.scalar("SELECT balance FROM points WHERE user_id = 1")
            .await,
        5000
    );
    assert_eq!(t.scalar("SELECT count(*) FROM pokemon_spawns").await, 1);
    t.close().await;
}
