//! L'achat de balls spéciales de bout en bout (valeurs de `test/special-balls.test.js` en v1) : le
//! plafond en poche, le quota du jour de Paris, le solde, et une panne qui ne débite rien.

use pcr_core::pokemon::shop as rules;

use super::*;
use crate::testing::TestApp;

const ASH: i64 = 1;
/// La 2ᵉ génération est ouverte : la boutique aussi.
const NOW: &str = "2026-11-27T12:00:00Z";

async fn credit(t: &TestApp, points: i64) {
    t.sql(format!(
        "INSERT INTO points (user_id, balance) VALUES (1, {points})"
    ))
    .await;
}

fn refusal(result: Result<Bought, UseCaseError>) -> String {
    match result {
        Err(UseCaseError::Refused(refusal)) => refusal.text().to_owned(),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

/// L'ouverture de la 3ᵉ génération renchérit la boutique d'elle-même, prix affiché et prix débité.
#[tokio::test]
async fn the_third_generation_raises_the_price_shown_and_paid() {
    let t = TestApp::new("shop-inflation", NOW).await;
    credit(&t, 1000).await;
    for (now, price) in [("2026-12-31T22:59:59Z", 230), ("2026-12-31T23:00:00Z", 250)] {
        let app = t.at(now);
        let shown = view(&app, ASH).await.expect("view");
        assert_eq!(shown.balls[0].price, price);
        let bought = buy(&app, ASH, "appat", 1).await.expect("bought");
        assert_eq!(bought.cost, i64::from(price));
    }
    t.close().await;
}

#[tokio::test]
async fn a_purchase_debits_delivers_and_counts_against_both_limits() {
    let t = TestApp::new("shop-buy", NOW).await;
    credit(&t, 100_000).await;
    let price = i64::from(
        t.app
            .game_config()
            .pokemon
            .capture
            .special_balls
            .appat
            .price,
    );
    let bought = buy(&t.app, ASH, "appat", 3).await.expect("bought");
    assert_eq!((bought.quantity, bought.cost), (3, 3 * price));
    assert_eq!(
        points::balance(&t.app.db, ASH).await.expect("balance"),
        100_000 - 3 * price
    );
    let view = view(&t.app, ASH).await.expect("view");
    let appat = view
        .balls
        .iter()
        .find(|ball| ball.key == "appat")
        .expect("appât");
    assert_eq!((appat.held, appat.bought_today), (3, 3));
    assert_eq!(
        view.resets_at,
        "2026-11-27T23:00:00Z".parse().expect("time")
    );
    assert_eq!(
        t.scalar("SELECT sum(cost) FROM pokemon_shop_purchases")
            .await,
        3 * price
    );

    // Le plafond en poche (10), puis le quota du jour (10), même la poche vidée.
    assert_eq!(
        refusal(buy(&t.app, ASH, "appat", 8).await),
        rules::pocket_full(3, 10, 8)
    );
    buy(&t.app, ASH, "appat", 7).await.expect("bought");
    t.sql("DELETE FROM pokemon_ball_units").await;
    assert_eq!(
        refusal(buy(&t.app, ASH, "appat", 1).await),
        rules::daily_full(10, 10, 1)
    );
    // Le lendemain à Paris, le quota repart.
    let tomorrow = t.at("2026-11-27T23:00:00Z");
    buy(&tomorrow, ASH, "appat", 1).await.expect("bought");
    t.close().await;
}

#[tokio::test]
async fn a_purchase_is_refused_without_the_points_a_ball_or_a_quantity() {
    let t = TestApp::new("shop-refusals", NOW).await;
    credit(&t, 100).await;
    let price = i64::from(
        t.app
            .game_config()
            .pokemon
            .capture
            .special_balls
            .appat
            .price,
    );
    assert_eq!(
        refusal(buy(&t.app, ASH, "appat", 2).await),
        rules::too_expensive(2 * price, 100)
    );
    // Rien n'a été réservé : le quota du jour est intact.
    assert_eq!(t.scalar("SELECT COUNT(*) FROM pokemon_shop_daily").await, 0);
    assert_eq!(
        refusal(buy(&t.app, ASH, "poke", 1).await),
        rules::NOT_FOR_SALE
    );
    assert_eq!(
        refusal(buy(&t.app, ASH, "appat", 0).await),
        rules::BAD_QUANTITY
    );
    // La 1ʳᵉ génération seule : la boutique est fermée.
    let october = t.at("2026-10-01T12:00:00Z");
    assert_eq!(
        refusal(buy(&october, ASH, "appat", 1).await),
        rules::NOT_FOR_SALE
    );
    assert!(view(&october, ASH).await.expect("view").balls.is_empty());
    t.close().await;
}

/// Une panne à la livraison annule tout : ni points débités, ni quota pris, ni balls.
#[tokio::test]
async fn a_failed_delivery_debits_nothing() {
    let t = TestApp::new("shop-atomic", NOW).await;
    credit(&t, 100_000).await;
    t.sql(
        "CREATE TRIGGER panne BEFORE INSERT ON pokemon_ball_units
         BEGIN SELECT RAISE(ABORT, 'panne'); END;",
    )
    .await;
    assert!(matches!(
        buy(&t.app, ASH, "appat", 2).await,
        Err(UseCaseError::Db(_))
    ));
    assert_eq!(
        points::balance(&t.app.db, ASH).await.expect("balance"),
        100_000
    );
    assert_eq!(t.scalar("SELECT COUNT(*) FROM pokemon_shop_daily").await, 0);
    t.close().await;
}
