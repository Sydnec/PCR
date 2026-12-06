//! La lecture du journal des points pour la courbe des soldes de l'administration. La réduction
//! se fait dans SQLite : un journal de plusieurs mois ne traverse jamais la mémoire ligne à ligne.

use sqlx::SqliteConnection;

use crate::DbError;

/// Le premier mouvement du journal (ms), s'il y en a un.
pub async fn start(conn: &mut SqliteConnection) -> Result<Option<i64>, DbError> {
    Ok(
        sqlx::query_scalar!(r#"SELECT MIN(created_at) AS "start: i64" FROM points_log"#)
            .fetch_one(conn)
            .await?,
    )
}

/// Un dresseur de la table des points, au départ de la courbe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Initial {
    pub user: i64,
    pub balance: i64,
    /// Le solde à `from` : le dernier mouvement jusque-là, ou, pour qui est arrivé après, le solde
    /// d'avant son premier. `None` pour un dresseur que le journal ne connaît pas.
    pub initial: Option<i64>,
}

/// Tous les dresseurs, du plus riche au plus pauvre, avec leur solde à `from`. Deux recherches dans
/// l'index `(user_id, created_at)` par dresseur, pas une lecture du journal.
pub async fn initials(conn: &mut SqliteConnection, from: i64) -> Result<Vec<Initial>, DbError> {
    Ok(sqlx::query_as!(
        Initial,
        r#"SELECT p.user_id AS "user!: i64", p.balance AS "balance!: i64",
                  COALESCE(
                    (SELECT l.balance FROM points_log l
                      WHERE l.user_id = p.user_id AND l.created_at <= ?1
                      ORDER BY l.created_at DESC, l.id DESC LIMIT 1),
                    (SELECT l.balance - l.delta FROM points_log l
                      WHERE l.user_id = p.user_id AND l.created_at > ?1
                      ORDER BY l.created_at, l.id LIMIT 1)
                  ) AS "initial: i64"
             FROM points p
            ORDER BY p.balance DESC, p.user_id"#,
        from
    )
    .fetch_all(conn)
    .await?)
}

/// Le dernier mouvement d'un dresseur dans un intervalle de la courbe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Move {
    pub user: i64,
    /// L'intervalle `]from + (k-1)·step, from + k·step]`, k à partir de 1.
    pub bucket: i64,
    pub balance: i64,
}

/// Le solde après le dernier mouvement de chaque dresseur dans chaque intervalle de `step` ms
/// entre `from` (exclu) et `until` (inclus).
pub async fn moves(
    conn: &mut SqliteConnection,
    from: i64,
    step: i64,
    until: i64,
) -> Result<Vec<Move>, DbError> {
    // `MAX(id)` dans un GROUP BY : SQLite prend alors les autres colonnes de cette ligne-là, le
    // dernier mouvement de l'intervalle.
    let rows = sqlx::query!(
        r#"SELECT user_id AS "user!: i64", (created_at - ?1 + ?2 - 1) / ?2 AS "bucket!: i64",
                  balance AS "balance!: i64", MAX(id) AS "last: i64"
             FROM points_log
            WHERE created_at > ?1 AND created_at <= ?3
            GROUP BY user_id, (created_at - ?1 + ?2 - 1) / ?2"#,
        from,
        step,
        until
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| Move {
            user: row.user,
            bucket: row.bucket,
            balance: row.balance,
        })
        .collect())
}
