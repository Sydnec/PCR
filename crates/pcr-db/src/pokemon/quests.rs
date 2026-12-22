//! Les quêtes (`pokemon_quests`, tirées une fois par période), les récompenses réclamées
//! (`pokemon_quest_claims`) et ce qu'un dresseur a fait pendant une période, lu dans les journaux du
//! jeu.

use sqlx::SqliteConnection;

use crate::DbError;

/// Une quête tirée, telle que la base la garde. `reward` : JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub slot: i64,
    pub kind: String,
    pub target: i64,
    pub param: Option<String>,
    pub reward: String,
}

/// Les quêtes d'une période, dans leur ordre ; vide tant qu'elles ne sont pas tirées.
pub async fn drawn(
    conn: &mut SqliteConnection,
    scope: &str,
    period: &str,
) -> Result<Vec<Row>, DbError> {
    Ok(sqlx::query_as!(
        Row,
        "SELECT slot, kind, target, param, reward FROM pokemon_quests
          WHERE scope = ? AND period = ? ORDER BY slot",
        scope,
        period
    )
    .fetch_all(conn)
    .await?)
}

pub async fn insert(
    conn: &mut SqliteConnection,
    scope: &str,
    period: &str,
    row: &Row,
) -> Result<(), DbError> {
    sqlx::query!(
        "INSERT INTO pokemon_quests (scope, period, slot, kind, target, param, reward)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
        scope,
        period,
        row.slot,
        row.kind,
        row.target,
        row.param,
        row.reward
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// La dernière récompense de chaque quête de la portée (quête, JSON).
pub async fn last_rewards(
    conn: &mut SqliteConnection,
    scope: &str,
) -> Result<Vec<(String, String)>, DbError> {
    let rows = sqlx::query!(
        "SELECT kind, reward FROM pokemon_quests AS quest
          WHERE scope = ?1 AND period = (SELECT max(period) FROM pokemon_quests AS other
                                          WHERE other.scope = ?1 AND other.kind = quest.kind)",
        scope
    )
    .fetch_all(conn)
    .await?;
    Ok(rows.into_iter().map(|row| (row.kind, row.reward)).collect())
}

/// Les places dont `user` a déjà réclamé la récompense.
pub async fn claimed(
    conn: &mut SqliteConnection,
    user: i64,
    scope: &str,
    period: &str,
) -> Result<Vec<i64>, DbError> {
    Ok(sqlx::query_scalar!(
        "SELECT slot FROM pokemon_quest_claims
          WHERE user_id = ? AND scope = ? AND period = ? ORDER BY slot",
        user,
        scope,
        period
    )
    .fetch_all(conn)
    .await?)
}

/// Revendique une récompense ; `false` : déjà réclamée.
pub async fn claim(
    conn: &mut SqliteConnection,
    user: i64,
    scope: &str,
    period: &str,
    slot: i64,
    now_ms: i64,
) -> Result<bool, DbError> {
    let done = sqlx::query!(
        "INSERT OR IGNORE INTO pokemon_quest_claims (user_id, scope, period, slot, claimed_at)
         VALUES (?, ?, ?, ?, ?)",
        user,
        scope,
        period,
        slot,
        now_ms
    )
    .execute(conn)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Les compteurs d'un dresseur sur [`start`, `end`[ (ms).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    pub throws: i64,
    pub lottery: i64,
    pub fishing: i64,
    pub evolutions: i64,
    pub laid: i64,
    pub hatched: i64,
}

/// Un lancer compte sur une apparition du salon seulement, ni une touche ni une mue, et un lancer
/// rendu (VOID) ne compte pas.
pub async fn counts(
    conn: &mut SqliteConnection,
    user: i64,
    start: i64,
    end: i64,
) -> Result<Counts, DbError> {
    Ok(sqlx::query_as!(
        Counts,
        r#"SELECT
            (SELECT count(*) FROM pokemon_throws AS throw
               JOIN pokemon_spawns AS spawn ON spawn.id = throw.spawn_id
              WHERE throw.user_id = ?1 AND throw.thrown_at >= ?2 AND throw.thrown_at < ?3
                AND throw.result <> 'VOID' AND spawn.reserved_for IS NULL) AS "throws!: i64",
            (SELECT count(*) FROM pokemon_lottery_draws
              WHERE user_id = ?1 AND drawn_at >= ?2 AND drawn_at < ?3) AS "lottery!: i64",
            (SELECT count(*) FROM pokemon_spawns
              WHERE reserved_for = ?1 AND fished = 1
                AND spawned_at >= ?2 AND spawned_at < ?3) AS "fishing!: i64",
            (SELECT count(*) FROM pokemon_evolutions
              WHERE user_id = ?1 AND created_at >= ?2 AND created_at < ?3) AS "evolutions!: i64",
            (SELECT count(*) FROM pokemon_eggs
              WHERE user_id = ?1 AND laid_at >= ?2 AND laid_at < ?3) AS "laid!: i64",
            (SELECT count(*) FROM pokemon_eggs
              WHERE user_id = ?1 AND hatched_at >= ?2 AND hatched_at < ?3) AS "hatched!: i64""#,
        user,
        start,
        end
    )
    .fetch_one(conn)
    .await?)
}

/// Une capture du journal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capture {
    pub species: i64,
    pub shiny: bool,
    pub new: bool,
    pub safari: bool,
}

pub async fn captures(
    conn: &mut SqliteConnection,
    user: i64,
    start: i64,
    end: i64,
) -> Result<Vec<Capture>, DbError> {
    Ok(sqlx::query_as!(
        Capture,
        r#"SELECT species_id AS species, is_shiny AS "shiny!: bool", is_new AS "new!: bool",
                  origin = 'safari' AS "safari!: bool"
             FROM pokemon_captures
            WHERE user_id = ? AND caught_at >= ? AND caught_at < ? ORDER BY id"#,
        user,
        start,
        end
    )
    .fetch_all(conn)
    .await?)
}
