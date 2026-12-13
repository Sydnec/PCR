//! Le récap annuel (propre à la v2) : le 1er janvier à `annualRecap.hour` (heure de Paris), le
//! bilan de l'année écoulée part dans le salon du récap. La tâche de calendrier le revendique une
//! fois par année (`job_runs`) ; `/admin recap-annuel apercu` montre celui de l'année en cours,
//! sans rien publier. Son bouton « Mon récap » donne à chacun ses propres chiffres ([`mine`]).

use jiff::Timestamp;
use pcr_core::{
    clock::paris_date,
    recap::{self as rules, Ranked, Year, mine},
    schedule::Schedule,
};
use pcr_db::DbError;

use crate::{
    App,
    jobs::{Job, JobFuture},
    outbox::{Announcement, Button, Ports},
};

/// Coupée sans salon du récap, ou désactivée.
pub const JOB: Job = Job {
    name: "annual_recap",
    catch_up_days: 0,
    schedule: |app| {
        let config = app.game_config();
        let recap = &config.annual_recap;
        app.instance.discord.recap_channel_id?;
        if !recap.enabled {
            return None;
        }
        // 2 h manque ou double la nuit du changement d'heure ; le 1er janvier n'en a pas, mais la
        // règle des échéances vaut pour toutes.
        let hour = if recap.hour == 2 { 3 } else { recap.hour };
        let schedule = Schedule::Yearly {
            month: 1,
            day: 1,
            hour: i8::try_from(hour).ok()?,
            minute: 0,
        };
        schedule.is_valid().then_some(schedule)
    },
    run: |app, ports, period| publish(app, ports, period),
};

/// L'année `year` racontée ; `None` si elle n'a rien à dire ou pas de fichier de stats.
pub async fn year(app: &App, now: Timestamp, year: i16) -> Result<Option<Announcement>, DbError> {
    let config = app.game_config();
    let recap = &config.annual_recap;
    let Some(found) = app
        .stats
        .year(
            now,
            year,
            i64::from(recap.top_size.max(1)),
            i64::from(recap.min_throws_for_luck),
        )
        .await?
    else {
        return Ok(None);
    };
    let year = to_rules(year, found);
    Ok(rules::body(&year).map(|body| Announcement {
        title: rules::title(year.year),
        body,
        color: rules::COLOR,
        button: Some(Button {
            label: mine::LABEL.to_owned(),
            custom_id: mine::custom_id(year.year),
        }),
    }))
}

/// `/admin recap-annuel apercu` : le récap de l'année en cours, tel qu'il partirait maintenant.
pub async fn preview(app: &App) -> Result<Option<Announcement>, DbError> {
    let now = app.clock.now();
    year(app, now, paris_date(now).year()).await
}

/// Ce que « Mon récap » répond.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Personal {
    Told(Announcement),
    /// Rien à montrer, et pourquoi.
    Silent(String),
}

/// « Mon récap » : l'année `year` de `user`. La chance suit le même seuil de lancers que le récap du
/// serveur, pour qu'un membre ne lise pas chez lui un chiffre que le récap public aurait tu.
pub async fn mine(app: &App, year: i16, user: i64) -> Result<Personal, DbError> {
    let min_throws = i64::from(app.game_config().annual_recap.min_throws_for_luck);
    let Some(found) = app.stats.mine(app.clock.now(), year, user).await? else {
        return Ok(Personal::Silent(mine::missing(year)));
    };
    let told = mine::Mine {
        year,
        messages: found.messages,
        messages_rank: found.messages_rank,
        word: found.word,
        emoji: found.emoji,
        reactions: found.reactions,
        voice: found.voice,
        longest_voice: found.longest_voice,
        wagered: found.wagered,
        max_win: found.max_win,
        throws: found.throws,
        catches: found.catches,
        catches_rank: found.catches_rank,
        luck: (found.throws >= min_throws).then_some(found.luck),
        shinies: found.shinies,
        legendaries: found.legendaries,
        evolutions: found.evolutions,
        trades: found.trades,
        best_catch: found.best_catch,
        ships: found.ships,
    };
    Ok(match mine::body(&told) {
        Some(body) => Personal::Told(Announcement {
            title: mine::title(year),
            body,
            color: rules::COLOR,
            button: None,
        }),
        None => Personal::Silent(mine::nothing(year)),
    })
}

/// La période est l'année du 1er janvier : on raconte la précédente.
fn publish(app: App, ports: Ports, period: String) -> JobFuture {
    Box::pin(async move {
        let Some(channel) = app.instance.discord.recap_channel_id else {
            return Ok(());
        };
        let new_year = period.parse::<i16>()?;
        let told = new_year.saturating_sub(1);
        let today = paris_date(app.clock.now());
        let late = jiff::civil::Date::new(new_year, 1, 1)?
            .until(today)?
            .get_days();
        if late >= i32::try_from(app.game_config().annual_recap.publish_within_days)? {
            tracing::info!(year = told, late, "annual recap skipped: too late");
            return Ok(());
        }
        let Some(announcement) = year(&app, app.clock.now(), told).await? else {
            tracing::info!(year = told, "annual recap: nothing to tell");
            return Ok(());
        };
        ports
            .outbox
            .announce(i64::try_from(channel)?, None, announcement)
            .await?;
        tracing::info!(year = told, "annual recap published");
        Ok(())
    })
}

fn ranked(rows: Vec<pcr_db::stats::recap::Ranked>) -> Vec<Ranked> {
    rows.into_iter()
        .map(|row| Ranked {
            user: row.user,
            value: row.value,
        })
        .collect()
}

fn to_rules(year: i16, found: pcr_db::stats::recap::Year) -> Year {
    let one = |row: Option<pcr_db::stats::recap::Ranked>| {
        row.map(|row| Ranked {
            user: row.user,
            value: row.value,
        })
    };
    Year {
        year,
        messages: found.messages,
        top_messages: ranked(found.top_messages),
        top_emoji: found.top_emoji,
        top_reactors: ranked(found.top_reactors),
        most_reactions: found.most_reactions,
        top_voice: ranked(found.top_voice),
        longest_voice: one(found.longest_voice),
        wagered: found.wagered,
        top_win: one(found.top_win),
        throws: found.throws,
        catches: found.catches,
        shinies: found.shinies,
        legendaries: found.legendaries,
        top_catchers: ranked(found.top_catchers),
        luckiest: found.luckiest,
        top_species: found.top_species,
        best_ship: found.best_ship,
    }
}

#[cfg(test)]
mod tests;
