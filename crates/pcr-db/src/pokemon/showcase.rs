//! La vitrine (`pokemon_owned.showcase_pos`) et ses envois dans un salon
//! (`pokemon_showcase_shares`). Chaque écriture est gardée dans son `WHERE` : le Pokémon est bien au
//! dresseur, et la vitrine a la place ; un refus se lit ensuite, pour dire ce qui a manqué.

use sqlx::SqliteConnection;

use super::pc::Individual;
use crate::DbError;

/// Les Pokémon exposés par `user`, dans l'ordre de sa vitrine. Un échange ou une ancienne
/// compensation a pu en laisser un de plus que les places : seuls les `slots` premiers comptent.
pub async fn list(
    conn: &mut SqliteConnection,
    user: i64,
    slots: i64,
) -> Result<Vec<Individual>, DbError> {
    let rows = sqlx::query!(
        r#"SELECT id, user_id, species_id, is_shiny, sex, form, ball, origin, sterile, locked,
                  obtained_at, nickname, showcase_pos IS NOT NULL AS "showcase!: bool"
             FROM pokemon_owned
            WHERE user_id = ? AND showcase_pos IS NOT NULL
            ORDER BY showcase_pos, id
            LIMIT ?"#,
        user,
        slots
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| Individual {
            id: row.id,
            user: row.user_id,
            species: row.species_id,
            shiny: row.is_shiny == 1,
            sex: row.sex,
            form: row.form,
            ball: row.ball,
            origin: row.origin,
            sterile: row.sterile == 1,
            locked: row.locked == 1,
            obtained_at: row.obtained_at,
            nickname: row.nickname,
            showcase: row.showcase,
        })
        .collect())
}

/// Combien chaque dresseur expose (au plus `slots`), les vitrines les plus garnies d'abord.
pub async fn counts(conn: &mut SqliteConnection, slots: i64) -> Result<Vec<(i64, i64)>, DbError> {
    let rows = sqlx::query!(
        r#"SELECT user_id, MIN(COUNT(*), ?) AS "count!: i64" FROM pokemon_owned
            WHERE showcase_pos IS NOT NULL
            GROUP BY user_id
            ORDER BY 2 DESC, user_id"#,
        slots
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| (row.user_id, row.count))
        .collect())
}

/// Expose un Pokémon au bout de la vitrine : il est à `user`, pas déjà exposé, et il reste une place.
/// `false` : l'une des trois conditions a manqué (`Refused` la dit).
pub async fn add(
    conn: &mut SqliteConnection,
    user: i64,
    id: i64,
    slots: i64,
) -> Result<bool, DbError> {
    let done = sqlx::query!(
        "UPDATE pokemon_owned
            SET showcase_pos = COALESCE(
              (SELECT MAX(showcase_pos) FROM pokemon_owned WHERE user_id = ?1), 0) + 1
          WHERE id = ?2 AND user_id = ?1 AND showcase_pos IS NULL
            AND (SELECT COUNT(*) FROM pokemon_owned
                  WHERE user_id = ?1 AND showcase_pos IS NOT NULL) < ?3",
        user,
        id,
        slots
    )
    .execute(conn)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Pourquoi un ajout n'est pas passé.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    NotMine,
    Already,
    /// La vitrine est pleine : combien elle expose.
    Full(i64),
}

/// Lit pourquoi `add` a refusé.
pub async fn refused(conn: &mut SqliteConnection, user: i64, id: i64) -> Result<Refused, DbError> {
    let row = sqlx::query!(
        r#"SELECT
             (SELECT COUNT(*) FROM pokemon_owned WHERE id = ?2 AND user_id = ?1) AS "mine!: i64",
             (SELECT COUNT(*) FROM pokemon_owned
               WHERE id = ?2 AND user_id = ?1 AND showcase_pos IS NOT NULL) AS "shown_here!: i64",
             (SELECT COUNT(*) FROM pokemon_owned
               WHERE user_id = ?1 AND showcase_pos IS NOT NULL) AS "shown!: i64""#,
        user,
        id
    )
    .fetch_one(conn)
    .await?;
    Ok(if row.mine == 0 {
        Refused::NotMine
    } else if row.shown_here > 0 {
        Refused::Already
    } else {
        Refused::Full(row.shown)
    })
}

/// Retire un Pokémon de la vitrine ; `false` : il n'y était pas.
pub async fn remove(conn: &mut SqliteConnection, user: i64, id: i64) -> Result<bool, DbError> {
    let done = sqlx::query!(
        "UPDATE pokemon_owned SET showcase_pos = NULL
          WHERE id = ? AND user_id = ? AND showcase_pos IS NOT NULL",
        id,
        user
    )
    .execute(conn)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Range la vitrine dans l'ordre donné (des identifiants). Seuls les Pokémon encore exposés et encore
/// à lui bougent : un ordre venu d'une page périmée n'expose rien de plus. Rend combien ont bougé.
pub async fn order(conn: &mut SqliteConnection, user: i64, ids: &[i64]) -> Result<u64, DbError> {
    let ids = serde_json::to_string(ids).unwrap_or_else(|_| "[]".to_owned());
    let done = sqlx::query!(
        "UPDATE pokemon_owned
            SET showcase_pos = (SELECT MIN(key) + 1 FROM json_each(?2) WHERE value = pokemon_owned.id)
          WHERE user_id = ?1 AND showcase_pos IS NOT NULL
            AND id IN (SELECT value FROM json_each(?2))",
        user,
        ids
    )
    .execute(conn)
    .await?;
    Ok(done.rows_affected())
}

/// Revendique l'envoi de la vitrine dans un salon : un par dresseur toutes les `cooldown_ms`.
/// `Err(dernier)` : un envoi a eu lieu à `dernier`, trop récent.
pub async fn claim_share(
    conn: &mut SqliteConnection,
    user: i64,
    now_ms: i64,
    cooldown_ms: i64,
) -> Result<Result<(), i64>, DbError> {
    let since = now_ms - cooldown_ms;
    let done = sqlx::query!(
        "INSERT INTO pokemon_showcase_shares (user_id, shared_at) VALUES (?1, ?2)
         ON CONFLICT (user_id) DO UPDATE SET shared_at = excluded.shared_at
          WHERE shared_at <= ?3",
        user,
        now_ms,
        since
    )
    .execute(&mut *conn)
    .await?;
    if done.rows_affected() == 1 {
        return Ok(Ok(()));
    }
    let last = sqlx::query_scalar!(
        "SELECT shared_at FROM pokemon_showcase_shares WHERE user_id = ?",
        user
    )
    .fetch_optional(conn)
    .await?
    .unwrap_or(now_ms);
    Ok(Err(last))
}

/// Rend un envoi qui n'a pas pu partir : le dresseur peut réessayer tout de suite. Gardé sur l'heure
/// revendiquée, pour ne pas effacer un envoi plus récent.
pub async fn release_share(
    conn: &mut SqliteConnection,
    user: i64,
    shared_ms: i64,
) -> Result<(), DbError> {
    sqlx::query!(
        "UPDATE pokemon_showcase_shares SET shared_at = 0 WHERE user_id = ? AND shared_at = ?",
        user,
        shared_ms
    )
    .execute(conn)
    .await?;
    Ok(())
}
