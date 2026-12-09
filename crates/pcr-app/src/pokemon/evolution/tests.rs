//! L'évolution de bout en bout (valeurs de `test/evolution.test.js` en v1) : l'individu reste lui-même,
//! les sacrifices partent, un exemplaire reste, les refus donnent leurs chiffres, et une panne
//! provoquée ne change rien.

use pcr_db::points;
use rand::{SeedableRng as _, rngs::StdRng};

use super::*;
use crate::testing::TestApp;

const ASH: i64 = 1;
const MISTY: i64 = 2;
const NOW: &str = "2026-11-27T12:00:00Z";
const RATTATA: u16 = 19;
const RATTATAC: u16 = 20;
const MACHOPEUR: u16 = 67;
const MACKOGNEUR: u16 = 68;
const EVOLI: u16 = 133;
const VOLTALI: u16 = 135;
const METAMORPH: u16 = 132;

fn rng() -> StdRng {
    StdRng::seed_from_u64(5)
}

/// `extra` : `locked`, `shiny`, `traded`.
async fn give(t: &TestApp, id: i64, user: i64, species: u16, extra: &str) {
    let locked = i64::from(extra.contains("locked"));
    let shiny = i64::from(extra.contains("shiny"));
    let origin = if extra.contains("traded") {
        "echange"
    } else {
        "capture"
    };
    t.sql(format!(
        "INSERT INTO pokemon_owned (id, user_id, species_id, is_shiny, sex, origin, locked, obtained_at)
         VALUES ({id}, {user}, {species}, {shiny}, 'M', '{origin}', {locked}, {id})"
    ))
    .await;
}

async fn set_balance(t: &TestApp, user: i64, balance: i64) {
    t.sql(format!(
        "INSERT INTO points (user_id, balance) VALUES ({user}, {balance})
         ON CONFLICT (user_id) DO UPDATE SET balance = {balance}"
    ))
    .await;
}

async fn grant(t: &TestApp, key: &str, count: i64) {
    t.sql(format!(
        "INSERT INTO pokemon_inventory (user_id, item_key, count) VALUES ({ASH}, '{key}', {count})"
    ))
    .await;
}

/// La boîte, `id:espèce` triés par numéro : ce qui doit revenir à l'identique après un refus.
async fn rows(t: &TestApp) -> String {
    let mut conn = t.app.db.reader().acquire().await.expect("conn");
    let mut rows = boxes::page(&mut conn, ASH, None, 0, 100)
        .await
        .expect("page");
    rows.sort_by_key(|row| row.id);
    rows.iter()
        .map(|row| format!("{}:{}", row.id, row.species))
        .collect::<Vec<_>>()
        .join(",")
}

fn request(pokemon: i64, species: u16) -> Request<'static> {
    Request {
        pokemon,
        species,
        target: None,
        path: Path::Plain,
        confirmed: false,
    }
}

async fn run(t: &TestApp, request: Request<'_>) -> Result<Outcome, UseCaseError> {
    evolve(&t.app, ASH, request, &mut rng()).await
}

fn evolved(result: Result<Outcome, UseCaseError>) -> Evolved {
    match result {
        Ok(Outcome::Evolved(evolved)) => evolved,
        other => panic!("expected an evolution, got {other:?}"),
    }
}

fn refusal(result: Result<Outcome, UseCaseError>) -> String {
    match result {
        Err(UseCaseError::Refused(refusal)) => refusal.text().to_owned(),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[tokio::test]
async fn the_individual_stays_itself_a_sacrifice_goes_one_remains() {
    let t = TestApp::new("evolution-plain", NOW).await;
    for id in 1..=3 {
        give(&t, id, ASH, RATTATA, "").await;
    }
    set_balance(&t, ASH, 2000).await;
    let points = i64::from(t.app.game_config().pokemon.evolution.to_stage_2.points);

    let done = evolved(run(&t, request(3, RATTATA)).await);
    assert_eq!((done.id, done.to.id, done.sacrifices), (3, RATTATAC, 1));
    // Le plus récent des autres part : il reste le premier.
    assert_eq!(rows(&t).await, "1:19,3:20");
    assert_eq!(
        points::balance(&t.app.db, ASH).await.expect("balance"),
        2000 - points
    );
    assert_eq!(
        t.scalar("SELECT duplicates_spent * 100000 + points_spent FROM pokemon_evolutions")
            .await,
        100_000 + points
    );

    // Un second clic : il n'est plus un Rattata.
    assert_eq!(
        refusal(run(&t, request(3, RATTATA)).await),
        rules::refused(&rules::gone(3, "Rattata"))
    );
    t.close().await;
}

#[tokio::test]
async fn shortages_say_their_numbers_and_move_nothing() {
    let t = TestApp::new("evolution-shortage", NOW).await;
    give(&t, 1, ASH, RATTATA, "").await;
    give(&t, 2, ASH, RATTATA, "").await;
    give(&t, 9, MISTY, RATTATA, "").await;
    set_balance(&t, ASH, 5000).await;

    let text = refusal(run(&t, request(2, RATTATA)).await);
    assert!(
        text.contains("Il te faut **3** Rattata") && text.contains("Tu en as **2**."),
        "{text}"
    );
    // Le Pokémon d'un autre.
    assert!(refusal(run(&t, request(9, RATTATA)).await).contains("ne peut pas évoluer"));
    // Deux verrouillés ne se sacrifient pas.
    give(&t, 3, ASH, RATTATA, "locked").await;
    t.sql("UPDATE pokemon_owned SET locked = 1 WHERE id = 1")
        .await;
    let text = refusal(run(&t, request(2, RATTATA)).await);
    assert!(text.contains("dont **2** verrouillés 🛡️"), "{text}");
    assert_eq!(rows(&t).await, "1:19,2:19,3:19");

    // Trop peu de points : tout revient.
    t.sql("UPDATE pokemon_owned SET locked = 0").await;
    set_balance(&t, ASH, 100).await;
    let text = refusal(run(&t, request(2, RATTATA)).await);
    assert!(text.contains("Solde insuffisant"), "{text}");
    assert_eq!(rows(&t).await, "1:19,2:19,3:19");
    assert_eq!(t.scalar("SELECT COUNT(*) FROM pokemon_evolutions").await, 0);
    t.close().await;
}

#[tokio::test]
async fn someone_else_s_pokemon_neither_shows_nor_evolves() {
    let t = TestApp::new("evolution-stranger", NOW).await;
    for id in 1..=3 {
        give(&t, id, MISTY, RATTATA, "").await;
    }
    set_balance(&t, ASH, 5000).await;
    assert!(refusal(run(&t, request(3, RATTATA)).await).contains("ne peut pas évoluer"));
    assert!(matches!(
        view(&t.app, ASH, 3).await,
        Err(UseCaseError::Refused(_))
    ));
    assert_eq!(
        t.scalar("SELECT COUNT(*) FROM pokemon_owned WHERE user_id = 2 AND species_id = 19")
            .await,
        3
    );
    assert_eq!(
        points::balance(&t.app.db, ASH).await.expect("balance"),
        5000
    );
    t.close().await;
}

#[tokio::test]
async fn the_last_one_never_evolves_alone() {
    let t = TestApp::new("evolution-last", NOW).await;
    give(&t, 1, ASH, MACHOPEUR, "traded").await;
    let text = refusal(run(&t, request(1, MACHOPEUR)).await);
    assert!(text.contains("ou c'est le dernier"), "{text}");
    assert_eq!(rows(&t).await, "1:67");
    t.close().await;
}

#[tokio::test]
async fn a_locked_one_asks_then_evolves_and_stays_locked() {
    let t = TestApp::new("evolution-locked", NOW).await;
    give(&t, 1, ASH, RATTATA, "").await;
    give(&t, 2, ASH, RATTATA, "").await;
    give(&t, 3, ASH, RATTATA, "locked").await;
    set_balance(&t, ASH, 5000).await;
    let asked = run(&t, request(3, RATTATA)).await.expect("asked");
    assert!(matches!(asked, Outcome::Locked(ref text) if text.contains("est verrouillé 🛡️")));
    assert_eq!(rows(&t).await, "1:19,2:19,3:19");
    let done = evolved(
        run(
            &t,
            Request {
                confirmed: true,
                ..request(3, RATTATA)
            },
        )
        .await,
    );
    assert_eq!(done.id, 3);
    assert_eq!(
        t.scalar("SELECT locked FROM pokemon_owned WHERE id = 3")
            .await,
        1
    );
    t.close().await;
}

#[tokio::test]
async fn a_traded_one_evolves_for_free() {
    let t = TestApp::new("evolution-traded", NOW).await;
    give(&t, 1, ASH, MACHOPEUR, "").await;
    give(&t, 2, ASH, MACHOPEUR, "traded").await;
    let done = evolved(run(&t, request(2, MACHOPEUR)).await);
    assert_eq!(
        (done.to.id, done.points, done.sacrifices),
        (MACKOGNEUR, 0, 0)
    );
    assert_eq!(rows(&t).await, "1:67,2:68");
    // Jamais échangé : il paie, et sans points il est refusé.
    give(&t, 3, ASH, MACHOPEUR, "").await;
    give(&t, 4, ASH, MACHOPEUR, "").await;
    assert!(refusal(run(&t, request(4, MACHOPEUR)).await).contains("Solde insuffisant"));
    t.close().await;
}

#[tokio::test]
async fn choosing_a_branch_costs_the_supplement() {
    let t = TestApp::new("evolution-branch", NOW).await;
    for id in 1..=3 {
        give(&t, id, ASH, EVOLI, "").await;
    }
    set_balance(&t, ASH, 10_000).await;
    let choice = i64::from(t.app.game_config().pokemon.evolution.branch_choice_points);
    let done = evolved(
        run(
            &t,
            Request {
                target: Some(VOLTALI),
                ..request(3, EVOLI)
            },
        )
        .await,
    );
    assert_eq!(done.to.id, VOLTALI);
    assert_eq!(
        points::balance(&t.app.db, ASH).await.expect("balance"),
        10_000 - choice
    );
    t.close().await;
}

#[tokio::test]
async fn items_replace_sacrifices_and_are_consumed() {
    let t = TestApp::new("evolution-items", NOW).await;
    give(&t, 1, ASH, RATTATA, "").await;
    give(&t, 2, ASH, RATTATA, "").await;
    set_balance(&t, ASH, 5000).await;
    grant(&t, "super_bonbon", 2).await;
    let candy = Request {
        path: Path::Item("super_bonbon"),
        ..request(2, RATTATA)
    };
    let text = refusal(run(&t, candy).await);
    assert!(text.contains("Il te faut **3** 🍬 Super Bonbon"), "{text}");
    assert_eq!(rows(&t).await, "1:19,2:19");
    t.sql("UPDATE pokemon_inventory SET count = 4").await;
    let done = evolved(run(&t, candy).await);
    assert_eq!((done.sacrifices, done.item), (0, Some((3, "super_bonbon"))));
    assert_eq!(rows(&t).await, "1:19,2:20");
    assert_eq!(t.scalar("SELECT count FROM pokemon_inventory").await, 1);

    // L'Évolyte : la forme choisie, sans points, même sans solde.
    give(&t, 3, ASH, EVOLI, "").await;
    give(&t, 4, ASH, EVOLI, "").await;
    set_balance(&t, ASH, 0).await;
    grant(&t, "evolyte", 1).await;
    let done = evolved(
        run(
            &t,
            Request {
                target: Some(VOLTALI),
                path: Path::Item("evolyte"),
                ..request(4, EVOLI)
            },
        )
        .await,
    );
    assert_eq!((done.to.id, done.points), (VOLTALI, 0));
    t.close().await;
}

#[tokio::test]
async fn dittos_fill_the_missing_sacrifice_and_one_remains() {
    let t = TestApp::new("evolution-ditto", NOW).await;
    give(&t, 1, ASH, RATTATA, "").await;
    give(&t, 2, ASH, RATTATA, "").await;
    give(&t, 5, ASH, METAMORPH, "").await;
    set_balance(&t, ASH, 5000).await;
    let ditto = Request {
        path: Path::Ditto,
        ..request(2, RATTATA)
    };
    let text = refusal(run(&t, ditto).await);
    assert!(
        text.contains("Il te faut **2** Métamorph") && text.contains("Tu en as **1**"),
        "{text}"
    );
    assert_eq!(rows(&t).await, "1:19,2:19,5:132");
    give(&t, 6, ASH, METAMORPH, "").await;
    let done = evolved(run(&t, ditto).await);
    assert_eq!((done.dittos, done.sacrifices), (1, 0));
    assert_eq!(rows(&t).await, "1:19,2:20,5:132");
    t.close().await;
}

#[tokio::test]
async fn a_failure_midway_gives_everything_back() {
    let t = TestApp::new("evolution-failure", NOW).await;
    for id in 1..=3 {
        give(&t, id, ASH, RATTATA, "").await;
    }
    set_balance(&t, ASH, 5000).await;
    grant(&t, "super_bonbon", 3).await;
    t.sql(
        "CREATE TRIGGER panne BEFORE INSERT ON pokemon_evolutions
         BEGIN SELECT RAISE(ABORT, 'panne'); END",
    )
    .await;
    let candy = Request {
        path: Path::Item("super_bonbon"),
        ..request(3, RATTATA)
    };
    assert!(matches!(run(&t, candy).await, Err(UseCaseError::Db(_))));
    assert_eq!(rows(&t).await, "1:19,2:19,3:19");
    assert_eq!(
        points::balance(&t.app.db, ASH).await.expect("balance"),
        5000
    );
    assert_eq!(t.scalar("SELECT count FROM pokemon_inventory").await, 3);
    t.close().await;
}

#[tokio::test]
async fn the_view_counts_what_can_pay() {
    let t = TestApp::new("evolution-view", NOW).await;
    give(&t, 1, ASH, RATTATA, "shiny").await;
    give(&t, 2, ASH, RATTATA, "").await;
    give(&t, 3, ASH, RATTATA, "locked").await;
    give(&t, 5, ASH, METAMORPH, "").await;
    grant(&t, "super_bonbon", 3).await;
    grant(&t, "evolyte", 0).await;
    let seen = view(&t.app, ASH, 2).await.expect("view");
    assert_eq!(
        seen.stock,
        Stock {
            total: 3,
            sacrificeable: 1,
            sacrificeable_normal: 0,
            dittos: 1,
            ditto_free: 1,
            ditto_free_normal: 1
        }
    );
    assert_eq!(seen.usable, Some(vec!["super_bonbon"]));
    assert!(view(&t.app, MISTY, 2).await.is_err());
    t.close().await;
}

/// `/evolution` : le choix revalidé, le choix d'office et le refus faute d'exemplaire.
mod command_options {
    use pcr_core::pokemon::species;

    use super::*;
    use crate::pokemon::evolution::command::evolver;

    fn said(result: Result<i64, UseCaseError>) -> String {
        match result {
            Err(UseCaseError::Refused(refusal)) => refusal.text().to_owned(),
            other => panic!("expected a refusal, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn the_chosen_one_must_be_of_the_species() {
        let t = TestApp::new("evolution-command-species", NOW).await;
        give(&t, 1, ASH, RATTATA, "").await;
        let rattata = species::get(RATTATA).expect("rattata");
        let evoli = species::get(EVOLI).expect("evoli");
        assert_eq!(evolver(&t.app, ASH, rattata, Some(1)).await.expect("ok"), 1);
        assert_eq!(
            said(evolver(&t.app, ASH, evoli, Some(1)).await),
            "❌ Le Pokémon #1 n'est pas un Évoli."
        );
    }

    #[tokio::test]
    async fn the_bot_keeps_the_shiny_and_skips_the_locked() {
        let t = TestApp::new("evolution-command-auto", NOW).await;
        give(&t, 1, ASH, RATTATA, "shiny locked").await;
        give(&t, 2, ASH, RATTATA, "").await;
        give(&t, 3, ASH, RATTATA, "shiny").await;
        give(&t, 4, MISTY, RATTATA, "traded").await;
        let rattata = species::get(RATTATA).expect("rattata");
        assert_eq!(evolver(&t.app, ASH, rattata, None).await.expect("ok"), 3);
    }

    #[tokio::test]
    async fn without_any_the_refusal_gives_the_numbers() {
        let t = TestApp::new("evolution-command-none", NOW).await;
        let rattata = species::get(RATTATA).expect("rattata");
        assert!(said(evolver(&t.app, ASH, rattata, None).await).contains("Tu en as **0**"));
    }
}
