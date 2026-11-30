//! La boîte page par page, la fiche d'un Pokémon, le verrou et le surnom (valeurs de `/pk boite`,
//! `/pk verrou`, `/pk renommer` en v1), et qui peut y toucher.

use pcr_core::pokemon::dex::UNKNOWN_SPECIES;

use super::*;
use crate::testing::TestApp;

const ASH: i64 = 1;
const MISTY: i64 = 2;
const NOW: &str = "2026-11-27T12:00:00Z";

/// Ash : trois Rattata (le plus récent verrouillé, surnommé), un Roucool shiny ; Ondine : un Pikachu.
async fn boxes(t: &TestApp) {
    t.sql(
        "INSERT INTO pokemon_owned
           (id, user_id, species_id, is_shiny, sex, ball, origin, locked, obtained_at, nickname) VALUES
           (10, 1, 19, 0, 'M', 'poke', 'capture', 0, 100, NULL),
           (11, 1, 19, 0, 'F', 'poke', 'capture', 0, 200, NULL),
           (12, 1, 16, 1, 'M', 'super', 'capture', 1, 300, NULL),
           (13, 1, 19, 0, 'M', NULL, 'oeuf', 1, 300, 'Pipou'),
           (20, 2, 25, 0, 'F', 'poke', 'capture', 0, 100, NULL);",
    )
    .await;
}

fn ids(page: &BoxPage) -> Vec<i64> {
    page.individuals.iter().map(|found| found.id).collect()
}

fn refusal(result: Result<impl std::fmt::Debug, UseCaseError>) -> String {
    match result {
        Err(UseCaseError::Refused(refusal)) => refusal.text().to_owned(),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[tokio::test]
async fn the_box_shows_the_newest_first_page_by_page_and_by_species() {
    let t = TestApp::new("pc-box", NOW).await;
    boxes(&t).await;
    crate::config::set(&t.app, "pokemon.box.pageSize", "3", 1)
        .await
        .expect("config");
    let first = view(&t.app, ASH, None, 0).await.expect("box");
    // À la même milliseconde, le plus grand identifiant d'abord.
    assert_eq!((ids(&first), first.total), (vec![13, 12, 11], 4));
    assert_eq!((first.page.current, first.page.pages), (0, 2));
    let last = view(&t.app, ASH, None, 1).await.expect("box");
    assert_eq!(ids(&last), [10]);
    // Une page trop loin revient à la dernière.
    assert_eq!(ids(&view(&t.app, ASH, None, 9).await.expect("box")), [10]);

    let rattata = species::get(19);
    let only = view(&t.app, ASH, rattata, 0).await.expect("box");
    assert_eq!((ids(&only), only.total), (vec![13, 11, 10], 3));
    let empty = view(&t.app, MISTY, rattata, 0).await.expect("box");
    assert_eq!((empty.total, empty.page.pages), (0, 1));
    t.close().await;
}

#[tokio::test]
async fn a_box_is_filtered_by_a_typed_species() {
    let t = TestApp::new("pc-filter", NOW).await;
    assert_eq!(filter(&t.app, "  ").expect("all"), None);
    assert_eq!(
        filter(&t.app, "rattata").expect("found").map(|s| s.id),
        Some(19)
    );
    assert_eq!(filter(&t.app, "19").expect("found").map(|s| s.id), Some(19));
    assert_eq!(refusal(filter(&t.app, "ratta")), UNKNOWN_SPECIES);
    t.close().await;
}

#[tokio::test]
async fn an_individual_is_read_in_its_owner_s_box_only() {
    let t = TestApp::new("pc-individual", NOW).await;
    boxes(&t).await;
    let found = individual(&t.app, ASH, 13).await.expect("individual");
    assert_eq!(
        (
            found.species,
            found.locked,
            found.nickname.as_deref(),
            found.origin.as_str()
        ),
        (19, true, Some("Pipou"), "oeuf")
    );
    assert_eq!(
        refusal(individual(&t.app, ASH, 20).await),
        "❌ Le Pokémon #20 n'est pas dans cette boîte."
    );
    assert_eq!(
        refusal(individual(&t.app, ASH, 99).await),
        "❌ Le Pokémon #99 n'est pas dans cette boîte."
    );
    t.close().await;
}

#[tokio::test]
async fn the_lock_toggles_and_only_in_one_s_own_box() {
    let t = TestApp::new("pc-lock", NOW).await;
    boxes(&t).await;
    assert!(toggle_lock(&t.app, ASH, 10).await.expect("lock").locked);
    assert!(!toggle_lock(&t.app, ASH, 10).await.expect("unlock").locked);
    // Le Pokémon d'un autre dresseur, ou parti entre-temps : rien ne bouge.
    assert_eq!(
        refusal(toggle_lock(&t.app, ASH, 20).await),
        "❌ Le Pokémon #20 n'est plus dans ta boîte."
    );
    assert_eq!(
        t.scalar("SELECT locked FROM pokemon_owned WHERE id = 20")
            .await,
        0
    );
    t.close().await;
}

#[tokio::test]
async fn a_nickname_is_set_cut_removed_and_only_by_its_owner() {
    let t = TestApp::new("pc-rename", NOW).await;
    boxes(&t).await;
    crate::config::set(&t.app, "pokemon.pc.nicknameLength", "12", 1)
        .await
        .expect("config");
    let renamed = rename(&t.app, ASH, 13, "  Grosbisou  d'amour ")
        .await
        .expect("rename");
    assert_eq!(
        (
            renamed.individual.nickname.as_deref(),
            renamed.before.as_deref(),
            renamed.cut_at
        ),
        (Some("Grosbisou d'"), Some("Pipou"), Some(12))
    );
    let removed = rename(&t.app, ASH, 13, "").await.expect("remove");
    assert_eq!(
        (
            removed.individual.nickname,
            removed.before.as_deref(),
            removed.cut_at
        ),
        (None, Some("Grosbisou d'"), None)
    );
    assert_eq!(
        t.scalar("SELECT nickname IS NULL FROM pokemon_owned WHERE id = 13")
            .await,
        1
    );
    assert_eq!(
        refusal(rename(&t.app, ASH, 20, "Pika").await),
        "❌ Le Pokémon #20 n'est pas à toi."
    );
    assert_eq!(
        t.scalar("SELECT nickname IS NULL FROM pokemon_owned WHERE id = 20")
            .await,
        1
    );
    t.close().await;
}
