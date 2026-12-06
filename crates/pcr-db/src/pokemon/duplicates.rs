//! Les doublons : les boîtes lues groupées par espèce, variante et verrou, de quoi compter ce qui peut
//! partir sans lire chaque individu.

use sqlx::SqliteConnection;

use crate::DbError;

/// Un groupe d'individus d'un dresseur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    pub user: i64,
    pub species: i64,
    pub shiny: bool,
    pub locked: bool,
    pub count: i64,
}

/// La boîte de `user`.
pub async fn of_user(conn: &mut SqliteConnection, user: i64) -> Result<Vec<Row>, DbError> {
    let rows = sqlx::query!(
        r#"SELECT user_id, species_id, is_shiny AS "shiny: bool", locked AS "locked: bool",
                  COUNT(*) AS "count!: i64"
             FROM pokemon_owned
            WHERE user_id = ?
            GROUP BY species_id, is_shiny, locked
            ORDER BY species_id"#,
        user
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| Row {
            user: row.user_id,
            species: row.species_id,
            shiny: row.shiny,
            locked: row.locked,
            count: row.count,
        })
        .collect())
}

/// Ces espèces, chez tous les dresseurs (qui a une espèce en double, et de quoi calculer sa réserve).
/// La liste passe en JSON : `query!` ne sait pas lier un `IN` variable.
pub async fn of_species(conn: &mut SqliteConnection, species: &[i64]) -> Result<Vec<Row>, DbError> {
    let ids = serde_json::to_string(species).unwrap_or_else(|_| "[]".to_owned());
    let rows = sqlx::query!(
        r#"SELECT user_id, species_id, is_shiny AS "shiny: bool", locked AS "locked: bool",
                  COUNT(*) AS "count!: i64"
             FROM pokemon_owned
            WHERE species_id IN (SELECT value FROM json_each(?))
            GROUP BY user_id, species_id, is_shiny, locked
            ORDER BY user_id, species_id"#,
        ids
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| Row {
            user: row.user_id,
            species: row.species_id,
            shiny: row.shiny,
            locked: row.locked,
            count: row.count,
        })
        .collect())
}

/// Toutes les boîtes, lues d'un coup : de quoi comparer un dresseur à tous les autres sans une
/// lecture par dresseur.
pub async fn all(conn: &mut SqliteConnection) -> Result<Vec<Row>, DbError> {
    let rows = sqlx::query!(
        r#"SELECT user_id, species_id, is_shiny AS "shiny: bool", locked AS "locked: bool",
                  COUNT(*) AS "count!: i64"
             FROM pokemon_owned
            GROUP BY user_id, species_id, is_shiny, locked
            ORDER BY user_id, species_id"#
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| Row {
            user: row.user_id,
            species: row.species_id,
            shiny: row.shiny,
            locked: row.locked,
            count: row.count,
        })
        .collect())
}
