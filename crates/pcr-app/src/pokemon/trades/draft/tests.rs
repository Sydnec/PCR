//! Le brouillon de bout en bout (`trade-draft.test.js` en v1) : un côté refusé ne change rien et le
//! dit, « Proposer » publie une seule offre, la contre-offre ferme l'offre contrée dans la même
//! transaction, et une offre ouverte à tous reste ouverte.

use pcr_core::pokemon::trades::{
    self as text, Status,
    draft::{self as rules, Choice, Which},
};

use super::*;
use crate::{pokemon::trades::view as trade_view, testing::TestApp};

const ASH: i64 = 1;
const MISTY: i64 = 2;
const BROCK: i64 = 3;
const CHANNEL: i64 = 77;
const NOW: &str = "2026-11-27T12:00:00Z";
const PIDGEY: u16 = 16;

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

fn refusal<T: std::fmt::Debug>(result: Result<T, UseCaseError>) -> String {
    match result {
        Err(UseCaseError::Refused(refusal)) => refusal.text().to_owned(),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

async fn status(t: &TestApp, id: i64) -> Status {
    trade_view(&t.app, id)
        .await
        .expect("view")
        .expect("trade")
        .trade
        .status
}

async fn last_trade(t: &TestApp) -> i64 {
    t.scalar("SELECT MAX(id) FROM pokemon_trades").await
}

async fn sent(t: &TestApp, user: i64, draft: i64) -> Proposed {
    propose(&t.app, user, draft).await.expect("propose")
}

#[tokio::test]
async fn a_refused_side_changes_nothing_and_says_why() {
    let t = TestApp::new("draft-sides", NOW).await;
    give(&t, 1, ASH, PIDGEY, true).await;
    give(&t, 2, ASH, PIDGEY, false).await;
    points(&t, ASH, 50).await;
    let draft = open(&t.app, ASH, Some(MISTY), Some(CHANNEL), None)
        .await
        .expect("open");
    let id = draft.draft.id;
    assert_eq!(draft.draft.get, Some(Choice::Points(0)));
    assert_eq!(draft.give, rules::TO_CHOOSE);

    let locked = Choice::Pokemon {
        species: PIDGEY,
        individual: Some(1),
    };
    let shown = choose(&t.app, ASH, id, Which::Give, locked)
        .await
        .expect("choose");
    assert!(shown.note.is_some_and(|note| note.contains("verrouillé")));
    assert_eq!(shown.draft.give, None);
    let shown = choose(&t.app, ASH, id, Which::Give, Choice::Points(80))
        .await
        .expect("choose");
    assert_eq!(shown.note, Some(rules::points_short(true, ASH, 50, 80)));
    let shown = choose(&t.app, ASH, id, Which::Give, Choice::Open)
        .await
        .expect("open");
    assert_eq!(shown.note.as_deref(), Some(rules::OPEN_GIVE));
    // Deux côtés à zéro : rien à échanger.
    choose(&t.app, ASH, id, Which::Give, Choice::Points(0))
        .await
        .expect("zero");
    let Proposed::Refused(shown) = sent(&t, ASH, id).await else {
        panic!("empty offer sent");
    };
    assert_eq!(shown.note.as_deref(), Some(rules::EMPTY_ZERO));
    assert_eq!(refusal(show(&t.app, MISTY, id).await), rules::NOT_YOURS);
    cancel(&t.app, ASH, id).await.expect("cancel");
    assert_eq!(refusal(show(&t.app, ASH, id).await), rules::GONE);
    t.close().await;
}

#[tokio::test]
async fn proposing_publishes_one_offer_and_closes_the_draft() {
    let t = TestApp::new("draft-propose", NOW).await;
    give(&t, 1, ASH, PIDGEY, false).await;
    give(&t, 2, ASH, PIDGEY, false).await;
    let first = open(&t.app, ASH, Some(MISTY), Some(CHANNEL), None)
        .await
        .expect("open")
        .draft
        .id;
    let second = open(&t.app, ASH, Some(MISTY), Some(CHANNEL), None)
        .await
        .expect("open")
        .draft
        .id;
    let pidgey = Choice::Pokemon {
        species: PIDGEY,
        individual: None,
    };
    for draft in [first, second] {
        choose(&t.app, ASH, draft, Which::Give, pidgey.clone())
            .await
            .expect("give");
    }
    assert_eq!(
        sent(&t, ASH, first).await,
        Proposed::Sent {
            to: Some(MISTY),
            counter: false
        }
    );
    assert_eq!(refusal(show(&t.app, ASH, first).await), rules::GONE);
    let offer = last_trade(&t).await;
    let Proposed::Refused(shown) = sent(&t, ASH, second).await else {
        panic!("duplicate sent");
    };
    assert_eq!(shown.note.as_deref(), Some(rules::DUPLICATE_TO));
    assert_eq!(last_trade(&t).await, offer);
    // Le moins précieux est désigné dès l'offre : le plus récent des libres.
    let trade = trade_view(&t.app, offer)
        .await
        .expect("view")
        .expect("trade")
        .trade;
    assert!(matches!(trade.offer, Side::Pokemon(c) if c.pokemon == Some(2)));
    t.close().await;
}

#[tokio::test]
async fn a_counter_offer_closes_the_original_in_the_same_stroke() {
    let t = TestApp::new("draft-counter", NOW).await;
    points(&t, ASH, 100).await;
    points(&t, MISTY, 100).await;
    let draft = open(&t.app, ASH, Some(MISTY), Some(CHANNEL), None)
        .await
        .expect("open")
        .draft
        .id;
    choose(&t.app, ASH, draft, Which::Give, Choice::Points(30))
        .await
        .expect("give");
    choose(&t.app, ASH, draft, Which::Get, Choice::Points(10))
        .await
        .expect("get");
    sent(&t, ASH, draft).await;
    let original = last_trade(&t).await;

    assert_eq!(
        refusal(open_counter(&t.app, BROCK, original, Some(CHANNEL)).await),
        text::NOT_FOR_YOU
    );
    let counter = open_counter(&t.app, MISTY, original, Some(CHANNEL))
        .await
        .expect("counter");
    // Côtés inversés : elle donne ce qu'on lui demandait.
    assert_eq!(counter.draft.give, Some(Choice::Points(10)));
    assert_eq!(counter.draft.get, Some(Choice::Points(30)));
    assert_eq!(
        sent(&t, MISTY, counter.draft.id).await,
        Proposed::Sent {
            to: Some(ASH),
            counter: true
        }
    );
    assert_eq!(status(&t, original).await, Status::Countered);
    let reply = last_trade(&t).await;
    assert_eq!(status(&t, reply).await, Status::Pending);

    // Une contre-offre à une offre échue ne part pas, et l'offre expire.
    let late = open_counter(&t.app, ASH, reply, Some(CHANNEL))
        .await
        .expect("counter");
    t.sql(format!(
        "UPDATE pokemon_trades SET expires_at = 1 WHERE id = {reply}"
    ))
    .await;
    assert_eq!(
        propose(&t.app, ASH, late.draft.id).await.expect("propose"),
        Proposed::CounterGone
    );
    assert_eq!(status(&t, reply).await, Status::Expired);
    t.close().await;
}

#[tokio::test]
async fn an_open_offer_stays_open_under_its_counter_offers() {
    let t = TestApp::new("draft-open", NOW).await;
    points(&t, ASH, 100).await;
    let draft = open(&t.app, ASH, None, Some(CHANNEL), None)
        .await
        .expect("open");
    assert_eq!(draft.draft.get, Some(Choice::Open));
    let id = draft.draft.id;
    // Ce qu'on demande à tous se cherche dans tout le Pokédex ouvert.
    let found = find_species(&t.app, ASH, id, Which::Get, "roucool")
        .await
        .expect("find");
    assert_eq!(found.first().map(|f| f.value.as_str()), Some("16"));
    let Proposed::Refused(shown) = sent(&t, ASH, id).await else {
        panic!("sent without giving");
    };
    assert_eq!(shown.note.as_deref(), Some(rules::MISSING_SIDE));
    choose(&t.app, ASH, id, Which::Give, Choice::Points(20))
        .await
        .expect("give");
    assert_eq!(
        sent(&t, ASH, id).await,
        Proposed::Sent {
            to: None,
            counter: false
        }
    );
    let original = last_trade(&t).await;
    assert_eq!(
        refusal(open_counter(&t.app, ASH, original, Some(CHANNEL)).await),
        text::OWN_OFFER
    );
    let counter = open_counter(&t.app, MISTY, original, Some(CHANNEL))
        .await
        .expect("counter");
    assert_eq!(counter.draft.give, None);
    choose(
        &t.app,
        MISTY,
        counter.draft.id,
        Which::Give,
        Choice::Points(0),
    )
    .await
    .expect("gift");
    sent(&t, MISTY, counter.draft.id).await;
    assert_eq!(status(&t, original).await, Status::Pending);
    t.close().await;
}

/// Une offre de points proposée par le brouillon : `(donnés, demandés)`.
async fn points_offer(t: &TestApp, from: i64, to: i64, (give, get): (i64, i64)) {
    let id = open(&t.app, from, Some(to), Some(CHANNEL), None)
        .await
        .expect("open")
        .draft
        .id;
    choose(&t.app, from, id, Which::Give, Choice::Points(give))
        .await
        .expect("give");
    choose(&t.app, from, id, Which::Get, Choice::Points(get))
        .await
        .expect("get");
    sent(t, from, id).await;
}

#[tokio::test]
async fn a_duplicate_counter_offer_leaves_the_original_open() {
    let t = TestApp::new("draft-counter-duplicate", NOW).await;
    points(&t, ASH, 100).await;
    points(&t, MISTY, 100).await;
    points_offer(&t, ASH, MISTY, (30, 10)).await;
    let original = last_trade(&t).await;
    // Ondine a déjà proposé exactement ce que sa contre-offre proposerait.
    points_offer(&t, MISTY, ASH, (10, 30)).await;
    let counter = open_counter(&t.app, MISTY, original, None)
        .await
        .expect("counter");
    // Sans salon au clic, la contre-offre partira là où l'offre a été publiée.
    assert_eq!(counter.draft.channel, Some(CHANNEL));
    let Proposed::Refused(shown) = sent(&t, MISTY, counter.draft.id).await else {
        panic!("duplicate counter sent");
    };
    assert_eq!(shown.note.as_deref(), Some(rules::DUPLICATE_TO));
    assert_eq!(status(&t, original).await, Status::Pending);
    t.close().await;
}

#[tokio::test]
async fn each_side_refusal_gives_its_numbers() {
    let t = TestApp::new("draft-checks", NOW).await;
    give(&t, 1, ASH, PIDGEY, false).await;
    t.sql(
        "INSERT INTO pokemon_inventory (user_id, item_key, count)
         VALUES (1, 'super_canne', 2), (1, 'ball_master', 1), (2, 'ball_master', 1),
                (1, 'charme_chroma_1', 1)",
    )
    .await;
    let id = open(&t.app, ASH, Some(MISTY), Some(CHANNEL), None)
        .await
        .expect("open")
        .draft
        .id;
    let config = t.app.game_config();
    let label = |key| {
        pcr_core::pokemon::items::get(&config.pokemon, key)
            .expect("item")
            .label
            .to_owned()
    };
    let item = |key: &str, quantity| Choice::Item {
        key: key.to_owned(),
        quantity,
    };
    for (choice, note) in [
        (
            item("super_canne", 3),
            rules::item_short(true, ASH, 2, &label("super_canne"), 3),
        ),
        (item("super_canne", 0), rules::BAD_QUANTITY.to_owned()),
        (
            item("charme_chroma_1", 1),
            rules::not_tradable(&label("charme_chroma_1")),
        ),
        (
            item("ball_master", 1),
            rules::receiver_capped(true, MISTY, 1, &label("ball_master"), 1),
        ),
        (
            Choice::Pokemon {
                species: PIDGEY,
                individual: Some(1),
            },
            rules::last(true, ASH, "#1 Roucool ♂ (fertile)", "Roucool"),
        ),
        (
            Choice::Pokemon {
                species: PIDGEY,
                individual: None,
            },
            rules::none_to_give(true, ASH, "Roucool"),
        ),
    ] {
        let shown = choose(&t.app, ASH, id, Which::Give, choice)
            .await
            .expect("choose");
        assert_eq!(shown.note, Some(note));
        assert_eq!(shown.draft.give, None);
    }
    t.close().await;
}
