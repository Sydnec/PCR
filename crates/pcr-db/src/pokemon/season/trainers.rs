//! Les lectures du bloc « Les dresseurs » du bilan. Chaque fonction prend la fenêtre de la saison,
//! [`start`, `end`[, sauf ce qui se possède : les champions se lisent dans les boîtes d'aujourd'hui.

use sqlx::SqliteConnection;

use crate::DbError;

/// Ce que chaque dresseur possède : (dresseur, espèce, plus ancienne ligne de la boîte).
pub async fn held(conn: &mut SqliteConnection) -> Result<Vec<(i64, i64, i64)>, DbError> {
    let rows = sqlx::query!(
        r#"SELECT user_id AS "user_id!: i64", species_id AS "species_id!: i64",
                  MIN(obtained_at) AS "first!: i64" FROM pokemon_owned
            GROUP BY user_id, species_id"#
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| (r.user_id, r.species_id, r.first))
        .collect())
}

/// La plus ancienne acquisition datée de chaque (dresseur, espèce) : capture, capture au parc,
/// éclosion, starter, échange reçu (des deux côtés), évolution vers l'espèce. La date de la ligne
/// ne le dit pas : une évolution garde l'`obtained_at` de sa pré-évolution, et une évolution faite
/// après la fin de la saison compterait comme acquise avant elle.
pub async fn acquisitions(conn: &mut SqliteConnection) -> Result<Vec<(i64, i64, i64)>, DbError> {
    let rows = sqlx::query!(
        r#"SELECT user_id AS "user_id!: i64", species_id AS "species_id!: i64", MIN(at) AS "at!: i64"
             FROM (SELECT caught_by AS user_id, species_id, caught_at AS at FROM pokemon_spawns
                    WHERE status = 'CAUGHT'
                   UNION ALL
                   SELECT s.user_id, c.species_id, c.caught_at FROM pokemon_safari_catches c
                     JOIN pokemon_safari_sessions s ON s.id = c.session_id
                   UNION ALL
                   SELECT user_id, species_id, hatched_at FROM pokemon_eggs WHERE status = 'HATCHED'
                   UNION ALL
                   SELECT user_id, species_id, chosen_at FROM pokemon_starters
                   UNION ALL
                   SELECT to_user_id, offer_species_id, resolved_at FROM pokemon_trades
                    WHERE status = 'ACCEPTED' AND offer_species_id IS NOT NULL
                   UNION ALL
                   SELECT from_user_id, request_species_id, resolved_at FROM pokemon_trades
                    WHERE status = 'ACCEPTED' AND request_species_id IS NOT NULL
                   UNION ALL
                   SELECT user_id, to_species_id, created_at FROM pokemon_evolutions)
            WHERE at IS NOT NULL AND user_id IS NOT NULL
            GROUP BY user_id, species_id"#
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| (r.user_id, r.species_id, r.at))
        .collect())
}

/// La chance à la capture, par dresseur : (dresseur, lancers, captures, captures attendues), sur
/// les lancers payants à probabilité connue.
pub async fn capture_luck(
    conn: &mut SqliteConnection,
    start: i64,
    end: i64,
) -> Result<Vec<(i64, i64, i64, f64)>, DbError> {
    let rows = sqlx::query!(
        r#"SELECT user_id, COUNT(*) AS "throws!: i64", SUM(result = 'CATCH') AS "catches!: i64",
                  SUM(probability) AS "expected!: f64"
             FROM pokemon_throws
            WHERE result <> 'VOID' AND probability IS NOT NULL AND thrown_at >= ? AND thrown_at < ?
            GROUP BY user_id"#,
        start,
        end
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| (r.user_id, r.throws, r.catches, r.expected))
        .collect())
}

/// Les objets qui tiennent à la chance : tenus par un Pokémon capturé (`capture:`), ramassés au sol
/// (`sol:`) ou gagnés à la loterie. (dresseur, objet, loterie ?, quantité).
pub async fn lucky_items(
    conn: &mut SqliteConnection,
    start: i64,
    end: i64,
) -> Result<Vec<(i64, String, bool, i64)>, DbError> {
    let rows = sqlx::query!(
        r#"SELECT user_id, item_key, source = 'loterie' AS "lottery!: bool",
                  SUM(delta) AS "quantity!: i64"
             FROM pokemon_item_log
            WHERE delta > 0 AND created_at >= ? AND created_at < ?
              AND (source LIKE 'capture:%' OR source LIKE 'sol:%' OR source = 'loterie')
            GROUP BY user_id, item_key, 3"#,
        start,
        end
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| (r.user_id, r.item_key, r.lottery, r.quantity))
        .collect())
}

/// La loterie de la saison 1 : les compteurs cumulés (tout l'historique d'avant le journal), moins
/// les tirages du journal datés de la fin ou d'après, avec leurs victoires (un bilan publié en
/// retard, ou l'aperçu). (dresseur, victoires, tirages).
pub async fn lottery_first(
    conn: &mut SqliteConnection,
    end: i64,
) -> Result<Vec<(i64, i64, i64)>, DbError> {
    let rows = sqlx::query!(
        r#"SELECT l.user_id,
                  MAX(0, l.wins - COALESCE(late.wins, 0)) AS "wins!: i64",
                  MAX(0, l.draws - COALESCE(late.draws, 0)) AS "draws!: i64"
             FROM pokemon_lottery l
             LEFT JOIN (SELECT user_id, COUNT(*) AS draws, SUM(won) AS wins
                          FROM pokemon_lottery_draws WHERE drawn_at >= ? GROUP BY user_id) late
               ON late.user_id = l.user_id"#,
        end
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| (r.user_id, r.wins, r.draws))
        .collect())
}

/// La loterie des saisons suivantes : le journal des tirages de la fenêtre.
pub async fn lottery(
    conn: &mut SqliteConnection,
    start: i64,
    end: i64,
) -> Result<Vec<(i64, i64, i64)>, DbError> {
    let rows = sqlx::query!(
        r#"SELECT user_id, SUM(won) AS "wins!: i64", COUNT(*) AS "draws!: i64"
             FROM pokemon_lottery_draws WHERE drawn_at >= ? AND drawn_at < ?
            GROUP BY user_id"#,
        start,
        end
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| (r.user_id, r.wins, r.draws))
        .collect())
}

/// Les objets ramassés au sol : (dresseur, nombre), les `limit` premiers.
pub async fn cleaners(
    conn: &mut SqliteConnection,
    start: i64,
    end: i64,
    limit: i64,
) -> Result<Vec<(i64, i64)>, DbError> {
    let rows = sqlx::query!(
        r#"SELECT claimed_by AS "user!: i64", COUNT(*) AS "n!: i64" FROM pokemon_drops
            WHERE status = 'CLAIMED' AND claimed_at >= ? AND claimed_at < ?
            GROUP BY claimed_by ORDER BY 2 DESC, claimed_by LIMIT ?"#,
        start,
        end,
        limit
    )
    .fetch_all(conn)
    .await?;
    Ok(rows.into_iter().map(|r| (r.user, r.n)).collect())
}

/// Les visites du parc commencées dans la saison : (dresseur, visites, captures).
pub async fn visitors(
    conn: &mut SqliteConnection,
    start: i64,
    end: i64,
    limit: i64,
) -> Result<Vec<(i64, i64, i64)>, DbError> {
    let rows = sqlx::query!(
        r#"SELECT user_id, COUNT(*) AS "n!: i64", COALESCE(SUM(catches), 0) AS "catches!: i64"
             FROM pokemon_safari_sessions WHERE started_at >= ? AND started_at < ?
            GROUP BY user_id ORDER BY 2 DESC, 3 DESC, user_id LIMIT ?"#,
        start,
        end,
        limit
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| (r.user_id, r.n, r.catches))
        .collect())
}

/// Les captures à la pêche : (dresseur, nombre).
pub async fn fishers(
    conn: &mut SqliteConnection,
    start: i64,
    end: i64,
    limit: i64,
) -> Result<Vec<(i64, i64)>, DbError> {
    let rows = sqlx::query!(
        r#"SELECT caught_by AS "user!: i64", COUNT(*) AS "n!: i64" FROM pokemon_spawns
            WHERE fished = 1 AND status = 'CAUGHT' AND caught_at >= ? AND caught_at < ?
            GROUP BY caught_by ORDER BY 2 DESC, caught_by LIMIT ?"#,
        start,
        end,
        limit
    )
    .fetch_all(conn)
    .await?;
    Ok(rows.into_iter().map(|r| (r.user, r.n)).collect())
}

/// Les échanges conclus, des deux côtés : (dresseur, nombre).
pub async fn traders(
    conn: &mut SqliteConnection,
    start: i64,
    end: i64,
    limit: i64,
) -> Result<Vec<(i64, i64)>, DbError> {
    let rows = sqlx::query!(
        r#"SELECT user_id AS "user!: i64", COUNT(*) AS "n!: i64"
             FROM (SELECT from_user_id AS user_id FROM pokemon_trades
                    WHERE status = 'ACCEPTED' AND resolved_at >= ?1 AND resolved_at < ?2
                   UNION ALL
                   SELECT to_user_id FROM pokemon_trades
                    WHERE status = 'ACCEPTED' AND resolved_at >= ?1 AND resolved_at < ?2)
            WHERE user_id IS NOT NULL
            GROUP BY user_id ORDER BY 2 DESC, user_id LIMIT ?3"#,
        start,
        end,
        limit
    )
    .fetch_all(conn)
    .await?;
    Ok(rows.into_iter().map(|r| (r.user, r.n)).collect())
}
