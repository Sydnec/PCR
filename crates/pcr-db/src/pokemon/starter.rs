//! Les starters de génération (`pokemon_starters`) et les paliers déjà donnés
//! (`pokemon_starter_rewards`). Chaque ligne est une revendication : `INSERT OR IGNORE` ne passe
//! qu'une fois, et le don qui la suit tient dans la même transaction (jamais donné deux fois, ni
//! perdu).

use sqlx::SqliteConnection;

use crate::DbError;

/// Un starter choisi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chosen {
    pub user: i64,
    pub generation: i64,
    pub species: i64,
}

/// Revendique le choix de `user` pour `generation`. `false` : il avait déjà choisi, rien n'est écrit.
pub async fn claim(
    conn: &mut SqliteConnection,
    user: i64,
    generation: i64,
    species: i64,
    now_ms: i64,
) -> Result<bool, DbError> {
    let done = sqlx::query!(
        "INSERT OR IGNORE INTO pokemon_starters (user_id, generation, species_id, chosen_at)
         VALUES (?, ?, ?, ?)",
        user,
        generation,
        species,
        now_ms
    )
    .execute(conn)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Les starters de `user`, génération par génération.
pub async fn of(conn: &mut SqliteConnection, user: i64) -> Result<Vec<Chosen>, DbError> {
    let rows = sqlx::query!(
        "SELECT user_id, generation, species_id FROM pokemon_starters
          WHERE user_id = ? ORDER BY generation",
        user
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| Chosen {
            user: row.user_id,
            generation: row.generation,
            species: row.species_id,
        })
        .collect())
}

/// Tous les starters choisis : le rattrapage du démarrage les repasse un à un.
pub async fn all(conn: &mut SqliteConnection) -> Result<Vec<Chosen>, DbError> {
    let rows = sqlx::query!(
        "SELECT user_id, generation, species_id FROM pokemon_starters ORDER BY user_id, generation"
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| Chosen {
            user: row.user_id,
            generation: row.generation,
            species: row.species_id,
        })
        .collect())
}

/// Les paliers (pourcentages) déjà donnés à `user` pour `generation`.
pub async fn given(
    conn: &mut SqliteConnection,
    user: i64,
    generation: i64,
) -> Result<Vec<i64>, DbError> {
    Ok(sqlx::query_scalar!(
        "SELECT percent FROM pokemon_starter_rewards
          WHERE user_id = ? AND generation = ? ORDER BY percent",
        user,
        generation
    )
    .fetch_all(conn)
    .await?)
}

/// Revendique un palier. `false` : il était déjà donné.
pub async fn claim_tier(
    conn: &mut SqliteConnection,
    user: i64,
    generation: i64,
    percent: i64,
    now_ms: i64,
) -> Result<bool, DbError> {
    let done = sqlx::query!(
        "INSERT OR IGNORE INTO pokemon_starter_rewards (user_id, generation, percent, given_at)
         VALUES (?, ?, ?, ?)",
        user,
        generation,
        percent,
        now_ms
    )
    .execute(conn)
    .await?;
    Ok(done.rows_affected() == 1)
}
