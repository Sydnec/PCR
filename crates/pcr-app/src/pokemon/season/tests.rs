//! Le bilan de saison de bout en bout : l'annonce d'une génération (une seule fois, même ratée), la
//! publication (une fois, avec son message), ce qui la retient (lecture ratée, rien à dire, saison
//! trop ancienne), son atomicité, et les lectures qui ne s'éprouvent qu'en base (fin exclue, touches
//! échues, loterie de la saison 1, dates d'acquisition).

use std::sync::atomic::Ordering;

use super::*;
use crate::testing::{FakeOutbox, TestApp};

/// Le lendemain de l'ouverture de la 2e génération (réglage par défaut : le 30 octobre 2026, 18 h
/// à Paris), dans le délai de publication.
const NOW: &str = "2026-10-31T12:00:00Z";
const LATER: &str = "2026-11-20T12:00:00Z";
const CHANNEL: i64 = 700_000_000_000_000_012;
const ROLE: i64 = 700_000_000_000_000_013;
/// Une heure avant l'ouverture de la 2e génération : la saison 1.
const BEFORE: i64 = 1_761_840_000_000;
const ROUCOOL: i64 = 16;

/// La 2e génération, ouverte à sa date, annoncée.
async fn second_generation(t: &TestApp) -> FakeOutbox {
    let outbox = FakeOutbox::default();
    announce_generations(&t.app, &outbox)
        .await
        .expect("announce");
    outbox
}

async fn spawn(t: &TestApp, at: i64, status: &str) {
    let caught = if status == "CAUGHT" {
        format!("1, {at}")
    } else {
        "NULL, NULL".to_owned()
    };
    t.sql(format!(
        "INSERT INTO pokemon_spawns (species_id, catch_rate, rarity, status, spawned_at, caught_by,
                                     caught_at)
         VALUES ({ROUCOOL}, 45, 'COMMUN', '{status}', {at}, {caught})"
    ))
    .await;
}

async fn recap_messages(t: &TestApp) -> i64 {
    t.scalar("SELECT COUNT(*) FROM public_messages WHERE kind = 'season_recap' AND entity_id = 1")
        .await
}

#[tokio::test]
async fn a_generation_is_announced_once_with_the_role_even_when_sending_fails() {
    let t = TestApp::new("season-announce", NOW).await;
    let outbox = second_generation(&t).await;
    {
        let sent = outbox.announcements.lock().expect("lock");
        assert_eq!(sent.len(), 1);
        assert_eq!((sent[0].0, sent[0].1), (CHANNEL, Some(ROLE)));
        assert_eq!(sent[0].2.title, "🎉 La 2e génération est ouverte !");
    }
    announce_generations(&t.app, &outbox).await.expect("again");
    assert_eq!(outbox.announcements.lock().expect("lock").len(), 1);
    t.close().await;

    // Avant sa date, la 2e génération s'ouvre par le réglage ; une annonce ratée reste faite.
    let early = TestApp::new("season-announce-early", "2026-10-20T12:00:00Z").await;
    crate::config::set(&early.app, "pokemon.generation", "2", 1)
        .await
        .expect("set");
    let down = FakeOutbox::default();
    down.down.store(true, Ordering::Relaxed);
    announce_generations(&early.app, &down)
        .await
        .expect("claimed");
    let outbox = FakeOutbox::default();
    announce_generations(&early.app, &outbox)
        .await
        .expect("again");
    assert!(outbox.announcements.lock().expect("lock").is_empty());
    assert_eq!(
        early
            .scalar("SELECT COUNT(*) FROM pokemon_generations")
            .await,
        1
    );
    early.close().await;
}

#[tokio::test]
async fn a_closed_season_is_published_once_with_its_message() {
    let t = TestApp::new("season-publish", NOW).await;
    spawn(&t, BEFORE, "FLED").await;
    second_generation(&t).await;
    assert_eq!(
        publish(&t.app, 1, CHANNEL).await.expect("publish"),
        Published::Posted
    );
    assert_eq!(recap_messages(&t).await, 1);
    let stats = published(&t.app, 1).await.expect("read").expect("payload");
    assert_eq!((stats.season, stats.start), (1, 0));
    assert_eq!(stats.pokemon.spawns, Some(1));
    assert_eq!(
        publish(&t.app, 1, CHANNEL).await.expect("again"),
        Published::Nothing
    );
    assert_eq!(recap_messages(&t).await, 1);
    t.close().await;
}

#[tokio::test]
async fn an_unreadable_season_is_retried_later_never_closed() {
    let t = TestApp::new("season-failure", NOW).await;
    spawn(&t, BEFORE, "FLED").await;
    second_generation(&t).await;
    t.sql("ALTER TABLE pokemon_sales RENAME TO pokemon_sales_off")
        .await;
    assert_eq!(
        publish(&t.app, 1, CHANNEL).await.expect("publish"),
        Published::Failed
    );
    assert_eq!(recap_messages(&t).await, 0);
    t.sql("ALTER TABLE pokemon_sales_off RENAME TO pokemon_sales")
        .await;
    // L'attente d'un essai raté n'est pas passée : rien ne repart.
    assert_eq!(
        publish(&t.app, 1, CHANNEL).await.expect("wait"),
        Published::Nothing
    );
    let later = t.at("2026-10-31T12:30:00Z");
    assert_eq!(
        publish(&later, 1, CHANNEL).await.expect("retry"),
        Published::Posted
    );
    t.close().await;
}

#[tokio::test]
async fn an_empty_or_too_old_season_is_skipped() {
    let t = TestApp::new("season-skip", NOW).await;
    second_generation(&t).await;
    assert_eq!(
        publish(&t.app, 1, CHANNEL).await.expect("empty"),
        Published::Skipped
    );
    assert_eq!(recap_messages(&t).await, 0);

    let t2 = TestApp::new("season-old", NOW).await;
    spawn(&t2, BEFORE, "FLED").await;
    second_generation(&t2).await;
    let late = t2.at(LATER);
    assert_eq!(
        publish(&late, 1, CHANNEL).await.expect("old"),
        Published::Skipped
    );
    assert_eq!(recap_messages(&t2).await, 0);
    t.close().await;
    t2.close().await;
}

#[tokio::test]
async fn a_failed_message_leaves_the_season_open() {
    let t = TestApp::new("season-atomic", NOW).await;
    spawn(&t, BEFORE, "FLED").await;
    second_generation(&t).await;
    t.sql(
        "CREATE TRIGGER panne BEFORE INSERT ON public_messages
         BEGIN SELECT RAISE(ABORT, 'panne'); END",
    )
    .await;
    assert!(publish(&t.app, 1, CHANNEL).await.is_err());
    assert_eq!(
        t.scalar("SELECT COUNT(*) FROM pokemon_season_recaps WHERE posted_at IS NOT NULL")
            .await,
        0
    );
    t.close().await;
}

#[tokio::test]
async fn the_window_end_is_excluded_and_an_expired_bite_has_fled() {
    let t = TestApp::new("season-window", NOW).await;
    let (start, end) = (1_000_000, 2_000_000);
    for at in [start - 1, start, end - 1, end] {
        spawn(&t, at, "FLED").await;
    }
    for (index, flees_at) in [(1, end - 10), (2, end + 10)] {
        t.sql(format!(
            "INSERT INTO pokemon_spawns (species_id, catch_rate, rarity, status, spawned_at, fished,
                                         reserved_for, flees_at)
             VALUES (129, 45, 'COMMUN', 'FISHING', {start}, 1, {index}, {flees_at})"
        ))
        .await;
    }
    let mut conn = t.app.db.reader().acquire().await.expect("conn");
    let window = Window {
        season: 2,
        start,
        end,
    };
    let stats = compute(&mut conn, &t.app.game_config(), window).await;
    assert_eq!(stats.pokemon.spawns, Some(4));
    let mut seen = pcr_db::pokemon::season::pokemon::spawns(&mut conn, start, end)
        .await
        .expect("read");
    seen.sort_unstable();
    // Deux Roucool dans la fenêtre, enfuis ; deux touches de Magicarpe, dont une seule échue.
    assert_eq!(seen, [(ROUCOOL, 2, 2), (129, 2, 1)]);
    drop(conn);
    t.close().await;
}

#[tokio::test]
async fn the_first_season_lottery_drops_late_draws() {
    let t = TestApp::new("season-lottery", NOW).await;
    let end = 5_000;
    t.sql(
        "INSERT INTO pokemon_lottery (user_id, draws, wins) VALUES (1, 10, 3), (2, 8, 8);
         INSERT INTO pokemon_lottery_draws (user_id, won, drawn_at)
         VALUES (1, 1, 5000), (1, 1, 5000), (1, 1, 6000), (1, 0, 6000), (1, 1, 4999);",
    )
    .await;
    let mut conn = t.app.db.reader().acquire().await.expect("conn");
    let window = Window {
        season: 1,
        start: 0,
        end,
    };
    let stats = compute(&mut conn, &t.app.game_config(), window).await;
    let lottery: Vec<(i64, i64, i64)> = stats
        .trainers
        .lottery
        .expect("losers")
        .iter()
        .map(|l| (l.user, l.wins, l.draws))
        .collect();
    assert_eq!(lottery, [(1, 0, 6)], "10 − 4 tirages, 3 − 3 victoires");
    drop(conn);
    t.close().await;
}

#[tokio::test]
async fn an_evolution_after_the_season_does_not_count_for_the_champions() {
    let t = TestApp::new("season-champions", NOW).await;
    let end = 100_000;
    // La ligne date de la capture de l'espèce d'avant ; l'évolution, elle, est d'après la fin.
    t.sql(format!(
        "INSERT INTO pokemon_owned (user_id, species_id, origin, obtained_at)
         VALUES (1, 17, 'evolution', 10), (2, 16, 'capture', 20);
         INSERT INTO pokemon_evolutions (user_id, from_species_id, to_species_id, duplicates_spent,
                                         points_spent, created_at)
         VALUES (1, 16, 17, 1, 0, {end});"
    ))
    .await;
    let mut conn = t.app.db.reader().acquire().await.expect("conn");
    let window = Window {
        season: 2,
        start: 0,
        end,
    };
    let stats = compute(&mut conn, &t.app.game_config(), window).await;
    let champions: Vec<i64> = stats
        .trainers
        .champions
        .expect("champions")
        .entries
        .iter()
        .map(|c| c.user)
        .collect();
    assert_eq!(champions, [2]);
    assert!(stats.failures.is_empty(), "{:?}", stats.failures);
    drop(conn);
    t.close().await;
}
