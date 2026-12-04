//! Les œufs de bout en bout (valeurs de `test/eggs.test.js` en v1) : la ponte et ses refus, une
//! panne provoquée qui rend les parents fertiles, l'éclosion par messages ou par échéance, gardée
//! contre les doublons.

use pcr_core::pokemon::eggs::Choice;
use rand::{SeedableRng as _, rngs::StdRng};

use super::*;
use crate::testing::TestApp;

const ASH: i64 = 1;
const MISTY: i64 = 2;
const NOW: &str = "2026-11-27T12:00:00Z";
const PIKACHU: u16 = 25;
const RAICHU: u16 = 26;
const PICHU: u16 = 172;
const METAMORPH: u16 = 132;
const ROUCOOL: u16 = 16;

fn rng() -> StdRng {
    StdRng::seed_from_u64(11)
}

/// `sex` : `M`, `F` ou `-` (aucun) ; `extra` : `sterile`, `shiny`.
async fn give(t: &TestApp, id: i64, user: i64, species: u16, sex: &str, extra: &str) {
    let sex = if sex == "-" {
        "NULL".to_owned()
    } else {
        format!("'{sex}'")
    };
    let sterile = i64::from(extra.contains("sterile"));
    let shiny = i64::from(extra.contains("shiny"));
    t.sql(format!(
        "INSERT INTO pokemon_owned (id, user_id, species_id, is_shiny, sex, origin, sterile, obtained_at)
         VALUES ({id}, {user}, {species}, {shiny}, {sex}, 'capture', {sterile}, {id})"
    ))
    .await;
}

fn choice(species: u16, sex: Option<Sex>) -> Choice {
    Choice {
        species,
        shiny: false,
        sex,
    }
}

fn refusal<T: std::fmt::Debug>(result: Result<T, UseCaseError>) -> String {
    match result {
        Err(UseCaseError::Refused(refusal)) => refusal.text().to_owned(),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

async fn sterile(t: &TestApp) -> i64 {
    t.scalar("SELECT COUNT(*) FROM pokemon_owned WHERE sterile = 1")
        .await
}

#[tokio::test]
async fn a_couple_lays_the_family_baby_and_both_turn_sterile() {
    let t = TestApp::new("eggs-lay", NOW).await;
    give(&t, 1, ASH, PIKACHU, "M", "").await;
    give(&t, 2, ASH, RAICHU, "F", "shiny").await;
    give(&t, 3, ASH, RAICHU, "F", "").await;
    let found = partners(&t.app, ASH, 1).await.expect("partners");
    let names: Vec<_> = found
        .partners
        .iter()
        .map(|p| (p.species.name, p.choice.shiny))
        .collect();
    assert_eq!(names, [("Raichu", false), ("Raichu", true)]);

    let laid = lay(
        &t.app,
        ASH,
        1,
        Choice {
            shiny: true,
            ..choice(RAICHU, Some(Sex::Female))
        },
    )
    .await
    .expect("laid");
    assert_eq!(laid.baby.id, PICHU);
    assert_eq!((laid.father.id, laid.mother.id), (PIKACHU, RAICHU));
    assert_eq!(laid.egg.shiny_parents, 1);
    assert_eq!(laid.egg.hatch_messages, 200);
    assert_eq!(sterile(&t).await, 2);
    assert_eq!(
        t.scalar("SELECT sterile FROM pokemon_owned WHERE id = 3")
            .await,
        0
    );
    // Un œuf à la fois, puis un par jour.
    give(&t, 4, ASH, PIKACHU, "M", "").await;
    assert_eq!(
        refusal(lay(&t.app, ASH, 4, choice(RAICHU, Some(Sex::Female))).await),
        rules::ALREADY
    );
    t.sql("UPDATE pokemon_eggs SET status = 'HATCHED', hatched_at = 1")
        .await;
    let text = refusal(lay(&t.app, ASH, 4, choice(RAICHU, Some(Sex::Female))).await);
    assert!(
        text.contains("Tu as déjà pondu 1 œuf aujourd'hui sur 1"),
        "{text}"
    );
    assert_eq!(sterile(&t).await, 2, "les parents refusés restent fertiles");
    // 23 h 30 UTC, c'est déjà le lendemain à Paris : on repond.
    let tomorrow = t.at("2026-11-27T23:30:00Z");
    lay(&tomorrow, ASH, 4, choice(RAICHU, Some(Sex::Female)))
        .await
        .expect("next day");
    t.close().await;
}

#[tokio::test]
async fn ditto_replaces_a_parent_and_turns_sterile_too() {
    let t = TestApp::new("eggs-ditto", NOW).await;
    give(&t, 1, ASH, RAICHU, "F", "").await;
    give(&t, 2, ASH, METAMORPH, "-", "").await;
    let laid = lay(&t.app, ASH, 1, choice(METAMORPH, None))
        .await
        .expect("laid");
    assert_eq!((laid.father.id, laid.mother.id), (METAMORPH, RAICHU));
    assert_eq!(sterile(&t).await, 2);
    t.close().await;
}

#[tokio::test]
async fn refusals_name_the_reason_and_move_nothing() {
    let t = TestApp::new("eggs-refusals", NOW).await;
    give(&t, 1, ASH, PIKACHU, "M", "").await;
    give(&t, 2, ASH, PIKACHU, "M", "").await;
    give(&t, 3, ASH, ROUCOOL, "M", "").await;
    give(&t, 4, ASH, PIKACHU, "M", "sterile").await;
    give(&t, 9, MISTY, RAICHU, "F", "").await;
    assert_eq!(
        refusal(lay(&t.app, ASH, 1, choice(PIKACHU, Some(Sex::Male))).await),
        rules::MALE_AND_FEMALE
    );
    assert!(refusal(partners(&t.app, ASH, 3).await).contains("**Roucool** n'a pas de bébé"));
    assert_eq!(refusal(partners(&t.app, ASH, 4).await), rules::sterile(4));
    assert!(refusal(partners(&t.app, ASH, 9).await).contains("n'est pas dans cette boîte"));
    // Le Raichu d'un autre n'est pas un partenaire.
    let text = refusal(lay(&t.app, ASH, 1, choice(RAICHU, Some(Sex::Female))).await);
    assert!(
        text.contains("Tu n'as pas de **Raichu ♀** fertile"),
        "{text}"
    );
    assert_eq!(sterile(&t).await, 1);
    assert_eq!(t.scalar("SELECT COUNT(*) FROM pokemon_eggs").await, 0);
    t.close().await;
}

#[tokio::test]
async fn a_failure_while_writing_the_egg_gives_the_parents_back() {
    let t = TestApp::new("eggs-failure", NOW).await;
    give(&t, 1, ASH, PIKACHU, "M", "").await;
    give(&t, 2, ASH, RAICHU, "F", "").await;
    t.sql("CREATE TRIGGER panne BEFORE INSERT ON pokemon_eggs BEGIN SELECT RAISE(ABORT, 'panne'); END")
        .await;
    assert!(matches!(
        lay(&t.app, ASH, 1, choice(RAICHU, Some(Sex::Female))).await,
        Err(UseCaseError::Db(_))
    ));
    assert_eq!(sterile(&t).await, 0);
    t.close().await;
}

async fn incubate(t: &TestApp, shiny_parents: i64, messages: i64, hatch_at: i64) {
    t.sql(format!(
        "INSERT INTO pokemon_eggs (id, user_id, species_id, father_species_id, mother_species_id,
                                   shiny_parents, messages, hatch_messages, laid_at, hatch_at)
         VALUES (5, {ASH}, {PICHU}, {PIKACHU}, {RAICHU}, {shiny_parents}, {messages}, 200, 0, {hatch_at})"
    ))
    .await;
}

#[tokio::test]
async fn the_last_message_hatches_the_egg_once() {
    let t = TestApp::new("eggs-messages", NOW).await;
    incubate(&t, 0, 198, i64::MAX).await;
    assert!(
        on_message(&t.app, MISTY, &mut rng())
            .await
            .expect("other")
            .is_none()
    );
    assert!(
        on_message(&t.app, ASH, &mut rng())
            .await
            .expect("199")
            .is_none()
    );
    let born = on_message(&t.app, ASH, &mut rng())
        .await
        .expect("200")
        .expect("hatched");
    assert_eq!((born.species.id, born.user), (PICHU, ASH));
    assert_eq!(
        t.scalar("SELECT pokemon_id FROM pokemon_eggs WHERE id = 5 AND status = 'HATCHED'")
            .await,
        born.pokemon
    );
    assert_eq!(
        t.scalar("SELECT COUNT(*) FROM pokemon_owned WHERE origin = 'oeuf' AND ball IS NULL")
            .await,
        1
    );
    // Déjà éclos : rien de plus.
    assert!(hatch(&t.app, 5, &mut rng()).await.expect("again").is_none());
    assert!(
        on_message(&t.app, ASH, &mut rng())
            .await
            .expect("after")
            .is_none()
    );
    t.close().await;
}

#[tokio::test]
async fn the_sweep_hatches_only_due_eggs_and_shiny_parents_raise_the_odds() {
    let t = TestApp::new("eggs-sweep", NOW).await;
    let now = t.app.clock.now().as_millisecond();
    incubate(&t, 2, 0, now + 1).await;
    assert!(
        hatch_due(&t.app, &mut rng())
            .await
            .expect("early")
            .is_empty()
    );
    t.sql(format!("UPDATE pokemon_eggs SET hatch_at = {}", now - 1))
        .await;
    // Un multiplicateur immense : deux parents shiny donnent toujours un shiny, verrouillé d'office.
    let odds = t.app.game_config().pokemon.spawn.shiny_odds.to_string();
    crate::config::set(&t.app, "pokemon.eggs.shinyParentMultiplier", &odds, 1)
        .await
        .expect("multiplier");
    let born = hatch_due(&t.app, &mut rng()).await.expect("due");
    assert_eq!(born.len(), 1);
    assert!(born[0].shiny);
    assert_eq!(t.scalar("SELECT locked FROM pokemon_owned").await, 1);
    t.close().await;
}
