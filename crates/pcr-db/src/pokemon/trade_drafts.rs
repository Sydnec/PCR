//! Les brouillons d'échange (`pokemon_trade_drafts`) : privés, courts (`trade.draftMinutes`), et
//! purgés à la création du suivant plutôt que par une tâche. Un côté est rangé en JSON (celui de la
//! v1) ; un brouillon échu se lit comme absent.

use sqlx::SqliteConnection;

use crate::DbError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: i64,
    pub from: i64,
    /// `None` : ouvert à tous.
    pub to: Option<i64>,
    pub channel: Option<i64>,
    pub offer: Option<String>,
    pub request: Option<String>,
    pub counter_of: Option<i64>,
    pub expires_at: i64,
}

/// Un brouillon à ouvrir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewDraft<'a> {
    pub from: i64,
    pub to: Option<i64>,
    pub channel: Option<i64>,
    pub offer: Option<&'a str>,
    pub request: Option<&'a str>,
    pub counter_of: Option<i64>,
    pub created_at: i64,
    pub expires_at: i64,
}

/// Ouvre un brouillon, après avoir purgé les échus.
pub async fn insert(conn: &mut SqliteConnection, draft: &NewDraft<'_>) -> Result<i64, DbError> {
    sqlx::query!(
        "DELETE FROM pokemon_trade_drafts WHERE expires_at < ?",
        draft.created_at
    )
    .execute(&mut *conn)
    .await?;
    let id = sqlx::query_scalar!(
        "INSERT INTO pokemon_trade_drafts
           (from_user_id, to_user_id, channel_id, offer, request, counter_of, created_at, expires_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)
         RETURNING id",
        draft.from,
        draft.to,
        draft.channel,
        draft.offer,
        draft.request,
        draft.counter_of,
        draft.created_at,
        draft.expires_at
    )
    .fetch_one(conn)
    .await?;
    Ok(id)
}

/// Le brouillon encore vivant à `now_ms`.
pub async fn get(
    conn: &mut SqliteConnection,
    id: i64,
    now_ms: i64,
) -> Result<Option<Row>, DbError> {
    let row = sqlx::query!(
        "SELECT id, from_user_id, to_user_id, channel_id, offer, request, counter_of, expires_at
           FROM pokemon_trade_drafts WHERE id = ? AND expires_at >= ?",
        id,
        now_ms
    )
    .fetch_optional(conn)
    .await?;
    Ok(row.map(|row| Row {
        id: row.id,
        from: row.from_user_id,
        to: row.to_user_id,
        channel: row.channel_id,
        offer: row.offer,
        request: row.request,
        counter_of: row.counter_of,
        expires_at: row.expires_at,
    }))
}

/// Retient un côté (`give` : ce qu'on donne) ; `None` l'efface.
pub async fn set_side(
    conn: &mut SqliteConnection,
    id: i64,
    give: bool,
    side: Option<&str>,
) -> Result<(), DbError> {
    if give {
        sqlx::query!(
            "UPDATE pokemon_trade_drafts SET offer = ? WHERE id = ?",
            side,
            id
        )
        .execute(conn)
        .await?;
    } else {
        sqlx::query!(
            "UPDATE pokemon_trade_drafts SET request = ? WHERE id = ?",
            side,
            id
        )
        .execute(conn)
        .await?;
    }
    Ok(())
}

/// Change le destinataire (`None` : ouvert à tous).
pub async fn set_target(
    conn: &mut SqliteConnection,
    id: i64,
    to: Option<i64>,
) -> Result<(), DbError> {
    sqlx::query!(
        "UPDATE pokemon_trade_drafts SET to_user_id = ? WHERE id = ?",
        to,
        id
    )
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn delete(conn: &mut SqliteConnection, id: i64) -> Result<(), DbError> {
    sqlx::query!("DELETE FROM pokemon_trade_drafts WHERE id = ?", id)
        .execute(conn)
        .await?;
    Ok(())
}
