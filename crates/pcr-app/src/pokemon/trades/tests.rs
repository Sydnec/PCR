//! Les échanges de bout en bout : ce qui change de main, un refus par cas, l'offre ouverte à tous
//! et sa famille, et une panne provoquée qui ne fait rien bouger.

use pcr_core::pokemon::{compare as compared, items};
use rand::{SeedableRng as _, rngs::StdRng};

use super::*;
use crate::testing::TestApp;

const ASH: i64 = 1;
const MISTY: i64 = 2;
const BROCK: i64 = 3;
const CHANNEL: i64 = 77;
const NOW: &str = "2026-11-27T12:00:00Z";
const PIDGEY: u16 = 16;
const RATTATA: u16 = 19;
const ABRA: u16 = 63;

fn rng() -> StdRng {
    StdRng::seed_from_u64(7)
}

async fn give(t: &TestApp, id: i64, user: i64, species: u16, locked: bool) {
    let locked = i64::from(locked);
    t.sql(format!(
        "INSERT INTO pokemon_owned (id, user_id, species_id, is_shiny, sex, origin, sterile, locked,
                                    obtained_at)
         VALUES ({id}, {user}, {species}, 0, 'M', 'capture', 0, {locked}, {id})"
    ))
    .await;
}

async fn points(t: &TestApp, user: i64, balance: i64) {
    t.sql(format!(
        "INSERT INTO points (user_id, balance) VALUES ({user}, {balance})"
    ))
    .await;
}

async fn balance(t: &TestApp, user: i64) -> i64 {
    pcr_db::points::balance(&t.app.db, user)
        .await
        .expect("balance")
}

async fn owner(t: &TestApp, pokemon: i64) -> i64 {
    t.scalar(format!(
        "SELECT user_id FROM pokemon_owned WHERE id = {pokemon}"
    ))
    .await
}

async fn status(t: &TestApp, id: i64) -> Status {
    view(&t.app, id)
        .await
        .expect("view")
        .expect("trade")
        .trade
        .status
}

async fn version(t: &TestApp, id: i64) -> i64 {
    t.scalar(format!(
        "SELECT version FROM public_messages WHERE kind = 'trade' AND entity_id = {id}"
    ))
    .await
}

/// Une offre enregistrée comme la publierait le brouillon.
async fn offer(t: &TestApp, from: i64, to: Option<i64>, offer: Side, request: Side) -> i64 {
    offer_under(t, from, to, offer, request, None).await
}

async fn offer_under(
    t: &TestApp,
    from: i64,
    to: Option<i64>,
    offer: Side,
    request: Side,
    counter_of: Option<i64>,
) -> i64 {
    let mut tx = t.app.db.writer().begin().await.expect("tx");
    let proposal = Proposal {
        from,
        to,
        offer,
        request,
        counter_of,
        channel: CHANNEL,
    };
    let now_ms = t.app.clock.now().as_millisecond();
    let id = create(&mut tx, &t.app, &proposal, now_ms)
        .await
        .expect("create")
        .expect("not a duplicate");
    tx.commit().await.expect("commit");
    id
}

fn pokemon(species: u16) -> Side {
    Side::Pokemon(Creature {
        species,
        pokemon: None,
        shiny: false,
        sex: None,
        form: None,
        fertile: None,
    })
}

fn refusal<T: std::fmt::Debug>(result: Result<T, UseCaseError>) -> String {
    match result {
        Err(UseCaseError::Refused(refusal)) => refusal.text().to_owned(),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[tokio::test]
async fn a_comparison_swap_moves_both_pokemon_and_says_which() {
    let t = TestApp::new("trade-swap", NOW).await;
    for id in [1, 2] {
        give(&t, id, ASH, PIDGEY, false).await;
    }
    for id in [11, 12, 13] {
        give(&t, id, MISTY, RATTATA, false).await;
    }
    let Swap::Sent(id) = propose_swap(&t.app, ASH, MISTY, PIDGEY, RATTATA, false, CHANNEL)
        .await
        .expect("swap")
    else {
        panic!("not sent");
    };
    assert_eq!(
        propose_swap(&t.app, ASH, MISTY, PIDGEY, RATTATA, false, CHANNEL)
            .await
            .expect("again"),
        Swap::Duplicate
    );
    assert_eq!(
        propose_swap(&t.app, ASH, MISTY, PIDGEY, PIDGEY, false, CHANNEL)
            .await
            .expect("stale"),
        Swap::Stale(compared::stale_swap(true, false, MISTY))
    );

    // Sans choix, Ondine lit la liste de ce qu'elle peut donner.
    let Accepted::Choose { species, choices } = accept(&t.app, MISTY, id, None, &mut rng())
        .await
        .expect("choose")
    else {
        panic!("no choice");
    };
    assert_eq!(species, RATTATA);
    assert_eq!(choices.len(), 3);
    let before = version(&t, id).await;
    let Accepted::Done(done) = accept(&t.app, MISTY, id, Some(12), &mut rng())
        .await
        .expect("accept")
    else {
        panic!("not done");
    };
    // Le moins précieux part : le plus récent des libres.
    assert_eq!((owner(&t, 2).await, owner(&t, 12).await), (MISTY, ASH));
    assert_eq!(done.trade.status, Status::Accepted);
    assert!(matches!(&done.trade.request, Side::Pokemon(c) if c.pokemon == Some(12)));
    assert_eq!(
        t.scalar("SELECT COUNT(*) FROM pokemon_owned WHERE origin = 'echange'")
            .await,
        2
    );
    assert!(version(&t, id).await > before);
    assert_eq!(
        refusal(accept(&t.app, MISTY, id, Some(11), &mut rng()).await),
        rules::ALREADY
    );
    t.close().await;
}

#[tokio::test]
async fn each_click_is_refused_to_whom_it_does_not_belong() {
    let t = TestApp::new("trade-refusals", NOW).await;
    let id = offer(&t, ASH, Some(MISTY), Side::Points(0), Side::Points(0)).await;
    assert_eq!(
        refusal(close(&t.app, MISTY, id, Close::Cancel).await),
        rules::ONLY_AUTHOR
    );
    assert_eq!(
        refusal(close(&t.app, BROCK, id, Close::Decline).await),
        rules::NOT_FOR_YOU
    );
    assert_eq!(
        refusal(accept(&t.app, BROCK, id, None, &mut rng()).await),
        rules::NOT_FOR_YOU
    );
    assert_eq!(
        close(&t.app, MISTY, id, Close::Decline)
            .await
            .expect("decline"),
        Status::Declined
    );
    assert_eq!(
        refusal(close(&t.app, ASH, id, Close::Cancel).await),
        rules::ALREADY
    );
    assert_eq!(
        refusal(close(&t.app, 0, 999, Close::Cancel).await),
        rules::NOT_FOUND
    );

    let open = offer(&t, ASH, None, Side::Points(0), Side::Points(0)).await;
    assert_eq!(
        refusal(close(&t.app, MISTY, open, Close::Decline).await),
        rules::NO_DECLINE
    );
    assert_eq!(
        refusal(close(&t.app, ASH, open, Close::Decline).await),
        rules::OWN_OFFER
    );
    assert_eq!(
        refusal(accept(&t.app, ASH, open, None, &mut rng()).await),
        rules::OWN_OFFER
    );
    let choice = offer(&t, ASH, Some(MISTY), Side::Points(0), Side::Open).await;
    assert_eq!(
        refusal(accept(&t.app, MISTY, choice, None, &mut rng()).await),
        rules::OPEN_CHOICE
    );

    // Échue, l'offre s'expire au clic, quel qu'il soit.
    let later = t.at("2026-11-29T12:00:00Z");
    assert_eq!(
        refusal(close(&later, ASH, open, Close::Cancel).await),
        rules::EXPIRED
    );
    assert_eq!(status(&t, open).await, Status::Expired);
    assert_eq!(expire_due(&later).await.expect("sweep"), 1);
    assert_eq!(status(&t, choice).await, Status::Expired);
    t.close().await;
}

#[tokio::test]
async fn a_short_initiator_fails_the_offer_a_short_taker_leaves_it_open() {
    let t = TestApp::new("trade-shortage", NOW).await;
    points(&t, ASH, 50).await;
    let id = offer(&t, ASH, Some(MISTY), Side::Points(80), Side::Points(0)).await;
    let Accepted::Failed(reason) = accept(&t.app, MISTY, id, None, &mut rng())
        .await
        .expect("failed")
    else {
        panic!("not failed");
    };
    let short = rules::Shortage::Points { have: 50, need: 80 };
    assert_eq!(reason, rules::shortage(&short, false));
    assert_eq!(status(&t, id).await, Status::Failed);

    let open = offer(&t, ASH, None, Side::Points(10), Side::Points(30)).await;
    points(&t, MISTY, 20).await;
    let short = rules::Shortage::Points { have: 20, need: 30 };
    assert_eq!(
        refusal(accept(&t.app, MISTY, open, None, &mut rng()).await),
        rules::shortage(&short, true)
    );
    assert_eq!(status(&t, open).await, Status::Pending);
    points(&t, BROCK, 30).await;
    assert!(matches!(
        accept(&t.app, BROCK, open, None, &mut rng())
            .await
            .expect("accept"),
        Accepted::Done(_)
    ));
    assert_eq!((balance(&t, ASH).await, balance(&t, BROCK).await), (70, 10));
    t.close().await;
}

#[tokio::test]
async fn a_capped_item_never_goes_over_its_limit() {
    let t = TestApp::new("trade-cap", NOW).await;
    t.sql("INSERT INTO pokemon_inventory (user_id, item_key, count) VALUES (1, 'ball_master', 1), (2, 'ball_master', 1)")
        .await;
    let master = Side::Item {
        key: "ball_master".to_owned(),
        quantity: 1,
    };
    let id = offer(&t, ASH, Some(MISTY), master, Side::Points(0)).await;
    let Accepted::Failed(reason) = accept(&t.app, MISTY, id, None, &mut rng())
        .await
        .expect("failed")
    else {
        panic!("not failed");
    };
    let config = t.app.game_config();
    let label = items::get(&config.pokemon, "ball_master")
        .expect("item")
        .label;
    assert_eq!(reason, rules::capped(true, 1, label, 1));
    t.close().await;
}

#[tokio::test]
async fn accepting_a_counter_settles_its_open_offer_and_cancels_the_others() {
    let t = TestApp::new("trade-family", NOW).await;
    let root = offer(&t, ASH, None, Side::Points(0), Side::Open).await;
    let misty = offer_under(
        &t,
        MISTY,
        Some(ASH),
        Side::Points(0),
        Side::Points(0),
        Some(root),
    )
    .await;
    let brock = offer_under(
        &t,
        BROCK,
        Some(ASH),
        Side::Points(0),
        Side::Points(0),
        Some(root),
    )
    .await;
    assert!(matches!(
        accept(&t.app, ASH, misty, None, &mut rng())
            .await
            .expect("accept"),
        Accepted::Done(_)
    ));
    assert_eq!(status(&t, root).await, Status::Settled);
    assert_eq!(
        view(&t.app, root)
            .await
            .expect("view")
            .expect("root")
            .trade
            .to,
        Some(MISTY)
    );
    assert_eq!(status(&t, brock).await, Status::Cancelled);
    t.close().await;
}

#[tokio::test]
async fn a_failure_midway_moves_nothing() {
    let t = TestApp::new("trade-atomic", NOW).await;
    give(&t, 1, ASH, ABRA, false).await;
    give(&t, 2, ASH, ABRA, false).await;
    points(&t, MISTY, 100).await;
    let id = offer(&t, ASH, Some(MISTY), pokemon(ABRA), Side::Points(40)).await;
    t.sql(
        "CREATE TRIGGER panne BEFORE INSERT ON points_log
         BEGIN SELECT RAISE(ABORT, 'panne'); END;",
    )
    .await;
    assert!(matches!(
        accept(&t.app, MISTY, id, None, &mut rng()).await,
        Err(UseCaseError::Db(_))
    ));
    assert_eq!((owner(&t, 1).await, owner(&t, 2).await), (ASH, ASH));
    assert_eq!(balance(&t, MISTY).await, 100);
    assert_eq!(status(&t, id).await, Status::Pending);
    t.close().await;
}
