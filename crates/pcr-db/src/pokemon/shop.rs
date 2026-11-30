//! La boutique des balls spéciales : le quota d'achat du jour (`pokemon_shop_daily`), les balls
//! livrées (`pokemon_ball_units`, datées : elles ne servent qu'aux apparitions d'après) et le journal
//! des achats (`pokemon_shop_purchases`) que lit le bilan de saison.

use sqlx::SqliteConnection;

use crate::DbError;

/// Ce que `user` a acheté de chaque ball le jour `day`.
pub async fn daily(
    conn: &mut SqliteConnection,
    user: i64,
    day: &str,
) -> Result<Vec<(String, i64)>, DbError> {
    let rows = sqlx::query!(
        "SELECT ball, bought FROM pokemon_shop_daily WHERE user_id = ? AND day = ? ORDER BY ball",
        user,
        day
    )
    .fetch_all(conn)
    .await?;
    Ok(rows.into_iter().map(|row| (row.ball, row.bought)).collect())
}

/// Réserve `quantity` achats du jour, d'un seul geste : la garde tient le quota (`limit`) même sous
/// deux achats simultanés. `false` : le quota ne le permet pas.
pub async fn claim_daily(
    conn: &mut SqliteConnection,
    user: i64,
    ball: &str,
    day: &str,
    quantity: i64,
    limit: i64,
) -> Result<bool, DbError> {
    let done = sqlx::query!(
        "INSERT INTO pokemon_shop_daily (user_id, ball, day, bought)
         SELECT ?1, ?2, ?3, ?4 WHERE ?4 <= ?5
         ON CONFLICT (user_id, ball, day) DO UPDATE SET bought = bought + excluded.bought
         WHERE pokemon_shop_daily.bought + excluded.bought <= ?5",
        user,
        ball,
        day,
        quantity,
        limit
    )
    .execute(conn)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Livre `quantity` balls achetées à `now_ms`.
pub async fn deliver(
    conn: &mut SqliteConnection,
    user: i64,
    ball: &str,
    quantity: i64,
    now_ms: i64,
) -> Result<(), DbError> {
    for _ in 0..quantity {
        sqlx::query!(
            "INSERT INTO pokemon_ball_units (user_id, ball, bought_at) VALUES (?, ?, ?)",
            user,
            ball,
            now_ms
        )
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

/// Note l'achat conclu, au prix payé.
pub async fn record(
    conn: &mut SqliteConnection,
    user: i64,
    ball: &str,
    quantity: i64,
    cost: i64,
    now_ms: i64,
) -> Result<(), DbError> {
    sqlx::query!(
        "INSERT INTO pokemon_shop_purchases (user_id, ball, quantity, cost, bought_at)
         VALUES (?, ?, ?, ?, ?)",
        user,
        ball,
        quantity,
        cost,
        now_ms
    )
    .execute(conn)
    .await?;
    Ok(())
}
