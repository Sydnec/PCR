//! Les œufs (`pokemon_eggs`) : la ponte, qui rend ses deux parents stériles, le compteur de messages
//! et l'éclosion, revendiquée par un `UPDATE` gardé sur le statut (le message qui franchit le seuil
//! et le balayage peuvent arriver ensemble : un seul fait naître le bébé). L'index unique des œufs en
//! couvaison garantit un œuf à la fois par dresseur.

use sqlx::SqliteConnection;

use crate::DbError;

/// Un œuf, en couvaison ou éclos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Egg {
    pub id: i64,
    pub user: i64,
    pub species: i64,
    pub father_species: i64,
    pub mother_species: i64,
    /// Parents shiny, retenus à la ponte : ils peuvent partir avant l'éclosion.
    pub shiny_parents: i64,
    pub messages: i64,
    pub hatch_messages: i64,
    pub laid_at: i64,
    pub hatch_at: i64,
}

/// L'œuf que `user` couve.
pub async fn incubating(conn: &mut SqliteConnection, user: i64) -> Result<Option<Egg>, DbError> {
    Ok(sqlx::query_as!(
        Egg,
        r#"SELECT id, user_id AS user, species_id AS species, father_species_id AS father_species,
                  mother_species_id AS mother_species, shiny_parents, messages, hatch_messages,
                  laid_at, hatch_at
             FROM pokemon_eggs WHERE user_id = ? AND status = 'INCUBATING'"#,
        user
    )
    .fetch_optional(conn)
    .await?)
}

/// Combien d'œufs `user` a pondus depuis `since_ms` (le début du jour), éclos ou non.
pub async fn laid_since(
    conn: &mut SqliteConnection,
    user: i64,
    since_ms: i64,
) -> Result<i64, DbError> {
    Ok(sqlx::query_scalar!(
        r#"SELECT COUNT(*) AS "count!: i64" FROM pokemon_eggs WHERE user_id = ? AND laid_at >= ?"#,
        user,
        since_ms
    )
    .fetch_one(conn)
    .await?)
}

/// Un parent à revendiquer : un individu précis, ou le plus récent des fertiles d'un groupe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Breeder<'a> {
    pub species: i64,
    pub shiny: Option<bool>,
    /// `None` : sans sexe (Métamorph) quand `id` est absent.
    pub sex: Option<&'a str>,
    pub id: Option<i64>,
}

/// Rend un parent stérile, et c'est ce geste qui le revendique : deux pontes simultanées ne se
/// servent jamais du même. `sex IS ?` et non `=` : Métamorph n'a pas de sexe. Rend son numéro et
/// s'il est shiny.
pub async fn claim_parent(
    conn: &mut SqliteConnection,
    user: i64,
    breeder: Breeder<'_>,
) -> Result<Option<(i64, bool)>, DbError> {
    let shiny = breeder.shiny.map(i64::from);
    let row = sqlx::query!(
        r#"UPDATE pokemon_owned SET sterile = 1
            WHERE sterile = 0 AND id = (
                SELECT id FROM pokemon_owned
                 WHERE user_id = ?1 AND species_id = ?2 AND sterile = 0
                   AND (?3 IS NULL OR is_shiny = ?3)
                   AND (?5 IS NOT NULL OR sex IS ?4)
                   AND (?5 IS NULL OR id = ?5)
                 ORDER BY obtained_at DESC, id DESC LIMIT 1)
           RETURNING id AS "id!: i64", is_shiny"#,
        user,
        breeder.species,
        shiny,
        breeder.sex,
        breeder.id
    )
    .fetch_optional(conn)
    .await?;
    Ok(row.map(|row| (row.id, row.is_shiny == 1)))
}

/// Un œuf à pondre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewEgg {
    pub user: i64,
    pub species: i64,
    pub father: i64,
    pub mother: i64,
    pub father_species: i64,
    pub mother_species: i64,
    pub shiny_parents: i64,
    pub hatch_messages: i64,
    pub laid_at: i64,
    pub hatch_at: i64,
}

pub async fn insert(conn: &mut SqliteConnection, egg: NewEgg) -> Result<i64, DbError> {
    Ok(sqlx::query_scalar!(
        "INSERT INTO pokemon_eggs
                (user_id, species_id, father_id, mother_id, father_species_id, mother_species_id,
                 shiny_parents, hatch_messages, laid_at, hatch_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
        egg.user,
        egg.species,
        egg.father,
        egg.mother,
        egg.father_species,
        egg.mother_species,
        egg.shiny_parents,
        egg.hatch_messages,
        egg.laid_at,
        egg.hatch_at
    )
    .fetch_one(conn)
    .await?)
}

/// Un message de plus pour l'œuf de `user` ; rend son numéro s'il est mûr (seuil de messages ou
/// échéance passée). Une seule instruction, qui ne touche rien quand l'auteur ne couve pas.
pub async fn count_message(
    conn: &mut SqliteConnection,
    user: i64,
    now_ms: i64,
) -> Result<Option<i64>, DbError> {
    let row = sqlx::query!(
        "UPDATE pokemon_eggs SET messages = messages + 1
          WHERE user_id = ? AND status = 'INCUBATING'
          RETURNING id, messages, hatch_messages, hatch_at",
        user
    )
    .fetch_optional(conn)
    .await?;
    Ok(row
        .filter(|egg| egg.messages >= egg.hatch_messages || now_ms >= egg.hatch_at)
        .map(|egg| egg.id))
}

/// Les œufs dont l'échéance est passée.
pub async fn due(conn: &mut SqliteConnection, now_ms: i64) -> Result<Vec<i64>, DbError> {
    Ok(sqlx::query_scalar!(
        "SELECT id FROM pokemon_eggs WHERE status = 'INCUBATING' AND hatch_at <= ? ORDER BY id",
        now_ms
    )
    .fetch_all(conn)
    .await?)
}

/// Revendique l'éclosion de l'œuf `id` ; `None` : déjà éclos, ou inconnu.
pub async fn claim_hatch(
    conn: &mut SqliteConnection,
    id: i64,
    now_ms: i64,
) -> Result<Option<Egg>, DbError> {
    Ok(sqlx::query_as!(
        Egg,
        r#"UPDATE pokemon_eggs SET status = 'HATCHED', hatched_at = ?
            WHERE id = ? AND status = 'INCUBATING'
           RETURNING id AS "id!: i64", user_id AS user, species_id AS species,
                     father_species_id AS father_species, mother_species_id AS mother_species,
                     shiny_parents, messages, hatch_messages, laid_at, hatch_at"#,
        now_ms,
        id
    )
    .fetch_optional(conn)
    .await?)
}

/// L'œuf pointe vers le bébé qu'il a donné.
pub async fn set_pokemon(
    conn: &mut SqliteConnection,
    id: i64,
    pokemon: i64,
) -> Result<(), DbError> {
    sqlx::query!(
        "UPDATE pokemon_eggs SET pokemon_id = ? WHERE id = ?",
        pokemon,
        id
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Les parents fertiles d'une boîte, groupés par espèce, variante et sexe, avec leur nombre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FertileGroup {
    pub species: i64,
    pub shiny: bool,
    pub sex: Option<String>,
    pub count: i64,
}

pub async fn fertile_groups(
    conn: &mut SqliteConnection,
    user: i64,
) -> Result<Vec<FertileGroup>, DbError> {
    let rows = sqlx::query!(
        r#"SELECT species_id AS "species_id!: i64", is_shiny AS "is_shiny!: i64", sex,
                  COUNT(*) AS "count!: i64" FROM pokemon_owned
            WHERE user_id = ? AND sterile = 0
            GROUP BY species_id, is_shiny, sex
            ORDER BY species_id, is_shiny, MIN(obtained_at), MIN(id)"#,
        user
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| FertileGroup {
            species: row.species_id,
            shiny: row.is_shiny == 1,
            sex: row.sex,
            count: row.count,
        })
        .collect())
}
