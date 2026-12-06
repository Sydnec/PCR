//! La courbe des soldes de l'administration du site : le solde de chaque dresseur à intervalles
//! réguliers entre deux dates. Chaque intervalle garde le solde de son dernier mouvement, reporté
//! tant que rien ne bouge (`getPointsHistory` en v1).

use std::collections::HashMap;

use pcr_db::{DbError, points::history as store};

use crate::App;

/// Une courbe se lit sur quelques centaines de points : davantage ne se verrait pas à l'écran, et
/// ne ferait que grossir la réponse. Une résolution d'affichage, pas une règle de jeu.
const STEPS: i64 = 240;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct History {
    pub from: i64,
    pub to: i64,
    /// Les instants de la courbe (ms).
    pub times: Vec<i64>,
    /// Du plus riche au plus pauvre.
    pub series: Vec<Series>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Series {
    pub user: i64,
    pub balance: i64,
    /// Le solde à chaque instant ; `None` seulement pour un dresseur que le journal ne connaît pas.
    pub values: Vec<Option<i64>>,
}

/// La courbe depuis `since` (ms) ; sans lui, et de toute façon, elle commence avec le journal.
pub async fn read(app: &App, since: Option<i64>) -> Result<History, DbError> {
    let to = app.clock.now_ms();
    // Une transaction de lecture : les trois requêtes voient le même instantané du journal.
    let mut conn = app.db.reader().begin().await?;
    let start = store::start(&mut conn).await?;
    let from = to.min(since.unwrap_or(0).max(start.unwrap_or(to)));
    // Un journal qui vient de naître n'a qu'un instant à montrer.
    let steps = if to > from { STEPS } else { 0 };
    let step = if steps > 0 {
        (to - from + steps - 1) / steps
    } else {
        1
    };
    let times: Vec<i64> = (0..=steps).map(|k| to.min(from + k * step)).collect();
    let initials = store::initials(&mut conn, from).await?;
    let mut moves: HashMap<i64, HashMap<i64, i64>> = HashMap::new();
    for found in store::moves(&mut conn, from, step, from + steps * step).await? {
        moves
            .entry(found.user)
            .or_default()
            .insert(found.bucket, found.balance);
    }
    let series = initials
        .into_iter()
        .map(|initial| {
            let changes = moves.get(&initial.user);
            let mut value = initial.initial;
            let values = (0..times.len())
                .map(|index| {
                    let index = i64::try_from(index).unwrap_or(i64::MAX);
                    if index > 0
                        && let Some(balance) = changes.and_then(|changes| changes.get(&index))
                    {
                        value = Some(*balance);
                    }
                    value
                })
                .collect();
            Series {
                user: initial.user,
                balance: initial.balance,
                values,
            }
        })
        .collect();
    Ok(History {
        from,
        to,
        times,
        series,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TestApp;

    const NOW: &str = "2026-11-27T12:00:00Z";

    #[tokio::test]
    async fn the_curve_carries_each_balance_until_it_moves() {
        let t = TestApp::new("points-history", NOW).await;
        let now = t.app.clock.now_ms();
        let day = 86_400_000;
        t.sql(format!(
            "INSERT INTO points (user_id, balance) VALUES (1, 300), (2, 50), (3, 7);
             INSERT INTO points_log (user_id, delta, balance, source, created_at) VALUES
               (1, 100, 100, 'message', {a}),
               (2, 50, 50, 'message', {b}),
               (1, 200, 300, 'message', {c});",
            a = now - 2 * day,
            b = now - day,
            c = now - day / 2,
        ))
        .await;
        let history = read(&t.app, None).await.expect("history");
        assert_eq!(history.from, now - 2 * day);
        assert_eq!(history.to, now);
        assert_eq!(history.times.len(), 241);
        let users: Vec<i64> = history.series.iter().map(|s| s.user).collect();
        assert_eq!(users, [1, 2, 3]);
        let [first, second, third] = &history.series[..] else {
            panic!("three trainers");
        };
        assert_eq!(first.values.first(), Some(&Some(100)));
        assert_eq!(first.values[120], Some(100));
        assert_eq!(first.values.last(), Some(&Some(300)));
        // Arrivé plus tard : le solde d'avant son premier mouvement, 0.
        assert_eq!(second.values.first(), Some(&Some(0)));
        assert_eq!(second.values.last(), Some(&Some(50)));
        assert!(third.values.iter().all(Option::is_none));

        // `since` borne le début, jamais avant le journal.
        let recent = read(&t.app, Some(now - day / 4)).await.expect("recent");
        assert_eq!(recent.from, now - day / 4);
        assert_eq!(recent.series[0].values.first(), Some(&Some(300)));
        t.close().await;
    }
}
