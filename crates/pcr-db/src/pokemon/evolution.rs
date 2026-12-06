//! L'évolution : l'individu qui change d'espèce en restant lui-même, ce qu'une espèce offre en
//! sacrifices, et le journal (`pokemon_evolutions`), écrit dans la transaction de l'évolution.

use sqlx::SqliteConnection;

use crate::DbError;

/// Change l'espèce de l'individu `id` de `user`, s'il est encore de l'espèce `from` : même numéro,
/// même ball, même fertilité, même verrou. `false` : il n'est plus là, ou a déjà évolué.
pub async fn transform(
    conn: &mut SqliteConnection,
    user: i64,
    id: i64,
    from: i64,
    to: i64,
    sex: Option<&str>,
    form: Option<&str>,
) -> Result<bool, DbError> {
    let done = sqlx::query!(
        "UPDATE pokemon_owned SET species_id = ?, sex = ?, form = ?
          WHERE id = ? AND user_id = ? AND species_id = ?",
        to,
        sex,
        form,
        id,
        user,
        from
    )
    .execute(conn)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Ce qu'un dresseur a d'une espèce : tous, les non verrouillés, et parmi eux les non shiny (qui
/// partent d'abord en sacrifice).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stock {
    pub total: i64,
    pub free: i64,
    pub free_normal: i64,
}

pub async fn stock(conn: &mut SqliteConnection, user: i64, species: i64) -> Result<Stock, DbError> {
    let row = sqlx::query!(
        r#"SELECT COUNT(*) AS "total!: i64",
                  COALESCE(SUM(locked = 0), 0) AS "free!: i64",
                  COALESCE(SUM(locked = 0 AND is_shiny = 0), 0) AS "free_normal!: i64"
             FROM pokemon_owned WHERE user_id = ? AND species_id = ?"#,
        user,
        species
    )
    .fetch_one(conn)
    .await?;
    Ok(Stock {
        total: row.total,
        free: row.free,
        free_normal: row.free_normal,
    })
}

/// Une évolution faite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Evolution {
    pub user: i64,
    pub from: i64,
    pub to: i64,
    pub shiny: bool,
    /// Les exemplaires de l'espèce sacrifiés (Métamorph non compris, comme en v1).
    pub duplicates: i64,
    pub points: i64,
    pub at: i64,
}

pub async fn record(conn: &mut SqliteConnection, evolution: Evolution) -> Result<(), DbError> {
    let shiny = i64::from(evolution.shiny);
    sqlx::query!(
        "INSERT INTO pokemon_evolutions
                (user_id, from_species_id, to_species_id, is_shiny, duplicates_spent, points_spent,
                 created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
        evolution.user,
        evolution.from,
        evolution.to,
        shiny,
        evolution.duplicates,
        evolution.points,
        evolution.at
    )
    .execute(conn)
    .await?;
    Ok(())
}
