//! Les parcs (`pokemon_safari_parks`) et la pause des apparitions qu'un parc public pose.

use sqlx::SqliteConnection;

use crate::DbError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Park {
    pub id: i64,
    pub open: bool,
    pub opened_at: i64,
    pub expires_at: i64,
    pub opened_by: Option<i64>,
    /// Un parc offert à un seul dresseur.
    pub reserved_for: Option<i64>,
    pub entries: i64,
    pub closed_at: Option<i64>,
}

macro_rules! park_from {
    ($row:expr) => {{
        let row = $row;
        Park {
            id: row.id,
            open: row.status == "OPEN",
            opened_at: row.opened_at,
            expires_at: row.expires_at,
            opened_by: row.opened_by,
            reserved_for: row.reserved_for,
            entries: row.entries,
            closed_at: row.closed_at,
        }
    }};
}

pub async fn park(conn: &mut SqliteConnection, id: i64) -> Result<Option<Park>, DbError> {
    let row = sqlx::query!("SELECT * FROM pokemon_safari_parks WHERE id = ?", id)
        .fetch_optional(conn)
        .await?;
    Ok(row.map(|row| park_from!(row)))
}

/// Un parc ouvert où `user` peut encore entrer gratuitement : un parc qui lui est réservé d'abord
/// (un cadeau nominatif ne doit pas expirer au profit de l'événement public), sinon le public.
pub async fn free_park_for(
    conn: &mut SqliteConnection,
    user: i64,
    now_ms: i64,
) -> Result<Option<Park>, DbError> {
    let row = sqlx::query!(
        "SELECT * FROM pokemon_safari_parks AS park
          WHERE park.status = 'OPEN' AND park.expires_at > ?
            AND (park.reserved_for IS NULL OR park.reserved_for = ?)
            AND NOT EXISTS (SELECT 1 FROM pokemon_safari_sessions
                             WHERE park_id = park.id AND user_id = ?)
          ORDER BY park.reserved_for IS NULL, park.id DESC
          LIMIT 1",
        now_ms,
        user,
        user
    )
    .fetch_optional(conn)
    .await?;
    Ok(row.map(|row| park_from!(row)))
}

/// Un parc à ouvrir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewPark {
    pub opened_at: i64,
    pub expires_at: i64,
    pub opened_by: Option<i64>,
    pub reserved_for: Option<i64>,
    /// Le dernier parc public doit avoir ouvert au plus tard à cet instant.
    pub opens_after: i64,
}

/// Revendique l'ouverture d'un parc, en une instruction : jamais deux parcs publics, et un délai
/// entre deux. Un parc réservé échappe aux deux : il ne concurrence pas l'événement public. `None`
/// si la revendication est refusée.
pub async fn claim(conn: &mut SqliteConnection, park: &NewPark) -> Result<Option<i64>, DbError> {
    Ok(sqlx::query_scalar!(
        "INSERT INTO pokemon_safari_parks (status, opened_at, expires_at, opened_by, reserved_for)
         SELECT 'OPEN', ?1, ?2, ?3, ?4
          WHERE ?4 IS NOT NULL
             OR (NOT EXISTS (SELECT 1 FROM pokemon_safari_parks
                              WHERE status = 'OPEN' AND reserved_for IS NULL)
                 AND COALESCE((SELECT MAX(opened_at) FROM pokemon_safari_parks
                                WHERE reserved_for IS NULL), 0) <= ?5)
         RETURNING id",
        park.opened_at,
        park.expires_at,
        park.opened_by,
        park.reserved_for,
        park.opens_after
    )
    .fetch_optional(conn)
    .await?)
}

/// Ferme les parcs échus ; rend ceux que cet appel a fermés.
pub async fn close_expired(conn: &mut SqliteConnection, now_ms: i64) -> Result<Vec<i64>, DbError> {
    Ok(sqlx::query_scalar!(
        "UPDATE pokemon_safari_parks SET status = 'CLOSED', closed_at = ?1
          WHERE status = 'OPEN' AND expires_at <= ?1
         RETURNING id",
        now_ms
    )
    .fetch_all(conn)
    .await?)
}

pub async fn count_entry(conn: &mut SqliteConnection, park: i64) -> Result<(), DbError> {
    sqlx::query!(
        "UPDATE pokemon_safari_parks SET entries = entries + 1 WHERE id = ?",
        park
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Suspend les apparitions jusqu'à `until`, sans jamais raccourcir une pause déjà en cours.
pub async fn pause_spawns(conn: &mut SqliteConnection, until: i64) -> Result<(), DbError> {
    sqlx::query!(
        "UPDATE pokemon_state SET spawn_paused_until = MAX(spawn_paused_until, ?) WHERE id = 1",
        until
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Rend le salon aux apparitions, même si un parc précédent l'avait gelé.
pub async fn resume_spawns(conn: &mut SqliteConnection) -> Result<(), DbError> {
    sqlx::query!("UPDATE pokemon_state SET spawn_paused_until = 0 WHERE id = 1")
        .execute(conn)
        .await?;
    Ok(())
}
