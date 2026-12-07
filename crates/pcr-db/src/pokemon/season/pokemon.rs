//! Les lectures du bloc « Les Pokémon » du bilan. Chaque fonction prend la fenêtre de la saison,
//! [`start`, `end`[. Un lancer remboursé (`VOID`) n'est jamais un lancer.

use sqlx::SqliteConnection;

use crate::DbError;

/// Par espèce : (espèce, apparitions, fuites), touches de pêche et mues comprises. À la fin de la saison,
/// une touche échue est une fuite même si sa ligne dit encore `FISHING` (le bot ne l'a pas encore
/// close) ; une touche dans ses délais, non.
pub async fn spawns(
    conn: &mut SqliteConnection,
    start: i64,
    end: i64,
) -> Result<Vec<(i64, i64, i64)>, DbError> {
    let rows = sqlx::query!(
        r#"SELECT species_id, COUNT(*) AS "seen!: i64",
                  SUM(status = 'FLED' OR (status = 'FISHING' AND flees_at <= ?2)) AS "fled!: i64"
             FROM pokemon_spawns WHERE spawned_at >= ?1 AND spawned_at < ?2
            GROUP BY species_id"#,
        start,
        end
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| (r.species_id, r.seen, r.fled))
        .collect())
}

/// Les captures de la saison, au salon et au parc : (espèce, shiny, nombre).
pub async fn captures(
    conn: &mut SqliteConnection,
    start: i64,
    end: i64,
) -> Result<Vec<(i64, bool, i64)>, DbError> {
    let rows = sqlx::query!(
        r#"SELECT species_id AS "species_id!: i64", is_shiny AS "is_shiny!: i64", COUNT(*) AS "n!: i64"
             FROM (SELECT species_id, is_shiny FROM pokemon_spawns
                    WHERE status = 'CAUGHT' AND caught_at >= ?1 AND caught_at < ?2
                   UNION ALL
                   SELECT species_id, is_shiny FROM pokemon_safari_catches
                    WHERE caught_at >= ?1 AND caught_at < ?2)
            GROUP BY species_id, is_shiny"#,
        start,
        end
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| (r.species_id, r.is_shiny == 1, r.n))
        .collect())
}

/// Les captures des espèces `species` (les légendaires), dans l'ordre : (espèce, shiny, dresseur).
/// Le dresseur d'une capture au parc dont la visite a disparu est inconnu.
pub async fn catches_of(
    conn: &mut SqliteConnection,
    start: i64,
    end: i64,
    species: &[u16],
) -> Result<Vec<(i64, bool, Option<i64>)>, DbError> {
    let ids = serde_json::to_string(species).unwrap_or_else(|_| "[]".to_owned());
    let rows = sqlx::query!(
        r#"SELECT species_id AS "species_id!: i64", is_shiny AS "is_shiny!: i64",
                  user_id AS "user_id?: i64"
             FROM (SELECT species_id, is_shiny, caught_by AS user_id, caught_at FROM pokemon_spawns
                    WHERE status = 'CAUGHT' AND caught_at >= ?1 AND caught_at < ?2
                   UNION ALL
                   SELECT c.species_id, c.is_shiny, s.user_id, c.caught_at
                     FROM pokemon_safari_catches c
                     LEFT JOIN pokemon_safari_sessions s ON s.id = c.session_id
                    WHERE c.caught_at >= ?1 AND c.caught_at < ?2)
            WHERE species_id IN (SELECT value FROM json_each(?3))
            ORDER BY caught_at, species_id"#,
        start,
        end,
        ids
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| (r.species_id, r.is_shiny == 1, r.user_id))
        .collect())
}

/// Les lancers payants de la saison : (nombre, points dépensés).
pub async fn throws(
    conn: &mut SqliteConnection,
    start: i64,
    end: i64,
) -> Result<(i64, i64), DbError> {
    let row = sqlx::query!(
        r#"SELECT COUNT(*) AS "n!: i64", COALESCE(SUM(cost), 0) AS "cost!: i64" FROM pokemon_throws
            WHERE result <> 'VOID' AND thrown_at >= ? AND thrown_at < ?"#,
        start,
        end
    )
    .fetch_one(conn)
    .await?;
    Ok((row.n, row.cost))
}

/// Les visites du parc commencées dans la saison : (balls lancées, entrées payées).
pub async fn safari(
    conn: &mut SqliteConnection,
    start: i64,
    end: i64,
) -> Result<(i64, i64), DbError> {
    let row = sqlx::query!(
        r#"SELECT COALESCE(SUM(balls_thrown), 0) AS "balls!: i64",
                  COALESCE(SUM(entry_cost), 0) AS "cost!: i64"
             FROM pokemon_safari_sessions WHERE started_at >= ? AND started_at < ?"#,
        start,
        end
    )
    .fetch_one(conn)
    .await?;
    Ok((row.balls, row.cost))
}

/// Le nombre d'évolutions de la saison.
pub async fn evolutions(conn: &mut SqliteConnection, start: i64, end: i64) -> Result<i64, DbError> {
    Ok(sqlx::query_scalar!(
        r#"SELECT COUNT(*) AS "n!: i64" FROM pokemon_evolutions WHERE created_at >= ? AND created_at < ?"#,
        start,
        end
    )
    .fetch_one(conn)
    .await?)
}

/// Les autres dépenses : (évolutions, lancers de ligne, boutique). Une ligne
/// lancée coûte à la touche, datée de son apparition.
pub async fn spending(conn: &mut SqliteConnection, start: i64, end: i64) -> Result<Spent, DbError> {
    let row = sqlx::query!(
        r#"SELECT
             (SELECT COALESCE(SUM(points_spent), 0) FROM pokemon_evolutions
               WHERE created_at >= ?1 AND created_at < ?2) AS "evolution_cost!: i64",
             (SELECT COALESCE(SUM(cast_cost), 0) FROM pokemon_spawns
               WHERE fished = 1 AND spawned_at >= ?1 AND spawned_at < ?2) AS "fishing!: i64",
             (SELECT COALESCE(SUM(cost), 0) FROM pokemon_shop_purchases
               WHERE bought_at >= ?1 AND bought_at < ?2) AS "shop!: i64""#,
        start,
        end
    )
    .fetch_one(conn)
    .await?;
    Ok(Spent {
        evolution_cost: row.evolution_cost,
        fishing: row.fishing,
        shop: row.shop,
    })
}

/// Ce que `spending` a lu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spent {
    pub evolution_cost: i64,
    pub fishing: i64,
    pub shop: i64,
}

/// Le lancer gagnant à la plus basse probabilité : (dresseur, espèce, probabilité). À égalité, le
/// premier lancé.
pub async fn luckiest(
    conn: &mut SqliteConnection,
    start: i64,
    end: i64,
) -> Result<Option<(i64, i64, f64)>, DbError> {
    let row = sqlx::query!(
        r#"SELECT t.user_id, s.species_id, t.probability AS "probability!: f64"
             FROM pokemon_throws t JOIN pokemon_spawns s ON s.id = t.spawn_id
            WHERE t.result = 'CATCH' AND t.probability IS NOT NULL
              AND t.thrown_at >= ? AND t.thrown_at < ?
            ORDER BY t.probability, t.thrown_at, t.id LIMIT 1"#,
        start,
        end
    )
    .fetch_optional(conn)
    .await?;
    Ok(row.map(|r| (r.user_id, r.species_id, r.probability)))
}

/// Les lancers ratés à probabilité connue, dans l'ordre : (dresseur, apparition, probabilité).
pub async fn misses(
    conn: &mut SqliteConnection,
    start: i64,
    end: i64,
) -> Result<Vec<(i64, i64, f64)>, DbError> {
    let rows = sqlx::query!(
        r#"SELECT user_id, spawn_id, probability AS "probability!: f64" FROM pokemon_throws
            WHERE result = 'MISS' AND probability IS NOT NULL AND thrown_at >= ? AND thrown_at < ?
            ORDER BY id"#,
        start,
        end
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| (r.user_id, r.spawn_id, r.probability))
        .collect())
}

/// L'espèce d'une apparition.
pub async fn species_of(conn: &mut SqliteConnection, spawn: i64) -> Result<Option<i64>, DbError> {
    Ok(
        sqlx::query_scalar!("SELECT species_id FROM pokemon_spawns WHERE id = ?", spawn)
            .fetch_optional(conn)
            .await?,
    )
}

/// L'apparition qui a encaissé le plus de lancers payants : (espèce, lancers, issue). L'issue suit
/// la règle des touches échues de `spawns`.
pub async fn longest_fight(
    conn: &mut SqliteConnection,
    start: i64,
    end: i64,
) -> Result<Option<(i64, i64, String)>, DbError> {
    let row = sqlx::query!(
        r#"SELECT s.species_id, top.throws AS "throws!: i64",
                  CASE WHEN s.status = 'FLED' OR (s.status = 'FISHING' AND s.flees_at <= ?2)
                       THEN 'FLED' ELSE s.status END AS "status!: String"
             FROM (SELECT spawn_id, COUNT(*) AS throws FROM pokemon_throws
                    WHERE result <> 'VOID' AND thrown_at >= ?1 AND thrown_at < ?2
                    GROUP BY spawn_id ORDER BY throws DESC, spawn_id LIMIT 1) top
             JOIN pokemon_spawns s ON s.id = top.spawn_id"#,
        start,
        end
    )
    .fetch_optional(conn)
    .await?;
    Ok(row.map(|r| (r.species_id, r.throws, r.status)))
}

/// Les espèces les plus vendues : (espèce, quantité), les `limit` premières.
pub async fn most_sold(
    conn: &mut SqliteConnection,
    start: i64,
    end: i64,
    limit: i64,
) -> Result<Vec<(i64, i64)>, DbError> {
    let rows = sqlx::query!(
        r#"SELECT species_id, SUM(quantity) AS "n!: i64" FROM pokemon_sales
            WHERE sold_at >= ? AND sold_at < ?
            GROUP BY species_id ORDER BY 2 DESC, species_id LIMIT ?"#,
        start,
        end,
        limit
    )
    .fetch_all(conn)
    .await?;
    Ok(rows.into_iter().map(|r| (r.species_id, r.n)).collect())
}

/// La ball la plus lancée : (clé, lancers).
pub async fn favorite_ball(
    conn: &mut SqliteConnection,
    start: i64,
    end: i64,
) -> Result<Option<(String, i64)>, DbError> {
    let row = sqlx::query!(
        r#"SELECT ball, COUNT(*) AS "n!: i64" FROM pokemon_throws
            WHERE result <> 'VOID' AND thrown_at >= ? AND thrown_at < ?
            GROUP BY ball ORDER BY 2 DESC, ball LIMIT 1"#,
        start,
        end
    )
    .fetch_optional(conn)
    .await?;
    Ok(row.map(|r| (r.ball, r.n)))
}
