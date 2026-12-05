//! Les sessions du site : ouverture à la connexion, lecture à chaque requête, fermeture, et la
//! purge des sessions expirées (chaque heure, `run`). Le jeton lui-même ne quitte jamais le site :
//! seule son empreinte arrive ici.

use pcr_db::{DbError, web_sessions};

pub use pcr_db::web_sessions::WebSession;

use crate::App;

/// Ouvre une session pour `web.sessionHours` ; rend son échéance (ms).
pub async fn open(
    app: &App,
    token_hash: &[u8],
    user_id: i64,
    username: String,
    avatar: Option<String>,
) -> Result<WebSession, DbError> {
    let now_ms = app.clock.now_ms();
    let hours = i64::from(app.game_config().web.session_hours.max(1));
    let session = WebSession {
        user_id,
        username,
        avatar,
        expires_at: now_ms + hours * 3_600_000,
    };
    let mut conn = app.db.writer().acquire().await?;
    web_sessions::create(&mut conn, token_hash, &session, now_ms).await?;
    Ok(session)
}

/// La session d'un jeton, si elle court encore.
pub async fn find(app: &App, token_hash: &[u8]) -> Result<Option<WebSession>, DbError> {
    let mut conn = app.db.reader().acquire().await?;
    web_sessions::find(&mut conn, token_hash, app.clock.now_ms()).await
}

/// Ferme une session.
pub async fn close(app: &App, token_hash: &[u8]) -> Result<(), DbError> {
    let mut conn = app.db.writer().acquire().await?;
    web_sessions::delete(&mut conn, token_hash).await
}

/// Efface les sessions expirées, chaque heure jusqu'à l'arrêt : une session échue ne sert déjà
/// plus, la purge ne fait que tenir la table courte.
pub async fn run(app: App, mut shutdown: tokio::sync::watch::Receiver<bool>) {
    loop {
        match app.db.writer().acquire().await {
            Ok(mut conn) => match web_sessions::purge(&mut conn, app.clock.now_ms()).await {
                Ok(0) => {}
                Ok(purged) => tracing::info!(purged, "expired web sessions purged"),
                Err(error) => tracing::error!(?error, "purging web sessions failed"),
            },
            Err(error) => tracing::error!(?error, "purging web sessions failed"),
        }
        tokio::select! {
            () = tokio::time::sleep(std::time::Duration::from_hours(1)) => {}
            _ = shutdown.wait_for(|stop| *stop) => return,
        }
    }
}
