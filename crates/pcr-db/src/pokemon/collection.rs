//! La collection des dresseurs (`pokemon_owned`) : ce qu'une fiche, un Pokédex ou son classement en
//! lit, et la naissance d'un individu dans une boîte.

use sqlx::SqliteConnection;

use crate::DbError;

/// Les exemplaires d'une espèce : normaux et shiny.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Owned {
    pub normal: i64,
    pub shiny: i64,
}

/// Les exemplaires que `user` possède de chacune de ces espèces (celles qu'il n'a pas manquent).
/// La liste passe en JSON : `query!` ne sait pas lier un `IN` variable.
pub async fn owned(
    conn: &mut SqliteConnection,
    user: i64,
    species: &[i64],
) -> Result<Vec<(i64, Owned)>, DbError> {
    let ids = serde_json::to_string(species).unwrap_or_else(|_| "[]".to_owned());
    let rows = sqlx::query!(
        r#"SELECT species_id,
                  SUM(is_shiny = 0) AS "normal!: i64",
                  SUM(is_shiny = 1) AS "shiny!: i64"
             FROM pokemon_owned
            WHERE user_id = ? AND species_id IN (SELECT value FROM json_each(?))
            GROUP BY species_id
            ORDER BY species_id"#,
        user,
        ids
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| {
            (
                row.species_id,
                Owned {
                    normal: row.normal,
                    shiny: row.shiny,
                },
            )
        })
        .collect())
}

/// Les sexes (`M`, `F`) que `user` a d'une espèce, shiny ou non.
pub async fn sexes(
    conn: &mut SqliteConnection,
    user: i64,
    species: i64,
) -> Result<Vec<String>, DbError> {
    Ok(sqlx::query_scalar!(
        r#"SELECT DISTINCT sex AS "sex!: String" FROM pokemon_owned
            WHERE user_id = ? AND species_id = ? AND sex IS NOT NULL ORDER BY sex"#,
        user,
        species
    )
    .fetch_all(conn)
    .await?)
}

/// Les formes (lettres de Zarbi) que `user` a d'une espèce, shiny ou non.
pub async fn forms(
    conn: &mut SqliteConnection,
    user: i64,
    species: i64,
) -> Result<Vec<String>, DbError> {
    Ok(sqlx::query_scalar!(
        r#"SELECT DISTINCT form AS "form!: String" FROM pokemon_owned
            WHERE user_id = ? AND species_id = ? AND form IS NOT NULL ORDER BY form"#,
        user,
        species
    )
    .fetch_all(conn)
    .await?)
}

/// Un individu qui rejoint une boîte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewOwned<'a> {
    pub user: i64,
    pub species: i64,
    pub shiny: bool,
    pub sex: Option<&'a str>,
    pub form: Option<&'a str>,
    /// La ball de capture, gardée pour de bon.
    pub ball: Option<&'a str>,
    pub origin: &'a str,
    pub locked: bool,
    pub obtained_at: i64,
}

/// Un individu entre en boîte. Une capture (salon, pêche, parc) s'écrit aussi à son journal, avant
/// l'individu : il dit si l'espèce manquait au dresseur.
pub async fn insert(conn: &mut SqliteConnection, owned: &NewOwned<'_>) -> Result<i64, DbError> {
    let shiny = i64::from(owned.shiny);
    if matches!(owned.origin, "capture" | "safari") {
        sqlx::query!(
            "INSERT INTO pokemon_captures (user_id, species_id, is_shiny, is_new, origin, caught_at)
             VALUES (?1, ?2, ?3,
                     NOT EXISTS (SELECT 1 FROM pokemon_owned WHERE user_id = ?1 AND species_id = ?2),
                     ?4, ?5)",
            owned.user,
            owned.species,
            shiny,
            owned.origin,
            owned.obtained_at
        )
        .execute(&mut *conn)
        .await?;
    }
    let locked = i64::from(owned.locked);
    Ok(sqlx::query_scalar!(
        "INSERT INTO pokemon_owned
                (user_id, species_id, is_shiny, sex, form, ball, origin, locked, obtained_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
        owned.user,
        owned.species,
        shiny,
        owned.sex,
        owned.form,
        owned.ball,
        owned.origin,
        locked,
        owned.obtained_at
    )
    .fetch_one(conn)
    .await?)
}

/// Les espèces que `user` possède, au moins un exemplaire chacune.
pub async fn species(conn: &mut SqliteConnection, user: i64) -> Result<Vec<i64>, DbError> {
    Ok(sqlx::query_scalar!(
        "SELECT DISTINCT species_id FROM pokemon_owned WHERE user_id = ? ORDER BY species_id",
        user
    )
    .fetch_all(conn)
    .await?)
}

/// Les dresseurs qui ont au moins un Pokémon (le rattrapage du Charme Chroma les parcourt).
pub async fn trainers(conn: &mut SqliteConnection) -> Result<Vec<i64>, DbError> {
    Ok(
        sqlx::query_scalar!("SELECT DISTINCT user_id FROM pokemon_owned ORDER BY user_id")
            .fetch_all(conn)
            .await?,
    )
}

/// Un dresseur au classement du Pokédex.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ranked {
    pub user: i64,
    /// Espèces distinctes, shiny ou non.
    pub species: i64,
    /// Espèces dont il a au moins un shiny.
    pub shinies: i64,
    /// Pokémon, tous exemplaires comptés.
    pub total: i64,
}

/// Les `limit` dresseurs qui ont le plus d'espèces distinctes parmi `species` (le Pokédex ouvert :
/// une espèce d'une génération refermée ne classe personne), puis le plus de shiny, puis le plus de
/// Pokémon. L'identifiant départage le reste : un classement ne change pas d'un affichage à l'autre.
pub async fn leaderboard(
    conn: &mut SqliteConnection,
    species: &[i64],
    limit: i64,
) -> Result<Vec<Ranked>, DbError> {
    let ids = serde_json::to_string(species).unwrap_or_else(|_| "[]".to_owned());
    let rows = sqlx::query!(
        r#"SELECT user_id,
                  COUNT(DISTINCT species_id) AS "species!: i64",
                  COUNT(DISTINCT CASE WHEN is_shiny = 1 THEN species_id END) AS "shinies!: i64",
                  COUNT(*) AS "total!: i64"
             FROM pokemon_owned
            WHERE species_id IN (SELECT value FROM json_each(?))
            GROUP BY user_id
            ORDER BY 2 DESC, 3 DESC, 4 DESC, user_id
            LIMIT ?"#,
        ids,
        limit
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| Ranked {
            user: row.user_id,
            species: row.species,
            shinies: row.shinies,
            total: row.total,
        })
        .collect())
}

/// Les exemplaires d'une forme (une lettre de Zarbi).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormCount {
    pub form: String,
    pub total: i64,
    pub shiny: i64,
}

/// Les formes que `user` a d'une espèce, avec leur nombre et leurs shiny.
pub async fn form_counts(
    conn: &mut SqliteConnection,
    user: i64,
    species: i64,
) -> Result<Vec<FormCount>, DbError> {
    let rows = sqlx::query!(
        r#"SELECT form AS "form!: String",
                  COUNT(*) AS "total!: i64",
                  SUM(is_shiny = 1) AS "shiny!: i64"
             FROM pokemon_owned
            WHERE user_id = ? AND species_id = ? AND form IS NOT NULL
            GROUP BY form
            ORDER BY form"#,
        user,
        species
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| FormCount {
            form: row.form,
            total: row.total,
            shiny: row.shiny,
        })
        .collect())
}

/// Une entrée du Pokédex d'un dresseur, normale ou shiny.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DexEntry {
    pub species: i64,
    pub shiny: bool,
    pub count: i64,
    pub first_caught_at: i64,
}

/// Le Pokédex de `user` : chaque espèce qu'il possède, normale et shiny à part.
pub async fn entries(conn: &mut SqliteConnection, user: i64) -> Result<Vec<DexEntry>, DbError> {
    let rows = sqlx::query!(
        r#"SELECT species_id AS "species_id!: i64", is_shiny AS "is_shiny!: i64", COUNT(*) AS "count!: i64",
                  MIN(obtained_at) AS "first_caught_at!: i64"
             FROM pokemon_owned
            WHERE user_id = ?
            GROUP BY species_id, is_shiny
            ORDER BY species_id, is_shiny"#,
        user
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| DexEntry {
            species: row.species_id,
            shiny: row.is_shiny == 1,
            count: row.count,
            first_caught_at: row.first_caught_at,
        })
        .collect())
}
