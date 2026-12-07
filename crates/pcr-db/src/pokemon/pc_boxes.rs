//! Le rangement de la boîte PC du site : la place de chaque individu (`pokemon_owned.pc_pos`) et les
//! réglages des boîtes (`pokemon_pc_boxes` : nom à elle, archivage). Une boîte sans ligne garde son
//! nom par défaut et n'est pas archivée.

use std::collections::BTreeMap;

use sqlx::SqliteConnection;

use crate::DbError;

/// Ce que la disposition lit d'un individu : son identifiant, sa place, son arrivée, son espèce et
/// s'il est shiny (pour le rangement par numéro).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotRow {
    pub id: i64,
    pub pc_pos: Option<i64>,
    pub obtained_at: i64,
    pub species: i64,
    pub shiny: bool,
}

pub async fn slots(conn: &mut SqliteConnection, user: i64) -> Result<Vec<SlotRow>, DbError> {
    let rows = sqlx::query!(
        "SELECT id, pc_pos, obtained_at, species_id, is_shiny FROM pokemon_owned WHERE user_id = ?",
        user
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| SlotRow {
            id: row.id,
            pc_pos: row.pc_pos,
            obtained_at: row.obtained_at,
            species: row.species_id,
            shiny: row.is_shiny == 1,
        })
        .collect())
}

/// Place les individus de `user` (`id`, case). Dans la transaction de l'appelant : un rangement
/// tient tout entier ou pas du tout.
pub async fn place(
    conn: &mut SqliteConnection,
    user: i64,
    moves: &[(i64, i64)],
) -> Result<(), DbError> {
    for (id, pos) in moves {
        sqlx::query!(
            "UPDATE pokemon_owned SET pc_pos = ? WHERE id = ? AND user_id = ?",
            pos,
            id,
            user
        )
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

/// Les réglages des boîtes de `user` : (nom à elle, archivée) par numéro de boîte.
pub async fn settings(
    conn: &mut SqliteConnection,
    user: i64,
) -> Result<BTreeMap<i64, (Option<String>, bool)>, DbError> {
    let rows = sqlx::query!(
        "SELECT box AS b, name, archived FROM pokemon_pc_boxes WHERE user_id = ?",
        user
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| (row.b, (row.name, row.archived == 1)))
        .collect())
}

/// Écrit les réglages de la boîte `b` ; une boîte sans nom ni archivage perd sa ligne.
pub async fn set(
    conn: &mut SqliteConnection,
    user: i64,
    b: i64,
    name: Option<&str>,
    archived: bool,
) -> Result<(), DbError> {
    if name.is_none() && !archived {
        sqlx::query!(
            "DELETE FROM pokemon_pc_boxes WHERE user_id = ? AND box = ?",
            user,
            b
        )
        .execute(conn)
        .await?;
        return Ok(());
    }
    let archived = i64::from(archived);
    sqlx::query!(
        "INSERT INTO pokemon_pc_boxes (user_id, box, name, archived) VALUES (?, ?, ?, ?)
         ON CONFLICT (user_id, box) DO UPDATE SET name = excluded.name, archived = excluded.archived",
        user,
        b,
        name,
        archived
    )
    .execute(conn)
    .await?;
    Ok(())
}
