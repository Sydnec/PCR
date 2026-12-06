//! Le parc de bout en bout : ouverture et ses verrous, entrée offerte ou payante (ticket d'abord,
//! délai, solde), reprise, actions et leur jeton, capture rangée en boîte, fin de visite, partage et
//! direct, balayage, et une panne qui ne débite rien.

use pcr_core::pokemon::safari::{Action, Outcome, text};
use rand::{SeedableRng as _, rngs::StdRng};

use super::*;
use crate::{error::UseCaseError, testing::TestApp};

const ASH: i64 = 1;
const MISTY: i64 = 2;
const NOW: &str = "2026-11-27T12:00:00Z";
const HOUR_MS: i64 = 3_600_000;

fn rng() -> StdRng {
    StdRng::seed_from_u64(5)
}

fn refusal<T: std::fmt::Debug>(result: Result<T, UseCaseError>) -> String {
    match result {
        Err(UseCaseError::Refused(refusal)) => refusal.text().to_owned(),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn author() -> Author {
    Author {
        name: "Ash".to_owned(),
        avatar: None,
    }
}

async fn open_public(t: &TestApp) -> i64 {
    open(&t.app, &Opening::default()).await.expect("open").park
}

fn started(entered: Entered) -> Visit {
    match entered {
        Entered::Started { visit, .. } => *visit,
        Entered::Resumed(_) => panic!("expected a new visit"),
    }
}

async fn enter(t: &TestApp, user: i64, park: i64) -> Visit {
    started(
        enter_park(&t.app, user, park, "", &mut rng())
            .await
            .expect("enter"),
    )
}

#[tokio::test]
async fn a_public_park_pauses_spawns_and_stays_alone() {
    let t = TestApp::new("safari-open", NOW).await;
    let opened = open(&t.app, &Opening::default()).await.expect("open");
    assert!(opened.paused);
    let now_ms = t.app.clock.now().as_millisecond();
    assert_eq!(
        t.scalar("SELECT spawn_paused_until FROM pokemon_state")
            .await,
        now_ms + 4 * HOUR_MS
    );
    assert_eq!(
        t.scalar("SELECT count(*) FROM public_messages WHERE kind = 'safari_park'")
            .await,
        1
    );
    // Même un administrateur n'ouvre pas un second parc public ; un parc offert, si.
    let admin = Opening {
        ignore_cooldown: true,
        ..Opening::default()
    };
    assert_eq!(refusal(open(&t.app, &admin).await), text::PARK_BLOCKED);
    let gift = Opening {
        reserved_for: Some(MISTY),
        ..Opening::default()
    };
    assert!(!open(&t.app, &gift).await.expect("gift").paused);
    // Le parc public fermé, le délai entre deux parcs tient encore le tirage, pas l'administrateur.
    let tomorrow = t.at("2026-11-28T11:00:00Z");
    t.sql(format!(
        "UPDATE pokemon_safari_parks SET status = 'CLOSED' WHERE id = {}",
        opened.park
    ))
    .await;
    assert_eq!(
        refusal(open(&tomorrow, &Opening::default()).await),
        text::PARK_BLOCKED
    );
    assert!(open(&tomorrow, &admin).await.is_ok());
    t.close().await;
}

#[tokio::test]
async fn entering_a_park_is_free_once_and_resumes_after() {
    let t = TestApp::new("safari-enter", NOW).await;
    let park = open_public(&t).await;
    let visit = enter(&t, ASH, park).await;
    assert_eq!(visit.session.actions_left, 25);
    assert_eq!(visit.session.entry_cost, 0);
    assert!(visit.encounter.is_some());
    assert_eq!(
        visit.session.expires_at,
        t.app.clock.now().as_millisecond() + 24 * HOUR_MS
    );
    assert_eq!(
        t.scalar("SELECT entries FROM pokemon_safari_parks").await,
        1
    );
    // Recliquer rouvre la même visite.
    match enter_park(&t.app, ASH, park, "", &mut rng()).await {
        Ok(Entered::Resumed(again)) => assert_eq!(again.session.id, visit.session.id),
        other => panic!("expected a resume, got {other:?}"),
    }
    // Une visite finie ne se rejoue pas dans le même parc.
    t.sql("UPDATE pokemon_safari_sessions SET status = 'FINISHED'")
        .await;
    assert_eq!(
        refusal(enter_park(&t.app, ASH, park, "", &mut rng()).await),
        text::ALREADY_ENTERED
    );
    t.close().await;
}

#[tokio::test]
async fn a_reserved_or_closed_park_refuses_entry() {
    let t = TestApp::new("safari-reserved", NOW).await;
    let gift = Opening {
        reserved_for: Some(MISTY),
        ..Opening::default()
    };
    let park = open(&t.app, &gift).await.expect("gift").park;
    assert_eq!(
        refusal(enter_park(&t.app, ASH, park, "", &mut rng()).await),
        text::RESERVED
    );
    let closed = t.at("2026-11-28T13:00:00Z");
    assert_eq!(
        refusal(enter_park(&closed, MISTY, park, "", &mut rng()).await),
        text::PARK_CLOSED
    );
    t.close().await;
}

#[tokio::test]
async fn targeted_generations_shape_every_encounter() {
    let t = TestApp::new("safari-gens", NOW).await;
    let park = open_public(&t).await;
    let visit = started(
        enter_park(&t.app, ASH, park, "2", &mut rng())
            .await
            .expect("enter"),
    );
    assert_eq!(visit.session.generations.as_deref(), Some("2"));
    let encounter = visit.encounter.expect("encounter");
    assert_eq!(encounter.species.generation, 2);
    t.close().await;
}

#[tokio::test]
async fn a_ticket_pays_before_points() {
    let t = TestApp::new("safari-ticket", NOW).await;
    t.sql(format!(
        "INSERT INTO points (user_id, balance) VALUES ({ASH}, 10000);
         INSERT INTO pokemon_inventory (user_id, item_key, count) VALUES ({ASH}, 'ticket_safari', 1)"
    ))
    .await;
    match buy(&t.app, ASH, "", &mut rng()).await.expect("buy") {
        Entered::Started { payment, visit } => {
            assert_eq!(payment, Payment::Ticket("Ticket Safari".to_owned()));
            assert_eq!(visit.session.entry_cost, 0);
            assert_eq!(
                visit.session.expires_at,
                t.app.clock.now().as_millisecond() + HOUR_MS
            );
        }
        other @ Entered::Resumed(_) => panic!("expected an entry, got {other:?}"),
    }
    assert_eq!(t.scalar("SELECT balance FROM points").await, 10_000);
    assert_eq!(
        t.scalar("SELECT count FROM pokemon_inventory WHERE item_key = 'ticket_safari'")
            .await,
        0
    );
    t.close().await;
}

#[tokio::test]
async fn a_paid_entry_debits_then_waits_its_cooldown() {
    let t = TestApp::new("safari-paid", NOW).await;
    t.sql(format!(
        "INSERT INTO points (user_id, balance) VALUES ({ASH}, 12000)"
    ))
    .await;
    let entered = buy(&t.app, ASH, "", &mut rng()).await.expect("buy");
    assert!(matches!(
        entered,
        Entered::Started {
            payment: Payment::Points(5000),
            ..
        }
    ));
    assert_eq!(t.scalar("SELECT balance FROM points").await, 7_000);
    // Visite finie : la suivante attend 12 h.
    t.sql("UPDATE pokemon_safari_sessions SET status = 'FINISHED'")
        .await;
    let retry = t.app.clock.now().as_millisecond() + 12 * HOUR_MS;
    assert_eq!(
        refusal(buy(&t.app, ASH, "", &mut rng()).await),
        text::cooldown(retry)
    );
    let offer = offer(&t.app, ASH).await.expect("offer");
    assert_eq!(offer.refusal, Some(text::cooldown(retry)));
    t.close().await;
}

#[tokio::test]
async fn a_short_balance_or_a_free_park_refuses_the_purchase() {
    let t = TestApp::new("safari-refuse", NOW).await;
    t.sql(format!(
        "INSERT INTO points (user_id, balance) VALUES ({ASH}, 1200)"
    ))
    .await;
    assert_eq!(
        refusal(buy(&t.app, ASH, "", &mut rng()).await),
        text::too_expensive(5000, 1200)
    );
    open_public(&t).await;
    let safari = &t.app.game_config().pokemon.safari;
    assert_eq!(
        refusal(buy(&t.app, ASH, "", &mut rng()).await),
        text::free_park(safari)
    );
    crate::config::set(&t.app, "pokemon.safari.enabled", "false", 1)
        .await
        .expect("config");
    assert_eq!(
        refusal(buy(&t.app, ASH, "", &mut rng()).await),
        text::DISABLED
    );
    t.close().await;
}

#[tokio::test]
async fn a_failed_entry_debits_nothing() {
    let t = TestApp::new("safari-atomic", NOW).await;
    t.sql(format!(
        "INSERT INTO points (user_id, balance) VALUES ({ASH}, 10000);
         CREATE TRIGGER boom BEFORE INSERT ON pokemon_safari_sessions
         BEGIN SELECT RAISE(ABORT, 'boom'); END;"
    ))
    .await;
    assert!(matches!(
        buy(&t.app, ASH, "", &mut rng()).await,
        Err(UseCaseError::Db(_))
    ));
    assert_eq!(t.scalar("SELECT balance FROM points").await, 10_000);
    assert_eq!(t.scalar("SELECT count(*) FROM points_log").await, 0);
    t.close().await;
}

/// Une visite dont le Pokémon en face ne peut pas rater (taux et appâts au maximum).
async fn sure_catch(t: &TestApp) -> Visit {
    let park = open_public(t).await;
    let visit = enter(t, ASH, park).await;
    t.sql("UPDATE pokemon_safari_sessions SET encounter_catch_rate = 255, encounter_bait = 2")
        .await;
    visit
}

#[tokio::test]
async fn a_catch_joins_the_box_and_brings_the_next_pokemon() {
    let t = TestApp::new("safari-catch", NOW).await;
    let visit = sure_catch(&t).await;
    let id = visit.session.id;
    let species = visit.encounter.expect("encounter").species;
    let played = play(&t.app, ASH, id, 25, Action::Ball, &mut rng())
        .await
        .expect("play");
    assert_eq!(played.outcome, Outcome::Catch);
    assert_eq!(played.target.species.id, species.id);
    assert_eq!(played.visit.session.actions_left, 24);
    assert_eq!(played.visit.session.encounter_no, 2);
    assert_eq!(played.visit.session.bait, 0);
    assert_eq!(played.visit.catches.len(), 1);
    assert_eq!(
        t.scalar(format!(
            "SELECT count(*) FROM pokemon_owned
              WHERE user_id = {ASH} AND species_id = {} AND origin = 'safari' AND ball = 'safari'",
            species.id
        ))
        .await,
        1
    );
    assert_eq!(
        t.scalar("SELECT count(*) FROM pokemon_safari_events WHERE outcome = 'CATCH'")
            .await,
        1
    );
    // Le même écran ne joue pas deux fois.
    assert_eq!(
        refusal(play(&t.app, ASH, id, 25, Action::Ball, &mut rng()).await),
        text::REPLAYED
    );
    assert_eq!(
        refusal(play(&t.app, MISTY, id, 24, Action::Ball, &mut rng()).await),
        text::NOT_YOURS
    );
    t.close().await;
}

#[tokio::test]
async fn a_full_bait_is_refused_without_spending_an_action() {
    let t = TestApp::new("safari-bait", NOW).await;
    let visit = sure_catch(&t).await;
    let name = visit.encounter.expect("encounter").species.name;
    assert_eq!(
        refusal(play(&t.app, ASH, visit.session.id, 25, Action::Bait, &mut rng()).await),
        text::not_hungry(name)
    );
    assert_eq!(
        t.scalar("SELECT actions_left FROM pokemon_safari_sessions")
            .await,
        25
    );
    t.close().await;
}

#[tokio::test]
async fn the_last_action_ends_the_visit_and_opens_its_recap() {
    let t = TestApp::new("safari-finish", NOW).await;
    let visit = sure_catch(&t).await;
    let id = visit.session.id;
    assert_eq!(
        refusal(share(&t.app, ASH, id, 900, &author()).await),
        text::NOT_FINISHED
    );
    t.sql("UPDATE pokemon_safari_sessions SET actions_left = 1")
        .await;
    let played = play(&t.app, ASH, id, 1, Action::Flee, &mut rng())
        .await
        .expect("play");
    assert!(!played.visit.session.active);
    assert!(played.visit.encounter.is_none());
    assert!(played.visit.shareable);
    assert_eq!(
        refusal(play(&t.app, ASH, id, 0, Action::Ball, &mut rng()).await),
        text::OVER
    );
    let shared = share(&t.app, ASH, id, 900, &author()).await.expect("share");
    assert_eq!(shared.published_in, Some(900));
    assert!(!shared.shareable);
    assert_eq!(
        refusal(share(&t.app, ASH, id, 900, &author()).await),
        text::ALREADY_SHARED
    );
    // Le message a disparu : la visite se partage à nouveau, là où l'on est.
    t.sql("UPDATE public_messages SET gone_at = 1 WHERE kind = 'safari_live'")
        .await;
    let again = share(&t.app, ASH, id, 901, &author()).await.expect("share");
    assert_eq!(again.published_in, Some(901));
    t.close().await;
}

#[tokio::test]
async fn a_live_share_follows_the_visit_once() {
    let t = TestApp::new("safari-live", NOW).await;
    let visit = sure_catch(&t).await;
    let id = visit.session.id;
    let live = go_live(&t.app, ASH, id, 900, &author())
        .await
        .expect("live");
    assert_eq!(live.published_in, Some(900));
    assert_eq!(
        refusal(go_live(&t.app, ASH, id, 900, &author()).await),
        text::LIVE_ALREADY
    );
    let version = "SELECT version FROM public_messages WHERE kind = 'safari_live'";
    let before = t.scalar(version).await;
    play(&t.app, ASH, id, 25, Action::Ball, &mut rng())
        .await
        .expect("play");
    assert_eq!(t.scalar(version).await, before + 1);
    let published = published(&t.app, id).await.expect("read").expect("visit");
    assert_eq!(published.author, Some(author()));
    assert_eq!(published.events.len(), 1);
    // Les grilles fermées, le balayage clôt la visite et réveille son direct.
    let closed = t.at("2026-11-28T13:00:00Z");
    sweep(&closed).await.expect("sweep");
    assert_eq!(t.scalar(version).await, before + 2);
    assert_eq!(
        t.scalar("SELECT count(*) FROM pokemon_safari_sessions WHERE status = 'EXPIRED'")
            .await,
        1
    );
    assert_eq!(
        t.scalar("SELECT count(*) FROM pokemon_safari_parks WHERE status = 'CLOSED'")
            .await,
        1
    );
    assert_eq!(
        refusal(go_live(&closed, ASH, id, 900, &author()).await),
        text::OVER
    );
    t.close().await;
}

#[tokio::test]
async fn a_failed_action_spends_nothing() {
    let t = TestApp::new("safari-play-atomic", NOW).await;
    let visit = sure_catch(&t).await;
    let id = visit.session.id;
    t.sql(
        "CREATE TRIGGER boom BEFORE INSERT ON pokemon_safari_events
         BEGIN SELECT RAISE(ABORT, 'boom'); END;",
    )
    .await;
    assert!(matches!(
        play(&t.app, ASH, id, 25, Action::Ball, &mut rng()).await,
        Err(UseCaseError::Db(_))
    ));
    assert_eq!(
        t.scalar("SELECT actions_left FROM pokemon_safari_sessions")
            .await,
        25
    );
    assert_eq!(t.scalar("SELECT count(*) FROM pokemon_owned").await, 0);
    assert_eq!(
        t.scalar("SELECT count(*) FROM pokemon_safari_catches")
            .await,
        0
    );
    // Le même écran rejoue, une fois la panne passée.
    t.sql("DROP TRIGGER boom").await;
    assert_eq!(
        play(&t.app, ASH, id, 25, Action::Ball, &mut rng())
            .await
            .expect("play")
            .outcome,
        Outcome::Catch
    );
    // La prise désigne l'individu de la boîte : le bilan du site le verrouille ou le revend.
    assert_eq!(
        t.scalar("SELECT pokemon_id FROM pokemon_safari_catches")
            .await,
        t.scalar("SELECT id FROM pokemon_owned").await
    );
    t.close().await;
}
