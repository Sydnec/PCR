//! Les bilans de saison (`pokemon_season_recaps`) et les générations annoncées
//! (`pokemon_generations`). Les lectures du bilan sont dans `pokemon` et `trainers` : une requête par
//! rubrique, pour qu'une lecture ratée n'emporte que la sienne. Une saison est la fenêtre
//! [`start`, `end`[ : la fin est exclue partout.

use sqlx::SqliteConnection;

use crate::DbError;

pub mod pokemon;
pub mod trainers;

/// La ligne d'un bilan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recap {
    pub season: i64,
    pub started_at: i64,
    pub ended_at: i64,
    pub claimed_at: Option<i64>,
    pub attempts: i64,
    pub posted_at: Option<i64>,
    pub skipped_at: Option<i64>,
    pub payload: Option<String>,
}

/// Le bilan de `season`, s'il a déjà été entamé.
pub async fn recap(conn: &mut SqliteConnection, season: i64) -> Result<Option<Recap>, DbError> {
    Ok(sqlx::query_as!(
        Recap,
        "SELECT season, started_at, ended_at, claimed_at, attempts, posted_at, skipped_at, payload
           FROM pokemon_season_recaps WHERE season = ?",
        season
    )
    .fetch_optional(conn)
    .await?)
}

/// Entame le bilan de `season` avec les bornes connues à cet instant : une date d'ouverture
/// retouchée ensuite ne déplace pas un bilan déjà commencé. Sans effet si la ligne existe.
pub async fn open(
    conn: &mut SqliteConnection,
    season: i64,
    start: i64,
    end: i64,
) -> Result<(), DbError> {
    sqlx::query!(
        "INSERT OR IGNORE INTO pokemon_season_recaps (season, started_at, ended_at) VALUES (?, ?, ?)",
        season,
        start,
        end
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Revendique un essai : la saison n'est ni publiée ni écartée, et l'attente du dernier essai raté
/// (`retry_ms` fois le nombre d'essais) est passée. `false` : un autre passage l'a, ou il est trop
/// tôt. L'attente grandit à chaque échec, pour ne pas remplir le journal chaque minute.
pub async fn claim(
    conn: &mut SqliteConnection,
    season: i64,
    retry_ms: i64,
    now_ms: i64,
) -> Result<bool, DbError> {
    let done = sqlx::query!(
        "UPDATE pokemon_season_recaps SET claimed_at = ?1, attempts = attempts + 1
          WHERE season = ?2 AND posted_at IS NULL AND skipped_at IS NULL
            AND (claimed_at IS NULL OR claimed_at + attempts * ?3 <= ?1)",
        now_ms,
        season,
        retry_ms
    )
    .execute(conn)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Clôt la saison sans publier (trop ancienne, ou rien à dire). `false` : déjà close.
pub async fn skip(conn: &mut SqliteConnection, season: i64, now_ms: i64) -> Result<bool, DbError> {
    let done = sqlx::query!(
        "UPDATE pokemon_season_recaps SET skipped_at = ?
          WHERE season = ? AND posted_at IS NULL AND skipped_at IS NULL",
        now_ms,
        season
    )
    .execute(conn)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Clôt la saison avec ses statistiques : le message public les relira. `false` : déjà close, rien
/// n'est écrit (et le message ne doit pas être déclaré une seconde fois).
pub async fn post(
    conn: &mut SqliteConnection,
    season: i64,
    payload: &str,
    now_ms: i64,
) -> Result<bool, DbError> {
    let done = sqlx::query!(
        "UPDATE pokemon_season_recaps SET posted_at = ?, payload = ?
          WHERE season = ? AND posted_at IS NULL AND skipped_at IS NULL",
        now_ms,
        payload,
        season
    )
    .execute(conn)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Les statistiques publiées d'une saison.
pub async fn payload(conn: &mut SqliteConnection, season: i64) -> Result<Option<String>, DbError> {
    Ok(sqlx::query_scalar!(
        "SELECT payload FROM pokemon_season_recaps WHERE season = ? AND posted_at IS NOT NULL",
        season
    )
    .fetch_optional(conn)
    .await?
    .flatten())
}

/// L'instant où `generation` a été annoncée, si elle l'a été.
pub async fn announced_at(
    conn: &mut SqliteConnection,
    generation: i64,
) -> Result<Option<i64>, DbError> {
    Ok(sqlx::query_scalar!(
        "SELECT announced_at FROM pokemon_generations WHERE generation = ?",
        generation
    )
    .fetch_optional(conn)
    .await?)
}

/// Revendique l'annonce de `generation` : `false` si elle est déjà faite. La ligne tient lieu de
/// trace, si bien qu'un redémarrage à l'heure dite n'annonce qu'une fois.
pub async fn claim_announcement(
    conn: &mut SqliteConnection,
    generation: i64,
    now_ms: i64,
) -> Result<bool, DbError> {
    let done = sqlx::query!(
        "INSERT OR IGNORE INTO pokemon_generations (generation, announced_at) VALUES (?, ?)",
        generation,
        now_ms
    )
    .execute(conn)
    .await?;
    Ok(done.rows_affected() == 1)
}
