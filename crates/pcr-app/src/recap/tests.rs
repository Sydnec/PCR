//! Le récap annuel de bout en bout : l'année écoulée racontée dans son salon, rien pour une année
//! muette ou sans fichier.

use std::sync::Arc;

use pcr_db::stats::{Counter, UserColumn};

use super::*;
use crate::testing::{FakeOutbox, FakeWeb, TestApp};

fn ports(outbox: &Arc<FakeOutbox>) -> Ports {
    Ports {
        outbox: Arc::clone(outbox) as _,
        web: Arc::new(FakeWeb::default()),
    }
}

#[tokio::test]
async fn the_past_year_is_told_on_new_year_s_day() {
    let t = TestApp::new("recap-annual", "2027-01-01T11:30:00Z").await;
    assert!((JOB.schedule)(&t.app).is_some());
    let last_year: Timestamp = "2026-06-01T12:00:00Z".parse().expect("time");
    let message = |user: i64| Counter::Message {
        user,
        channel: 9,
        day: "2026-06-01".to_owned(),
    };
    t.app.stats.add(last_year, message(1), 40);
    t.app.stats.add(last_year, message(2), 2);
    t.app.stats.add(
        last_year,
        Counter::PokemonUser {
            user: 2,
            column: UserColumn::Throws,
        },
        5,
    );
    let outbox = Arc::new(FakeOutbox::default());
    (JOB.run)(t.app.clone(), ports(&outbox), "2027".to_owned())
        .await
        .expect("recap");
    let announced = outbox.announcements.lock().expect("lock").clone();
    assert_eq!(announced.len(), 1);
    let (channel, role, announcement) = &announced[0];
    assert_eq!(
        Some(u64::try_from(*channel).expect("channel")),
        t.app.instance.discord.recap_channel_id
    );
    assert_eq!(*role, None);
    assert_eq!(announcement.title, "🎆 Le récap de l'année 2026");
    assert!(announcement.body.contains("🥇 <@1> (40) · 🥈 <@2> (2)"));
    assert!(announcement.body.contains("pour 5 lancers"));

    // L'année d'avant n'a pas de fichier : rien ne part.
    (JOB.run)(t.app.clone(), ports(&outbox), "2026".to_owned())
        .await
        .expect("no recap");
    assert_eq!(outbox.announcements.lock().expect("lock").len(), 1);
    // L'aperçu lit l'année en cours, encore muette.
    assert_eq!(preview(&t.app).await.expect("preview"), None);
    t.close().await;
}

#[tokio::test]
async fn a_recap_too_late_is_not_published() {
    let t = TestApp::new("recap-late", "2027-03-10T11:30:00Z").await;
    let last_year: Timestamp = "2026-06-01T12:00:00Z".parse().expect("time");
    t.app.stats.add(
        last_year,
        Counter::Message {
            user: 1,
            channel: 9,
            day: "2026-06-01".to_owned(),
        },
        3,
    );
    t.app.stats.flush(t.app.clock.now()).await.expect("flush");
    let outbox = Arc::new(FakeOutbox::default());
    (JOB.run)(t.app.clone(), ports(&outbox), "2027".to_owned())
        .await
        .expect("late");
    assert!(outbox.announcements.lock().expect("lock").is_empty());
    t.close().await;
}

#[tokio::test]
async fn the_preview_reads_the_year_in_progress_buffer_included() {
    let t = TestApp::new("recap-preview", "2026-12-05T11:30:00Z").await;
    t.app.stats.add(
        t.app.clock.now(),
        Counter::Message {
            user: 4,
            channel: 9,
            day: "2026-12-05".to_owned(),
        },
        2,
    );
    let preview = preview(&t.app).await.expect("preview").expect("something");
    assert_eq!(preview.title, "🎆 Le récap de l'année 2026");
    assert!(preview.body.contains("🥇 <@4> (2)"));
    t.close().await;
}

/// Les requêtes de l'année, sur une table de référence : seuil de chance, égalités départagées par
/// le plus petit identifiant, ship à deux ou trois.
#[tokio::test]
async fn the_year_reads_its_tables_like_the_rules_say() {
    let t = TestApp::new("recap-tables", "2027-01-01T11:30:00Z").await;
    let path = crate::stats::Stats::path(&t.app.instance.data_dir, 2026);
    let db = pcr_db::StatsDb::open(&path).await.expect("stats");
    sqlx::raw_sql(
        "INSERT INTO message_stats (user_id, channel_id, day, count) VALUES
           (3, 1, '2026-01-01', 5), (2, 1, '2026-01-01', 5), (1, 1, '2026-01-01', 1);
         INSERT INTO pokemon_stats (user_id, throws, catches, expected_catches) VALUES
           (1, 10, 9, 1.0), (2, 30, 12, 6.5), (3, 40, 5, 9.0);
         INSERT INTO randomizabaise_stats (message_id, user_a, user_b, user_c, reaction_count)
           VALUES (1, 5, 6, NULL, 4), (2, 7, 8, 9, 4);",
    )
    .execute(db.writer())
    .await
    .expect("rows");
    db.close().await;
    let year =
        pcr_db::stats::recap::year(&pcr_db::StatsDb::open(&path).await.expect("stats"), 2, 30)
            .await
            .expect("year");
    let users: Vec<i64> = year.top_messages.iter().map(|r| r.user).collect();
    assert_eq!(
        users,
        [2, 3],
        "à égalité, le plus petit identifiant d'abord"
    );
    // #1 a eu de la chance, mais en 10 lancers seulement ; #3 a eu moins que prévu.
    assert_eq!(year.luckiest, Some((2, 5.5)));
    assert_eq!(year.best_ship, Some((vec![5, 6], 4)));
    t.close().await;
}

/// « Mon récap » : le bouton du récap public porte l'année, et chacun y lit ses chiffres, son rang
/// départagé comme les podiums, sa chance seulement au-delà du seuil de lancers.
#[tokio::test]
async fn my_recap_tells_my_own_year() {
    let t = TestApp::new("recap-mine", "2027-01-01T11:30:00Z").await;
    let path = crate::stats::Stats::path(&t.app.instance.data_dir, 2026);
    let db = pcr_db::StatsDb::open(&path).await.expect("stats");
    sqlx::raw_sql(
        "INSERT INTO message_stats (user_id, channel_id, day, count) VALUES
           (3, 1, '2026-01-01', 5), (2, 1, '2026-01-01', 3), (2, 2, '2026-02-01', 2),
           (1, 1, '2026-01-01', 1);
         INSERT INTO word_stats (user_id, word, count) VALUES (2, 'salut', 4), (2, 'bonjour', 4);
         INSERT INTO pokemon_stats (user_id, throws, catches, expected_catches, evolutions)
           VALUES (1, 10, 9, 1.0, 0), (2, 30, 3, 6.5, 2);
         INSERT INTO randomizabaise_stats (message_id, user_a, user_b, user_c, reaction_count)
           VALUES (1, 5, 6, 2, 0);",
    )
    .execute(db.writer())
    .await
    .expect("rows");
    db.close().await;

    let public = year(&t.app, t.app.clock.now(), 2026)
        .await
        .expect("year")
        .expect("told");
    let button = public.button.expect("button");
    assert_eq!(button.custom_id, "recap|mine|2026");
    assert_eq!(rules::mine::year_of(&button.custom_id), Some(2026));

    let Personal::Told(told) = mine(&t.app, 2026, 2).await.expect("mine") else {
        panic!("told");
    };
    assert_eq!(told.title, "🎆 Ton année 2026");
    assert!(
        told.body.contains("5 messages, 1er du serveur"),
        "#3 en a autant, mais un plus grand identifiant : {}",
        told.body
    );
    assert!(told.body.contains("« bonjour » (4 fois)"));
    assert!(
        told.body
            .contains("3 captures pour 30 lancers, 2e du serveur")
    );
    assert!(told.body.contains("🍂 3,5 captures de moins que prévu."));
    assert!(told.body.contains("2 évolutions."));
    assert!(told.body.contains("tiré au sort 1 fois"));

    // #1 n'a lancé que 10 fois : sa chance se tait, comme dans le récap public.
    let Personal::Told(first) = mine(&t.app, 2026, 1).await.expect("mine") else {
        panic!("told");
    };
    assert!(!first.body.contains("prévu"), "{}", first.body);

    assert_eq!(
        mine(&t.app, 2026, 42).await.expect("mine"),
        Personal::Silent("📭 Je n'ai aucune statistique à ton nom pour 2026.".to_owned())
    );
    assert_eq!(
        mine(&t.app, 2020, 2).await.expect("mine"),
        Personal::Silent("📭 Les statistiques de 2020 ne sont plus disponibles.".to_owned())
    );
    t.close().await;
}
