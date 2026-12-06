//! L'année d'un seul membre, pour le bouton « Mon récap » du récap annuel. Comme pour le récap du
//! serveur, le fichier est le périmètre de l'année ; un rang se compte contre les autres membres,
//! égalités au plus petit identifiant pour qu'il ne change pas d'un clic à l'autre.

use sqlx::SqlitePool;

use crate::{DbError, StatsDb};

/// Ce que `stats-<ANNÉE>.db` sait d'un membre ; zéro ou `None` pour ce qu'il n'a pas fait.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mine {
    pub messages: i64,
    /// Son rang aux messages, s'il en a écrit.
    pub messages_rank: Option<i64>,
    /// `(mot, fois)`.
    pub word: Option<(String, i64)>,
    /// `(emoji, fois)`.
    pub emoji: Option<(String, i64)>,
    pub reactions: i64,
    /// En millisecondes.
    pub voice: i64,
    pub longest_voice: i64,
    pub wagered: i64,
    pub max_win: i64,
    pub throws: i64,
    pub catches: i64,
    /// Son rang aux captures, s'il en a fait.
    pub catches_rank: Option<i64>,
    /// Captures de plus (ou de moins, négatif) que la somme des chances de ses lancers.
    pub luck: f64,
    pub shinies: i64,
    pub legendaries: i64,
    pub evolutions: i64,
    pub trades: i64,
    /// `(espèce, chance de capture)` : sa capture la moins probable.
    pub best_catch: Option<(i64, f64)>,
    /// Les /randomizabaise où il a été tiré.
    pub ships: i64,
}

/// L'année de `user` dans `db`.
pub async fn mine(db: &StatsDb, user: i64) -> Result<Mine, DbError> {
    let mut mine = Mine::default();
    community(db.reader(), user, &mut mine).await?;
    pokemon(db.reader(), user, &mut mine).await?;
    Ok(mine)
}

async fn community(pool: &SqlitePool, user: i64, mine: &mut Mine) -> Result<(), DbError> {
    mine.messages = sqlx::query_scalar!(
        r#"SELECT coalesce(sum(count), 0) AS "n!: i64" FROM message_stats WHERE user_id = ?"#,
        user
    )
    .fetch_one(pool)
    .await?;
    if mine.messages > 0 {
        let ahead = sqlx::query_scalar!(
            r#"SELECT count(*) AS "n!: i64" FROM (
                 SELECT user_id, sum(count) AS total FROM message_stats GROUP BY user_id)
                WHERE total > ?1 OR (total = ?1 AND user_id < ?2)"#,
            mine.messages,
            user
        )
        .fetch_one(pool)
        .await?;
        mine.messages_rank = Some(ahead + 1);
    }
    mine.word = sqlx::query!(
        r#"SELECT word AS "word!: String", count AS "n!: i64" FROM word_stats
            WHERE user_id = ? AND count > 0 ORDER BY count DESC, word LIMIT 1"#,
        user
    )
    .fetch_optional(pool)
    .await?
    .map(|row| (row.word, row.n));
    mine.emoji = sqlx::query!(
        r#"SELECT emoji AS "emoji!: String", count AS "n!: i64" FROM emoji_stats
            WHERE user_id = ? AND count > 0 ORDER BY count DESC, emoji LIMIT 1"#,
        user
    )
    .fetch_optional(pool)
    .await?
    .map(|row| (row.emoji, row.n));
    mine.reactions = sqlx::query_scalar!(
        r#"SELECT coalesce(max(count), 0) AS "n!: i64" FROM reaction_stats WHERE user_id = ?"#,
        user
    )
    .fetch_one(pool)
    .await?;
    let voice = sqlx::query!(
        r#"SELECT total_time_ms AS "total!: i64", longest_session_ms AS "longest!: i64"
             FROM voice_time WHERE user_id = ?"#,
        user
    )
    .fetch_optional(pool)
    .await?;
    if let Some(voice) = voice {
        mine.voice = voice.total;
        mine.longest_voice = voice.longest;
    }
    let bets = sqlx::query!(
        r#"SELECT total_wagered AS "wagered!: i64", max_win AS "win!: i64"
             FROM bet_stats WHERE user_id = ?"#,
        user
    )
    .fetch_optional(pool)
    .await?;
    if let Some(bets) = bets {
        mine.wagered = bets.wagered;
        mine.max_win = bets.win;
    }
    mine.ships = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!: i64" FROM randomizabaise_stats
            WHERE user_a = ?1 OR user_b = ?1 OR user_c = ?1"#,
        user
    )
    .fetch_one(pool)
    .await?;
    Ok(())
}

async fn pokemon(pool: &SqlitePool, user: i64, mine: &mut Mine) -> Result<(), DbError> {
    let Some(row) = sqlx::query!(
        r#"SELECT throws AS "throws!: i64", catches AS "catches!: i64",
                  catches - expected_catches AS "luck!: f64", shiny_catches AS "shinies!: i64",
                  legendary_catches AS "legendaries!: i64", evolutions AS "evolutions!: i64",
                  trades AS "trades!: i64", best_catch_species AS "species: i64",
                  best_catch_probability AS "probability: f64"
             FROM pokemon_stats WHERE user_id = ?"#,
        user
    )
    .fetch_optional(pool)
    .await?
    else {
        return Ok(());
    };
    if row.catches > 0 {
        let ahead = sqlx::query_scalar!(
            r#"SELECT count(*) AS "n!: i64" FROM pokemon_stats
                WHERE catches > ?1 OR (catches = ?1 AND user_id < ?2)"#,
            row.catches,
            user
        )
        .fetch_one(pool)
        .await?;
        mine.catches_rank = Some(ahead + 1);
    }
    mine.throws = row.throws;
    mine.catches = row.catches;
    mine.luck = row.luck;
    mine.shinies = row.shinies;
    mine.legendaries = row.legendaries;
    mine.evolutions = row.evolutions;
    mine.trades = row.trades;
    mine.best_catch = row.species.zip(row.probability);
    Ok(())
}
