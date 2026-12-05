//! Les saisons : l'annonce d'une génération qui s'ouvre, le bilan de la saison qu'elle clôt, et
//! l'aperçu de la saison en cours (`/admin saison`).
//!
//! Publier « exactement une fois » tient en base, rien en mémoire :
//! - la ligne de `pokemon_season_recaps`, créée à la première tentative avec les bornes du moment ;
//! - la revendication d'un essai (`claim`), dont l'attente grandit à chaque lecture ratée ;
//! - la clôture : `posted_at` et le message public `season_recap`, écrits dans la même transaction,
//!   ou `skipped_at` pour une saison qu'on ne publie pas (trop ancienne, ou rien à dire).
//!
//! L'envoi lui-même est celui des messages publics : réessayé par le worker, jamais doublé. La v1
//! postait elle-même, puis retentait l'écriture de `posted_at` (`recordRetries`) : ce risque de
//! doublon n'existe plus.

use pcr_core::pokemon::season::{self as rules, Stats, opening, text};
use pcr_db::{DbError, pokemon::season as recaps, public_messages};

use crate::{
    App,
    outbox::{Announcement, Outbox},
};

mod compute;

pub use compute::{Window, compute};

/// Le type du message public d'un bilan ; son entité est le numéro de la saison.
pub const MESSAGE: &str = "season_recap";

/// La couleur de l'annonce d'une génération (celle de la v1).
const OPENING_COLOR: u32 = 0xf1_c4_0f;
const HOUR_MS: i64 = 3_600_000;
const MINUTE_MS: i64 = 60_000;

/// L'instant d'ouverture de `generation`, ou `None` tant qu'on ne le sait pas.
async fn opening_of(app: &App, generation: u8, now_ms: i64) -> Result<Option<i64>, DbError> {
    let mut conn = app.db.reader().acquire().await?;
    let announced = recaps::announced_at(&mut conn, i64::from(generation)).await?;
    Ok(rules::opening_of(
        &app.game_config().pokemon,
        generation,
        announced,
        now_ms,
    ))
}

/// Ce que montre `/admin saison`.
#[derive(Debug, Clone, PartialEq)]
pub enum Preview {
    /// L'ouverture de la génération en cours n'est pas encore enregistrée.
    Unknown(u8),
    /// La saison en cours, de son ouverture à maintenant.
    Ready(Box<Stats>),
}

/// La saison en cours, de son ouverture à maintenant. Ne publie rien et n'enregistre rien.
pub async fn preview(app: &App) -> Result<Preview, DbError> {
    let season = super::generation(app);
    let now_ms = app.clock.now_ms();
    let Some(start) = opening_of(app, season, now_ms).await? else {
        return Ok(Preview::Unknown(season));
    };
    let mut conn = app.db.reader().acquire().await?;
    let window = Window {
        season,
        start,
        end: now_ms,
    };
    Ok(Preview::Ready(Box::new(
        compute(&mut conn, &app.game_config(), window).await,
    )))
}

/// Les statistiques publiées de `season`, que relit le rendu de son message.
pub async fn published(app: &App, season: i64) -> Result<Option<Stats>, DbError> {
    let mut conn = app.db.reader().acquire().await?;
    let payload = recaps::payload(&mut conn, season).await?;
    Ok(payload.and_then(|json| match serde_json::from_str(&json) {
        Ok(stats) => Some(stats),
        Err(error) => {
            tracing::error!(%error, season, "unreadable season recap payload");
            None
        }
    }))
}

/// Annonce les générations ouvertes qui ne l'ont pas encore été. La première ne s'annonce pas :
/// elle était là dès le premier jour. La revendication précède l'envoi : une annonce ratée ne se
/// répète pas chaque minute dans le salon.
pub async fn announce_generations(app: &App, outbox: &dyn Outbox) -> Result<(), DbError> {
    let config = app.game_config();
    if !config.pokemon.enabled {
        return Ok(());
    }
    let now_ms = app.clock.now_ms();
    for generation in 2..=super::generation(app) {
        let mut conn = app.db.writer().acquire().await?;
        if !recaps::claim_announcement(&mut conn, i64::from(generation), now_ms).await? {
            continue;
        }
        drop(conn);
        tracing::info!(generation, "generation opened");
        let Some(channel) = super::spawn::channel(app) else {
            continue;
        };
        let role = app
            .instance
            .discord
            .pokemon_role_id
            .and_then(|id| i64::try_from(id).ok());
        let announcement = Announcement {
            title: opening::opened_title(generation),
            body: opening::opened_body(&config.pokemon, generation),
            color: OPENING_COLOR,
            button: None,
        };
        if let Err(error) = outbox.announce(channel, role, announcement).await {
            tracing::error!(%error, generation, "generation announcement failed");
        }
    }
    Ok(())
}

/// Ce qu'a fait un passage pour une saison.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Published {
    /// Rien : bornes inconnues, saison close, ou essai déjà en cours.
    Nothing,
    /// Écartée : trop ancienne, ou rien à dire.
    Skipped,
    /// Une lecture a échoué : l'essai se refera après l'attente.
    Failed,
    Posted,
}

/// Publie les bilans des saisons closes : la saison N part quand la génération N+1 est ouverte.
pub async fn publish_due(app: &App) -> Result<(), DbError> {
    let config = app.game_config();
    if !config.pokemon.enabled || !config.pokemon.season_recap.enabled {
        return Ok(());
    }
    // Sans salon, il n'y a nulle part où publier : rien n'est entamé.
    let Some(channel) = super::spawn::channel(app) else {
        return Ok(());
    };
    for season in 1..super::generation(app) {
        if let Err(error) = publish(app, season, channel).await {
            tracing::error!(?error, season, "season recap failed");
        }
    }
    Ok(())
}

/// Un passage pour `season`.
pub async fn publish(app: &App, season: u8, channel: i64) -> Result<Published, DbError> {
    let config = app.game_config();
    let recap = &config.pokemon.season_recap;
    let now_ms = app.clock.now_ms();
    let number = i64::from(season);
    let mut conn = app.db.reader().acquire().await?;
    let existing = recaps::recap(&mut conn, number).await?;
    drop(conn);
    let row = if let Some(row) = existing {
        row
    } else {
        let (Some(start), Some(end)) = (
            opening_of(app, season, now_ms).await?,
            opening_of(app, season + 1, now_ms).await?,
        ) else {
            return Ok(Published::Nothing);
        };
        let mut writer = app.db.writer().acquire().await?;
        recaps::open(&mut writer, number, start, end).await?;
        let Some(row) = recaps::recap(&mut writer, number).await? else {
            return Ok(Published::Nothing);
        };
        row
    };
    if row.posted_at.is_some() || row.skipped_at.is_some() {
        return Ok(Published::Nothing);
    }
    let mut writer = app.db.writer().acquire().await?;
    if now_ms - row.ended_at > i64::from(recap.publish_within_hours) * HOUR_MS {
        if recaps::skip(&mut writer, number, now_ms).await? {
            tracing::info!(season, "season recap skipped: too old");
        }
        return Ok(Published::Skipped);
    }
    let retry_ms = i64::from(recap.retry_minutes) * MINUTE_MS;
    if !recaps::claim(&mut writer, number, retry_ms, now_ms).await? {
        return Ok(Published::Nothing);
    }
    drop(writer);
    let window = Window {
        season,
        start: row.started_at,
        end: row.ended_at,
    };
    let mut reader = app.db.reader().acquire().await?;
    let stats = compute(&mut reader, &config, window).await;
    drop(reader);
    // Un bilan amputé ne part pas, et une saison illisible n'est pas une saison sans rien à dire.
    if !stats.failures.is_empty() {
        tracing::error!(season, failures = ?stats.failures, "season recap not published");
        return Ok(Published::Failed);
    }
    if text::blocks(&config.pokemon, &stats, &text::header(&stats)).is_empty() {
        let mut writer = app.db.writer().acquire().await?;
        if recaps::skip(&mut writer, number, now_ms).await? {
            tracing::info!(season, "season recap skipped: nothing to say");
        }
        return Ok(Published::Skipped);
    }
    let payload = match serde_json::to_string(&stats) {
        Ok(payload) => payload,
        Err(error) => {
            tracing::error!(%error, season, "season recap not serializable");
            return Ok(Published::Failed);
        }
    };
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    let posted = recaps::post(&mut tx, number, &payload, now_ms).await?;
    if posted {
        public_messages::create(&mut tx, MESSAGE, number, channel, now_ms).await?;
    }
    tx.commit().await.map_err(DbError::from)?;
    if !posted {
        return Ok(Published::Nothing);
    }
    app.public_messages_changed();
    tracing::info!(season, "season recap published");
    Ok(Published::Posted)
}

/// L'annonce des générations puis les bilans, chaque minute jusqu'à l'arrêt. Le bilan suit
/// l'annonce dans le salon, et part même si elle a échoué.
pub async fn run(
    app: App,
    outbox: std::sync::Arc<dyn Outbox>,
    mut shutdown: tokio::sync::watch::Receiver<bool>,
) {
    loop {
        if let Err(error) = announce_generations(&app, outbox.as_ref()).await {
            tracing::error!(?error, "generation announcement sweep failed");
        }
        if let Err(error) = publish_due(&app).await {
            tracing::error!(?error, "season recap sweep failed");
        }
        tokio::select! {
            () = tokio::time::sleep(std::time::Duration::from_mins(1)) => {}
            _ = shutdown.wait_for(|stop| *stop) => return,
        }
    }
}

#[cfg(test)]
mod tests;
