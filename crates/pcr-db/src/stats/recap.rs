//! La lecture d'une année entière de `stats-<ANNÉE>.db` pour le récap annuel : le fichier est le
//! périmètre de l'année, aucune requête ne filtre de date. Les égalités se départagent par le plus
//! petit identifiant, pour qu'un aperçu et la publication disent la même chose.

mod mine;

use sqlx::SqlitePool;

pub use mine::{Mine, mine};

use crate::{DbError, StatsDb};

/// Un membre et sa valeur dans un classement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ranked {
    pub user: i64,
    pub value: i64,
}

/// Tout ce que le récap lit d'une année.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Year {
    pub messages: i64,
    pub top_messages: Vec<Ranked>,
    /// `(emoji, fois)` : écrits et posés en réaction, tous membres confondus.
    pub top_emoji: Vec<(String, i64)>,
    pub top_reactors: Vec<Ranked>,
    /// Les réactions du message le plus réagi.
    pub most_reactions: i64,
    /// En millisecondes.
    pub top_voice: Vec<Ranked>,
    pub longest_voice: Option<Ranked>,
    pub wagered: i64,
    pub top_win: Option<Ranked>,
    pub throws: i64,
    pub catches: i64,
    pub shinies: i64,
    pub legendaries: i64,
    pub top_catchers: Vec<Ranked>,
    /// `(membre, captures de plus que prévu)`, parmi ceux qui ont assez lancé.
    pub luckiest: Option<(i64, f64)>,
    /// `(espèce, captures)`.
    pub top_species: Vec<(i64, i64)>,
    /// Les membres du ship le plus réagi, et ses réactions.
    pub best_ship: Option<(Vec<i64>, i64)>,
}

/// L'année de `db`, classements limités à `top`, la chance comptée à partir de `min_throws` lancers.
pub async fn year(db: &StatsDb, top: i64, min_throws: i64) -> Result<Year, DbError> {
    let mut year = Year::default();
    community(db.reader(), top, &mut year).await?;
    pokemon(db.reader(), top, min_throws, &mut year).await?;
    Ok(year)
}

/// Messages, emoji, réactions, vocal, paris et ships.
async fn community(pool: &SqlitePool, top: i64, year: &mut Year) -> Result<(), DbError> {
    year.messages =
        sqlx::query_scalar!(r#"SELECT coalesce(sum(count), 0) AS "n!: i64" FROM message_stats"#)
            .fetch_one(pool)
            .await?;
    year.top_messages = sqlx::query_as!(
        Ranked,
        r#"SELECT user_id AS "user!: i64", sum(count) AS "value!: i64" FROM message_stats
            GROUP BY user_id HAVING sum(count) > 0 ORDER BY 2 DESC, 1 LIMIT ?"#,
        top
    )
    .fetch_all(pool)
    .await?;
    year.top_emoji = sqlx::query!(
        r#"SELECT emoji AS "emoji!: String", sum(count) AS "n!: i64" FROM emoji_stats
            GROUP BY emoji HAVING sum(count) > 0 ORDER BY 2 DESC, 1 LIMIT ?"#,
        top
    )
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|row| (row.emoji, row.n))
    .collect();
    year.top_reactors = sqlx::query_as!(
        Ranked,
        r#"SELECT user_id AS "user!: i64", count AS "value!: i64" FROM reaction_stats
            WHERE count > 0 ORDER BY count DESC, user_id LIMIT ?"#,
        top
    )
    .fetch_all(pool)
    .await?;
    year.most_reactions = sqlx::query_scalar!(
        r#"SELECT coalesce(max(count), 0) AS "n!: i64" FROM message_reactions"#
    )
    .fetch_one(pool)
    .await?;
    year.top_voice = sqlx::query_as!(
        Ranked,
        r#"SELECT user_id AS "user!: i64", total_time_ms AS "value!: i64" FROM voice_time
            WHERE total_time_ms > 0 ORDER BY total_time_ms DESC, user_id LIMIT ?"#,
        top
    )
    .fetch_all(pool)
    .await?;
    year.longest_voice = sqlx::query_as!(
        Ranked,
        r#"SELECT user_id AS "user!: i64", longest_session_ms AS "value!: i64" FROM voice_time
            WHERE longest_session_ms > 0 ORDER BY longest_session_ms DESC, user_id LIMIT 1"#
    )
    .fetch_optional(pool)
    .await?;
    year.wagered = sqlx::query_scalar!(
        r#"SELECT coalesce(sum(total_wagered), 0) AS "n!: i64" FROM bet_stats"#
    )
    .fetch_one(pool)
    .await?;
    year.top_win = sqlx::query_as!(
        Ranked,
        r#"SELECT user_id AS "user!: i64", max_win AS "value!: i64" FROM bet_stats
            WHERE max_win > 0 ORDER BY max_win DESC, user_id LIMIT 1"#
    )
    .fetch_optional(pool)
    .await?;
    year.best_ship = sqlx::query!(
        r#"SELECT user_a AS "a!: i64", user_b AS "b!: i64", user_c AS "c: i64",
                  reaction_count AS "n!: i64"
             FROM randomizabaise_stats WHERE reaction_count > 0
            ORDER BY reaction_count DESC, message_id LIMIT 1"#
    )
    .fetch_optional(pool)
    .await?
    .map(|row| {
        let mut members = vec![row.a, row.b];
        members.extend(row.c);
        (members, row.n)
    });
    Ok(())
}

/// Le jeu Pokémon de l'année.
async fn pokemon(
    pool: &SqlitePool,
    top: i64,
    min_throws: i64,
    year: &mut Year,
) -> Result<(), DbError> {
    let totals = sqlx::query!(
        r#"SELECT coalesce(sum(throws), 0) AS "throws!: i64",
                  coalesce(sum(catches), 0) AS "catches!: i64",
                  coalesce(sum(shiny_catches), 0) AS "shinies!: i64",
                  coalesce(sum(legendary_catches), 0) AS "legendaries!: i64"
             FROM pokemon_stats"#
    )
    .fetch_one(pool)
    .await?;
    year.top_catchers = sqlx::query_as!(
        Ranked,
        r#"SELECT user_id AS "user!: i64", catches AS "value!: i64" FROM pokemon_stats
            WHERE catches > 0 ORDER BY catches DESC, user_id LIMIT ?"#,
        top
    )
    .fetch_all(pool)
    .await?;
    year.luckiest = sqlx::query!(
        r#"SELECT user_id AS "user!: i64", catches - expected_catches AS "luck!: f64"
             FROM pokemon_stats WHERE throws >= ? AND catches > expected_catches
            ORDER BY 2 DESC, 1 LIMIT 1"#,
        min_throws
    )
    .fetch_optional(pool)
    .await?
    .map(|row| (row.user, row.luck));
    year.top_species = sqlx::query!(
        r#"SELECT species_id AS "species!: i64", catches AS "n!: i64" FROM pokemon_species_stats
            WHERE catches > 0 ORDER BY catches DESC, species_id LIMIT ?"#,
        top
    )
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|row| (row.species, row.n))
    .collect();
    year.throws = totals.throws;
    year.catches = totals.catches;
    year.shinies = totals.shinies;
    year.legendaries = totals.legendaries;
    Ok(())
}
