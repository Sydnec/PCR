//! Le tirage du jour de bout en bout (valeurs de `test/lottery-charms.test.js` en v1) : un gain entre
//! dans le sac et ferme la journée, le jour se compte à Paris, et une panne rend le tirage.

use std::convert::Infallible;

use pcr_core::pokemon::{bag::DISABLED, lottery as rules};

use super::*;
use crate::testing::TestApp;

const ASH: i64 = 1;
/// 23 h 30 à Paris le 27 novembre.
const NOW: &str = "2026-11-27T22:30:00Z";

/// Un hasard figé : `0` gagne le premier lot, `u64::MAX` ne gagne rien.
struct Fixed(u64);

impl rand::TryRng for Fixed {
    type Error = Infallible;

    fn try_next_u32(&mut self) -> Result<u32, Infallible> {
        Ok(u32::try_from(self.0 >> 32).unwrap_or(u32::MAX))
    }

    fn try_next_u64(&mut self) -> Result<u64, Infallible> {
        Ok(self.0)
    }

    fn try_fill_bytes(&mut self, dst: &mut [u8]) -> Result<(), Infallible> {
        dst.fill(self.0.to_le_bytes()[0]);
        Ok(())
    }
}

async fn bag(t: &TestApp) -> i64 {
    t.scalar("SELECT coalesce(sum(count), 0) FROM pokemon_inventory WHERE user_id = 1")
        .await
}

#[tokio::test]
async fn a_win_enters_the_bag_and_closes_the_paris_day() {
    let t = TestApp::new("lottery-win", NOW).await;
    assert!(pending(&t.app, ASH).await.expect("pending"));
    let drawn = play(&t.app, ASH, &mut Fixed(0)).await.expect("drawn");
    let Outcome::Won(prize) = &drawn.outcome else {
        panic!("a prize, got {:?}", drawn.outcome);
    };
    assert_eq!(bag(&t).await, i64::from(prize.quantity));
    // Minuit de Paris, une demi-heure plus tard.
    assert_eq!(drawn.next_at, "2026-11-27T23:00:00Z".parse().expect("time"));
    assert_eq!(
        t.scalar("SELECT last_day = '2026-11-27' AND draws = 1 AND wins = 1 FROM pokemon_lottery")
            .await,
        1
    );
    assert_eq!(t.scalar("SELECT won FROM pokemon_lottery_draws").await, 1);
    assert!(!pending(&t.app, ASH).await.expect("pending"));
    // Le même jour, c'est la règle : déjà joué, rien ne bouge.
    let again = play(&t.app, ASH, &mut Fixed(0)).await.expect("drawn");
    assert_eq!(again.outcome, Outcome::Played);
    assert_eq!(bag(&t).await, i64::from(prize.quantity));
    // Après minuit de Paris, le tirage revient.
    let tomorrow = t.at("2026-11-27T23:00:00Z");
    assert!(pending(&tomorrow, ASH).await.expect("pending"));
    assert_eq!(
        play(&tomorrow, ASH, &mut Fixed(u64::MAX))
            .await
            .expect("drawn")
            .outcome,
        Outcome::Nothing
    );
    assert_eq!(
        t.scalar("SELECT draws * 10 + wins FROM pokemon_lottery")
            .await,
        21
    );
    t.close().await;
}

#[tokio::test]
async fn a_closed_lottery_or_game_is_refused_and_not_pending() {
    let t = TestApp::new("lottery-closed", NOW).await;
    crate::config::set(&t.app, "pokemon.lottery.enabled", "false", 1)
        .await
        .expect("config");
    assert!(!pending(&t.app, ASH).await.expect("pending"));
    assert!(matches!(
        play(&t.app, ASH, &mut Fixed(0)).await,
        Err(UseCaseError::Refused(refusal)) if refusal.text() == rules::CLOSED
    ));
    crate::config::set(&t.app, "pokemon.enabled", "false", 1)
        .await
        .expect("config");
    assert!(matches!(
        play(&t.app, ASH, &mut Fixed(0)).await,
        Err(UseCaseError::Refused(refusal)) if refusal.text() == DISABLED
    ));
    t.close().await;
}

/// Une panne au journal annule tout : la journée reste à jouer, et le lot n'entre pas.
#[tokio::test]
async fn a_failure_gives_the_day_back() {
    let t = TestApp::new("lottery-atomic", NOW).await;
    t.sql(
        "CREATE TRIGGER panne BEFORE INSERT ON pokemon_lottery_draws
         BEGIN SELECT RAISE(ABORT, 'panne'); END;",
    )
    .await;
    assert!(matches!(
        play(&t.app, ASH, &mut Fixed(0)).await,
        Err(UseCaseError::Db(_))
    ));
    assert_eq!(bag(&t).await, 0);
    assert_eq!(t.scalar("SELECT COUNT(*) FROM pokemon_lottery").await, 0);
    assert!(pending(&t.app, ASH).await.expect("pending"));
    t.close().await;
}
