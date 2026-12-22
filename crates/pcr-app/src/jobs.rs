//! Les tâches de calendrier (saints du jour, anniversaires, calendrier de l'Avent, récap annuel…) :
//! une échéance par période, en heure de Paris (`pcr_core::schedule`), revendiquée dans `job_runs`.
//! L'échéance se relit à chaque tour dans la config et l'instance : changer l'heure des vœux par
//! `/admin config` vaut dès le tour suivant, et une tâche sans salon configuré ne part pas. La
//! boucle vit avec la connexion Discord (`pcr-discord` la lance), où partent ses messages.
//!
//! La boucle regarde régulièrement quelles échéances de la période en cours sont passées : au
//! démarrage, une échéance manquée pendant l'arrêt part donc tout de suite, et une seule fois. Une
//! tâche qui déclare `catch_up_days` rattrape aussi les jours précédents restés sans passage terminé
//! (une coupure de plus d'un jour), du plus ancien au plus récent, puis le jour en cours ; ce
//! rattrapage se regarde au démarrage puis toutes les [`CATCH_UP_EVERY`], pas à chaque tour. Les
//! balayages (fuites, rappels échus, réparation des messages) ne passent pas par ici : ils tournent
//! en continu et l'état en base suffit à les rendre idempotents.

use std::{future::Future, pin::Pin, time::Duration};

use pcr_core::schedule::Schedule;
use tokio::sync::watch;

use crate::{App, outbox::Ports};

/// Cadence de vérification : une échéance part au plus cette durée après son heure.
const TICK: Duration = Duration::from_secs(30);
/// Cadence du rattrapage des jours passés : une coupure se compte en heures, inutile de relire les
/// passages à chaque tour.
const CATCH_UP_EVERY: Duration = Duration::from_mins(15);
/// Un passage revendiqué mais jamais terminé (arrêt brutal, erreur) se reprend après ce délai,
/// multiplié par le nombre de tentatives.
const LEASE_MS: i64 = 10 * 60 * 1000;

pub type JobError = Box<dyn std::error::Error + Send + Sync>;
pub type JobFuture = Pin<Box<dyn Future<Output = Result<(), JobError>> + Send>>;

/// Une tâche de calendrier. `schedule` : son échéance selon la config du moment, `None` si elle est
/// coupée ; `run` reçoit la clé de la période qu'elle traite. `catch_up_days` : combien de jours
/// passés se rattrapent (0 : seulement le jour même, comme des vœux qui seraient faux le lendemain).
#[derive(Debug, Clone, Copy)]
pub struct Job {
    pub name: &'static str,
    pub schedule: fn(&App) -> Option<Schedule>,
    pub catch_up_days: u16,
    pub run: fn(App, Ports, String) -> JobFuture,
}

/// Les tâches du bot ; chaque fonctionnalité y ajoute la sienne.
pub fn all() -> Vec<Job> {
    vec![
        crate::birthdays::JOB,
        crate::cotd::JOB,
        crate::advent::JOB,
        crate::recap::JOB,
        crate::pokemon::quests::WEEKLY_JOB,
        crate::pokemon::quests::DAILY_JOB,
    ]
}

/// Chaque jour à `hour` heures (heure de Paris, réglage de jeu). 2 h, qui manque ou double la nuit
/// du changement d'heure, devient 3 h ; une heure hors du jour n'est pas une échéance.
pub fn daily_at(hour: u32) -> Option<Schedule> {
    let hour = if hour == 2 { 3 } else { hour };
    let schedule = Schedule::Daily {
        hour: i8::try_from(hour).ok()?,
        minute: 0,
    };
    schedule.is_valid().then_some(schedule)
}

/// Chaque lundi à `hour` heures, aux mêmes règles que [`daily_at`].
pub fn weekly_at(hour: u32) -> Option<Schedule> {
    let Schedule::Daily { hour, minute } = daily_at(hour)? else {
        return None;
    };
    Some(Schedule::Weekly { hour, minute })
}

/// Exécute les échéances dues jusqu'à l'arrêt.
pub async fn run(app: App, jobs: Vec<Job>, ports: Ports, mut shutdown: watch::Receiver<bool>) {
    let mut last_catch_up: Option<tokio::time::Instant> = None;
    loop {
        let catch_up = last_catch_up.is_none_or(|at| at.elapsed() >= CATCH_UP_EVERY);
        if catch_up {
            last_catch_up = Some(tokio::time::Instant::now());
        }
        for job in &jobs {
            run_due(&app, &ports, job, catch_up).await;
        }
        tokio::select! {
            () = tokio::time::sleep(TICK) => {}
            _ = shutdown.wait_for(|stop| *stop) => return,
        }
    }
}

async fn run_due(app: &App, ports: &Ports, job: &Job, catch_up: bool) {
    let now = app.clock.now();
    let Some(schedule) = (job.schedule)(app).filter(|schedule| schedule.is_valid()) else {
        return;
    };
    let Some((period, _)) = schedule.due(now) else {
        return;
    };
    if catch_up {
        for missed in missed_periods(app, job, schedule.missed(now, job.catch_up_days)).await {
            run_period(app, ports, job, missed).await;
        }
    }
    run_period(app, ports, job, period).await;
}

/// Parmi `window` (jours passés, du plus ancien au plus récent), ceux qui n'ont pas de passage
/// terminé, mais seulement après le premier passage connu de la tâche : sans lui, la tâche vient
/// d'être mise en service et ces jours-là ne la concernent pas.
async fn missed_periods(app: &App, job: &Job, window: Vec<String>) -> Vec<String> {
    let Some(oldest) = window.first() else {
        return Vec::new();
    };
    let read = async {
        let first = pcr_db::jobs::first_period(&app.db, job.name).await?;
        let done = pcr_db::jobs::done_since(&app.db, job.name, oldest).await?;
        Ok::<_, pcr_db::DbError>((first, done))
    };
    let (Some(first), done) = (match read.await {
        Ok(read) => read,
        Err(error) => {
            tracing::error!(?error, job = job.name, "reading past job runs failed");
            return Vec::new();
        }
    }) else {
        return Vec::new();
    };
    window
        .into_iter()
        .filter(|period| *period >= first && !done.contains(period))
        .collect()
}

async fn run_period(app: &App, ports: &Ports, job: &Job, period: String) {
    let now = app.clock.now();
    match pcr_db::jobs::claim(&app.db, job.name, &period, now.as_millisecond(), LEASE_MS).await {
        Ok(true) => {}
        Ok(false) => return,
        Err(error) => {
            tracing::error!(?error, job = job.name, "claiming a job run failed");
            return;
        }
    }
    tracing::info!(job = job.name, %period, "job started");
    // Une tâche par passage : un panic ne fait tomber que ce passage, pas la boucle de toutes les
    // tâches.
    let outcome = tokio::spawn((job.run)(app.clone(), ports.clone(), period.clone()))
        .await
        .unwrap_or_else(|panic| Err(format!("job panicked: {panic}").into()));
    match outcome {
        Ok(()) => {
            let done = app.clock.now_ms();
            if let Err(error) = pcr_db::jobs::finish(&app.db, job.name, &period, done).await {
                // Le passage se rejouera après son bail : moins grave que de le croire fait.
                tracing::error!(?error, job = job.name, %period, "marking a job run done failed");
            }
        }
        // Laissé non terminé : repris après le bail, qui s'allonge à chaque tentative.
        Err(error) => tracing::error!(%error, job = job.name, %period, "job failed"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_daily_hour_from_the_config_becomes_a_deadline() {
        assert_eq!(daily_at(9), Some(Schedule::Daily { hour: 9, minute: 0 }));
        assert_eq!(daily_at(2), Some(Schedule::Daily { hour: 3, minute: 0 }));
        assert_eq!(daily_at(0), Some(Schedule::Daily { hour: 0, minute: 0 }));
        assert_eq!(daily_at(24), None);
    }

    #[tokio::test]
    async fn the_advent_catches_up_days_missed_after_its_first_run_oldest_first() {
        use std::sync::Arc;

        use crate::testing::{FakeOutbox, FakeWeb, TestApp};

        let t = TestApp::new("jobs-catch-up", "2026-12-05T11:00:00Z").await;
        let outbox = Arc::new(FakeOutbox::default());
        let ports = Ports {
            outbox: Arc::clone(&outbox) as _,
            web: Arc::new(FakeWeb::default()),
        };
        let job = crate::advent::JOB;
        let opened = || -> Vec<String> {
            let threads = outbox.threads.lock().expect("lock");
            threads.iter().map(|(_, name, _)| name.clone()).collect()
        };

        // Jamais passée : rien d'avant aujourd'hui (jours d'avant la mise en service).
        run_due(&t.at("2026-12-02T11:00:00Z"), &ports, &job, true).await;
        assert_eq!(opened().len(), 1);
        assert!(opened()[0].starts_with("Jour 2 "));

        // Coupure du 3 au 5 : le 3 et le 4 s'ouvrent, dans l'ordre, puis le 5.
        run_due(&t.app, &ports, &job, true).await;
        let days: Vec<String> = opened()
            .iter()
            .map(|name| name.split(" - ").next().unwrap_or_default().to_owned())
            .collect();
        assert_eq!(days, ["Jour 2", "Jour 3", "Jour 4", "Jour 5"]);

        // Une fois rattrapés, plus rien ne se rouvre.
        run_due(&t.app, &ports, &job, true).await;
        assert_eq!(opened().len(), 4);
        t.close().await;
    }
}
