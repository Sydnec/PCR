//! L'annonce des quêtes dans le salon des apparitions : celles du jour chaque matin, celles de la
//! semaine le lundi (ou plus tard dans la semaine si le bot était arrêté). Elle n'appelle personne.

use pcr_core::{
    pokemon::{
        center::Button as Center,
        quests::{self as rules, Period, Quest, Scope},
    },
    schedule::Schedule,
};
use pcr_db::DbError;
use rand::Rng;

use super::{check_open, drawn, ensure_drawn};
use crate::{
    App,
    jobs::{Job, JobFuture, daily_at, weekly_at},
    outbox::{Announcement, Button, Ports},
    pokemon::spawn,
};

/// L'ocre du panneau des quêtes.
const COLOR: u32 = 0xc2_7c_0e;

pub const DAILY_JOB: Job = Job {
    name: "quests_day",
    catch_up_days: 0,
    schedule: |app| schedule(app, daily_at),
    run: |app, ports, _period| post(app, ports, Scope::Day),
};

pub const WEEKLY_JOB: Job = Job {
    name: "quests_week",
    catch_up_days: 0,
    schedule: |app| schedule(app, weekly_at),
    run: |app, ports, _period| post(app, ports, Scope::Week),
};

/// Coupée sans salon des apparitions, quêtes fermées ou annonce désactivée.
fn schedule(app: &App, at: fn(u32) -> Option<Schedule>) -> Option<Schedule> {
    spawn::channel(app)?;
    let config = app.game_config();
    check_open(&config.pokemon).ok()?;
    let announce = &config.pokemon.quests.announce;
    announce.enabled.then(|| at(announce.hour)).flatten()
}

/// L'annonce des quêtes en cours ; les tire si personne ne les a encore lues. `None` : rien ne peut
/// sortir.
async fn announcement(
    app: &App,
    scope: Scope,
    rng: &mut (impl Rng + ?Sized),
) -> Result<Option<Announcement>, DbError> {
    let period = Period::at(scope, app.clock.now());
    ensure_drawn(app, rng).await?;
    let mut conn = app.db.reader().acquire().await?;
    let quests: Vec<Quest> = drawn(&mut conn, period)
        .await?
        .into_iter()
        .map(|(_, quest)| quest)
        .collect();
    if quests.is_empty() {
        return Ok(None);
    }
    let config = app.game_config();
    Ok(Some(Announcement {
        title: format!("📜 {}", scope.title()),
        body: rules::announcement(&config.pokemon, &quests, period.end.as_second()),
        color: COLOR,
        button: Some(Button {
            label: rules::OPEN.to_owned(),
            custom_id: Center::Quests.encode(),
        }),
    }))
}

fn post(app: App, ports: Ports, scope: Scope) -> JobFuture {
    Box::pin(async move {
        let Some(channel) = spawn::channel(&app) else {
            return Ok(());
        };
        if let Some(announcement) = announcement(&app, scope, &mut App::rng()).await? {
            ports.outbox.announce(channel, None, announcement).await?;
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::testing::{FakeOutbox, FakeWeb, TestApp};

    #[tokio::test]
    async fn each_scope_announces_its_draw_and_calls_nobody() {
        let t = TestApp::new("quests-announce", "2026-12-22T09:00:00Z").await;
        t.sql(
            r#"INSERT INTO pokemon_quests (scope, period, slot, kind, target, reward) VALUES
               ('day', '2026-12-22', 0, 'captures', 2, '[["ball_super",1]]'),
               ('week', '2026-12-21', 0, 'captures', 15, '[["ball_super",5]]')"#,
        )
        .await;
        let outbox = Arc::new(FakeOutbox::default());
        let ports = Ports {
            outbox: Arc::clone(&outbox) as _,
            web: Arc::new(FakeWeb::default()),
        };
        for job in [WEEKLY_JOB, DAILY_JOB] {
            assert!((job.schedule)(&t.app).is_some());
            (job.run)(t.app.clone(), ports.clone(), String::new())
                .await
                .expect("announced");
        }
        let sent = outbox.announcements.lock().expect("lock").clone();
        assert_eq!(sent.len(), 2);
        assert!(sent.iter().all(|(_, role, _)| role.is_none()));
        assert_eq!(sent[0].2.title, "📜 Quêtes de la semaine");
        assert!(sent[0].2.body.contains("Capture 15 Pokémon"));
        assert_eq!(sent[1].2.title, "📜 Quêtes du jour");
        assert!(sent[1].2.body.starts_with("▫️ Capture 2 Pokémon\n-# 1× "));
        // Minuit à Paris, dans la nuit du 22 au 23.
        assert!(sent[1].2.body.ends_with("\n\nFin <t:1797980400:R>"));
        t.close().await;
    }

    #[tokio::test]
    async fn closed_quests_or_a_disabled_announcement_have_no_deadline() {
        for key in ["pokemon.quests.enabled", "pokemon.quests.announce.enabled"] {
            let t = TestApp::new("quests-announce-off", "2026-12-22T09:00:00Z").await;
            crate::config::set(&t.app, key, "non", 1)
                .await
                .expect("set");
            assert_eq!((DAILY_JOB.schedule)(&t.app), None);
            assert_eq!((WEEKLY_JOB.schedule)(&t.app), None);
            t.close().await;
        }
    }
}
