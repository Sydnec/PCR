//! Les parcs : ouverture (tirage horaire ou `/admin safarispawn`), balayage de ce qui a expiré.
//!
//! L'ouverture tient dans une transaction : balayer les parcs échus (un parc public périmé encore
//! ouvert bloquerait la revendication), revendiquer, déclarer le message et poser la pause des
//! apparitions. La v1 ne posait la pause qu'une fois le message parti ; ici le message part après le
//! commit et le worker le reprend jusqu'à ce qu'il passe : la pause n'attend pas.

use pcr_core::{
    clock::paris,
    pokemon::{
        safari::{self as rules, text},
        spawn as spawn_rules,
    },
};
use pcr_db::{
    Conn, DbError,
    pokemon::safari::{self as visits, NewPark},
    public_messages,
};
use rand::{Rng, RngExt as _};
use tokio::sync::watch;

use super::{PARK_MESSAGE, expire};
use crate::{App, error::UseCaseError};

/// Le rythme du balayage ; le tirage, lui, n'a lieu qu'une fois par heure.
const TICK: std::time::Duration = std::time::Duration::from_mins(5);
/// Le passage horaire revendiqué dans `job_runs` : un redémarrage ne tire pas deux fois la même heure.
const DRAW_JOB: &str = "safari_draw";
const DRAW_LEASE_MS: i64 = 10 * 60 * 1000;

/// Une ouverture demandée.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Opening {
    /// L'administrateur qui l'ouvre (`None` : le tirage horaire).
    pub opened_by: Option<i64>,
    /// Le dresseur à qui le parc est offert.
    pub reserved_for: Option<i64>,
    /// Suspendre les apparitions ; `None` : seulement pour un parc public. `Some(false)` les relance
    /// même si un parc précédent les avait gelées.
    pub pause: Option<bool>,
    /// Un administrateur passe outre le délai entre deux parcs (pas l'unicité du parc public).
    pub ignore_cooldown: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opened {
    pub park: i64,
    pub paused: bool,
    /// Les apparitions reprennent immédiatement (`pause` à `false`).
    pub resumed: bool,
}

/// Ferme ce qui a expiré dans la transaction : visites (leur direct devient leur bilan) et parcs (leur
/// message perd son bouton). Vrai si un message est à réécrire.
async fn sweep_in(conn: &mut Conn, now_ms: i64) -> Result<bool, DbError> {
    let sessions = expire(conn, None, now_ms).await?;
    let parks = visits::close_expired(conn, now_ms).await?;
    for park in &parks {
        public_messages::touch(conn, PARK_MESSAGE, *park, now_ms).await?;
        tracing::info!(park, "safari park closed");
    }
    Ok(sessions || !parks.is_empty())
}

/// Le balayage : au démarrage, à chaque tour, et avant chaque ouverture.
pub async fn sweep(app: &App) -> Result<(), DbError> {
    let now_ms = app.clock.now().as_millisecond();
    let mut tx = app.db.writer().begin().await?;
    let changed = sweep_in(&mut tx, now_ms).await?;
    tx.commit().await?;
    if changed {
        app.public_messages_changed();
    }
    Ok(())
}

/// Ouvre un parc dans le salon des apparitions.
pub async fn open(app: &App, opening: &Opening) -> Result<Opened, UseCaseError> {
    let channel = super::super::spawn::channel(app)
        .ok_or_else(|| UseCaseError::refused(spawn_rules::NO_CHANNEL))?;
    let config = app.game_config();
    let safari = &config.pokemon.safari;
    let now_ms = app.clock.now().as_millisecond();
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    sweep_in(&mut tx, now_ms).await?;
    let opens_after = if opening.ignore_cooldown || opening.reserved_for.is_some() {
        now_ms
    } else {
        rules::opens_after(safari, now_ms)
    };
    let park = visits::claim(
        &mut tx,
        &NewPark {
            opened_at: now_ms,
            expires_at: rules::park_expiry(safari, now_ms),
            opened_by: opening.opened_by,
            reserved_for: opening.reserved_for,
            opens_after,
        },
    )
    .await?
    .ok_or_else(|| UseCaseError::refused(text::PARK_BLOCKED))?;
    public_messages::create(&mut tx, PARK_MESSAGE, park, channel, now_ms).await?;
    // Un parc réservé ne gèle pas le salon : c'est un cadeau personnel, pas un événement de serveur.
    let paused = opening.pause.unwrap_or(opening.reserved_for.is_none());
    let resumed = opening.pause == Some(false);
    if paused {
        visits::pause_spawns(&mut tx, rules::spawn_pause_until(safari, now_ms)).await?;
    } else if resumed {
        visits::resume_spawns(&mut tx).await?;
    }
    tx.commit().await.map_err(DbError::from)?;
    app.public_messages_changed();
    tracing::info!(park, ?opening, paused, "safari park opened");
    Ok(Opened {
        park,
        paused,
        resumed,
    })
}

/// Le tirage de l'heure en cours, une fois par heure de Paris (revendiquée en base). Un tirage
/// gagnant trop tôt après le dernier parc échoue simplement, sans bruit.
async fn draw(app: &App, rng: &mut (impl Rng + Send)) {
    let now = app.clock.now();
    let hour = paris().to_datetime(now).strftime("%Y-%m-%dT%H").to_string();
    let now_ms = now.as_millisecond();
    match pcr_db::jobs::claim(&app.db, DRAW_JOB, &hour, now_ms, DRAW_LEASE_MS).await {
        Ok(true) => {}
        Ok(false) => return,
        Err(error) => {
            tracing::error!(?error, "claiming the safari draw failed");
            return;
        }
    }
    let config = app.game_config();
    if config.pokemon.enabled && rules::opens_by_chance(&config.pokemon.safari, rng.random()) {
        match open(app, &Opening::default()).await {
            Ok(_) | Err(UseCaseError::Refused(_)) => {}
            // L'heure est tirée quoi qu'il arrive : la retirer après le bail donnerait plus d'une
            // chance par heure.
            Err(error) => tracing::error!(?error, "opening a safari park failed"),
        }
    }
    if let Err(error) = pcr_db::jobs::finish(&app.db, DRAW_JOB, &hour, now_ms).await {
        tracing::error!(?error, "marking the safari draw done failed");
    }
}

/// Balaie ce qui a expiré et tire le parc de l'heure, jusqu'à l'arrêt.
pub async fn run(app: App, mut shutdown: watch::Receiver<bool>) {
    loop {
        if let Err(error) = sweep(&app).await {
            tracing::error!(?error, "safari sweep failed");
        }
        draw(&app, &mut App::rng()).await;
        tokio::select! {
            () = tokio::time::sleep(TICK) => {}
            _ = shutdown.wait_for(|stop| *stop) => return,
        }
    }
}
