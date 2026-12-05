//! Les sessions du site (`web_sessions`). Le cookie porte un jeton aléatoire ; seule son empreinte
//! SHA-256 est gardée, si bien qu'une copie de la base n'ouvre aucune session. Une ligne par
//! connexion : se déconnecter n'en efface qu'une.

use sqlx::SqliteConnection;

use crate::DbError;

/// Une session ouverte, avec l'identité Discord figée à la connexion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebSession {
    pub user_id: i64,
    pub username: String,
    pub avatar: Option<String>,
    pub expires_at: i64,
}

/// Ouvre une session.
pub async fn create(
    conn: &mut SqliteConnection,
    token_hash: &[u8],
    session: &WebSession,
    now_ms: i64,
) -> Result<(), DbError> {
    sqlx::query!(
        "INSERT INTO web_sessions (token_hash, user_id, username, avatar, created_at, expires_at)
         VALUES (?, ?, ?, ?, ?, ?)",
        token_hash,
        session.user_id,
        session.username,
        session.avatar,
        now_ms,
        session.expires_at
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// La session d'un jeton, si elle n'a pas expiré.
pub async fn find(
    conn: &mut SqliteConnection,
    token_hash: &[u8],
    now_ms: i64,
) -> Result<Option<WebSession>, DbError> {
    Ok(sqlx::query_as!(
        WebSession,
        "SELECT user_id, username, avatar, expires_at FROM web_sessions
          WHERE token_hash = ? AND expires_at > ?",
        token_hash,
        now_ms
    )
    .fetch_optional(conn)
    .await?)
}

/// Ferme une session (déconnexion, ou accès retiré).
pub async fn delete(conn: &mut SqliteConnection, token_hash: &[u8]) -> Result<(), DbError> {
    sqlx::query!("DELETE FROM web_sessions WHERE token_hash = ?", token_hash)
        .execute(conn)
        .await?;
    Ok(())
}

/// Efface les sessions expirées ; rend leur nombre.
pub async fn purge(conn: &mut SqliteConnection, now_ms: i64) -> Result<u64, DbError> {
    let done = sqlx::query!("DELETE FROM web_sessions WHERE expires_at <= ?", now_ms)
        .execute(conn)
        .await?;
    Ok(done.rows_affected())
}
