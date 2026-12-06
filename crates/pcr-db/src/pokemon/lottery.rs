//! La loterie (`pokemon_lottery`, `pokemon_lottery_draws`) : la revendication du tirage du jour, gardée
//! sur la journée déjà jouée, et le journal daté des tirages que lit le bilan de saison.

use sqlx::SqliteConnection;

use crate::DbError;

/// Le dernier jour joué par `user` (`None` : jamais).
pub async fn last_day(conn: &mut SqliteConnection, user: i64) -> Result<Option<String>, DbError> {
    Ok(sqlx::query_scalar!(
        "SELECT last_day FROM pokemon_lottery WHERE user_id = ?",
        user
    )
    .fetch_optional(conn)
    .await?
    .flatten())
}

/// Revendique le tirage du jour `day` : `false` s'il est déjà joué. La garde porte sur la journée,
/// et rien d'autre ne tient la règle du « une fois par jour » : deux clics simultanés n'en obtiennent
/// qu'un.
pub async fn claim(
    conn: &mut SqliteConnection,
    user: i64,
    day: &str,
    now_ms: i64,
) -> Result<bool, DbError> {
    let done = sqlx::query!(
        "INSERT INTO pokemon_lottery (user_id, last_day, last_draw_at, draws) VALUES (?, ?, ?, 1)
         ON CONFLICT (user_id) DO UPDATE SET
             last_day = excluded.last_day,
             last_draw_at = excluded.last_draw_at,
             draws = draws + 1
         WHERE pokemon_lottery.last_day IS NOT excluded.last_day",
        user,
        day,
        now_ms
    )
    .execute(conn)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Note le tirage au journal, et le gain au compteur du dresseur.
pub async fn record(
    conn: &mut SqliteConnection,
    user: i64,
    won: bool,
    now_ms: i64,
) -> Result<(), DbError> {
    let won = i64::from(won);
    sqlx::query!(
        "INSERT INTO pokemon_lottery_draws (user_id, won, drawn_at) VALUES (?, ?, ?)",
        user,
        won,
        now_ms
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        "UPDATE pokemon_lottery SET wins = wins + ? WHERE user_id = ?",
        won,
        user
    )
    .execute(conn)
    .await?;
    Ok(())
}
