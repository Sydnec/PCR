//! La boîte des dresseurs, individu par individu (`pokemon_owned`) : ce que la boîte et la fiche d'un
//! Pokémon en lisent, son verrou et son surnom.

use sqlx::SqliteConnection;

use crate::DbError;

/// Un Pokémon d'une boîte, avec ce qui le distingue des autres de son espèce.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)] // Quatre colonnes indépendantes de `pokemon_owned`.
pub struct Individual {
    pub id: i64,
    pub user: i64,
    pub species: i64,
    pub shiny: bool,
    /// `M`, `F`.
    pub sex: Option<String>,
    pub form: Option<String>,
    pub ball: Option<String>,
    pub origin: String,
    /// A déjà pondu.
    pub sterile: bool,
    pub locked: bool,
    pub obtained_at: i64,
    pub nickname: Option<String>,
    pub showcase: bool,
}

/// Combien `user` a de Pokémon (de l'espèce `species`, si elle est donnée).
pub async fn count(
    conn: &mut SqliteConnection,
    user: i64,
    species: Option<i64>,
) -> Result<i64, DbError> {
    Ok(sqlx::query_scalar!(
        r#"SELECT COUNT(*) AS "count!: i64" FROM pokemon_owned
            WHERE user_id = ?1 AND (?2 IS NULL OR species_id = ?2)"#,
        user,
        species
    )
    .fetch_one(conn)
    .await?)
}

/// Une page de la boîte de `user` (de l'espèce `species`, si elle est donnée) : les plus récents
/// d'abord, l'identifiant départageant deux arrivées à la même milliseconde.
pub async fn page(
    conn: &mut SqliteConnection,
    user: i64,
    species: Option<i64>,
    offset: i64,
    limit: i64,
) -> Result<Vec<Individual>, DbError> {
    let rows = sqlx::query!(
        r#"SELECT id, user_id, species_id, is_shiny, sex, form, ball, origin, sterile, locked,
                  obtained_at, nickname, showcase_pos IS NOT NULL AS "showcase!: bool"
             FROM pokemon_owned
            WHERE user_id = ?1 AND (?2 IS NULL OR species_id = ?2)
            ORDER BY obtained_at DESC, id DESC
            LIMIT ?4 OFFSET ?3"#,
        user,
        species,
        offset,
        limit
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

/// Un Pokémon, quel que soit son dresseur.
pub async fn get(conn: &mut SqliteConnection, id: i64) -> Result<Option<Individual>, DbError> {
    let row = sqlx::query!(
        r#"SELECT id, user_id, species_id, is_shiny, sex, form, ball, origin, sterile, locked,
                  obtained_at, nickname, showcase_pos IS NOT NULL AS "showcase!: bool"
             FROM pokemon_owned WHERE id = ?"#,
        id
    )
    .fetch_optional(conn)
    .await?;
    Ok(row.map(|row| Individual {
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
    }))
}

/// Verrouille un Pokémon ouvert, ouvre un verrouillé ; `None` : il n'est pas (ou plus) à `user`.
/// Une seule instruction : deux clics simultanés basculent deux fois, sans jamais se perdre.
pub async fn toggle_lock(
    conn: &mut SqliteConnection,
    user: i64,
    id: i64,
) -> Result<Option<bool>, DbError> {
    Ok(sqlx::query_scalar!(
        "UPDATE pokemon_owned SET locked = 1 - locked WHERE id = ? AND user_id = ? RETURNING locked",
        id,
        user
    )
    .fetch_optional(conn)
    .await?
    .map(|locked| locked == 1))
}

/// Pose (ou retire, `None`) le surnom d'un Pokémon de `user` ; `false` : il n'est pas à lui.
pub async fn set_nickname(
    conn: &mut SqliteConnection,
    user: i64,
    id: i64,
    nickname: Option<&str>,
) -> Result<bool, DbError> {
    let done = sqlx::query!(
        "UPDATE pokemon_owned SET nickname = ? WHERE id = ? AND user_id = ?",
        nickname,
        id,
        user
    )
    .execute(conn)
    .await?;
    Ok(done.rows_affected() == 1)
}
