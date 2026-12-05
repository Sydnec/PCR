//! La revente de bout en bout (valeurs de `test/economy.test.js` en v1) : ce qui part, ce qui reste,
//! les refus avec leurs chiffres, et une panne provoquée qui ne vend rien.

use pcr_core::pokemon::{bag::DISABLED, sell as rules};

use super::*;
use crate::testing::TestApp;

const ASH: i64 = 1;
const MISTY: i64 = 2;
const NOW: &str = "2026-11-27T12:00:00Z";
const PIDGEY: u16 = 16;
const MEWTWO: u16 = 150;

async fn give(t: &TestApp, id: i64, user: i64, species: u16, extra: &str) {
    let (locked, sterile, shiny, obtained) = match extra {
        "locked" => (1, 0, 0, id),
        "sterile" => (0, 1, 0, id),
        "shiny" => (0, 0, 1, id),
        _ => (0, 0, 0, id),
    };
    t.sql(format!(
        "INSERT INTO pokemon_owned (id, user_id, species_id, is_shiny, sex, origin, sterile, locked,
                                    obtained_at)
         VALUES ({id}, {user}, {species}, {shiny}, 'M', 'capture', {sterile}, {locked}, {obtained})"
    ))
    .await;
}

async fn ids(t: &TestApp, user: i64) -> String {
    let mut conn = t.app.db.reader().acquire().await.expect("conn");
    sqlx_ids(&mut conn, user).await
}

async fn sqlx_ids(conn: &mut pcr_db::Conn, user: i64) -> String {
    let rows = boxes::page(conn, user, None, 0, 100).await.expect("page");
    let mut ids: Vec<i64> = rows.into_iter().map(|row| row.id).collect();
    ids.sort_unstable();
    ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

async fn balance(t: &TestApp, user: i64) -> i64 {
    points::balance(&t.app.db, user).await.expect("balance")
}

fn refusal(result: Result<Sold, UseCaseError>) -> String {
    match result {
        Err(UseCaseError::Refused(refusal)) => refusal.text().to_owned(),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[tokio::test]
async fn an_individual_sells_alone_unless_locked_last_or_someone_else_s() {
    let t = TestApp::new("sell-individual", NOW).await;
    give(&t, 1, ASH, PIDGEY, "").await;
    give(&t, 2, ASH, PIDGEY, "locked").await;
    give(&t, 3, ASH, PIDGEY, "").await;
    give(&t, 9, MISTY, PIDGEY, "").await;
    give(&t, 10, MISTY, PIDGEY, "").await;
    let price = i64::from(t.app.game_config().pokemon.sell.by_rarity.commun);

    let sold = individual(&t.app, ASH, 1).await.expect("sold");
    assert_eq!(
        (sold.what.as_str(), sold.points),
        ("**1× Roucool ♂**", price)
    );
    assert_eq!(ids(&t, ASH).await, "2,3");
    assert_eq!(balance(&t, ASH).await, price);
    assert_eq!(
        t.scalar("SELECT points FROM pokemon_sales WHERE user_id = 1")
            .await,
        price
    );

    assert_eq!(refusal(individual(&t.app, ASH, 2).await), rules::locked(2));
    assert_eq!(
        individual(&t.app, ASH, 3).await.expect("sold").points,
        price
    );
    // Le verrouillé reste seul : il est le dernier, même déverrouillé.
    t.sql("UPDATE pokemon_owned SET locked = 0 WHERE id = 2")
        .await;
    assert_eq!(refusal(individual(&t.app, ASH, 2).await), rules::kept(2));
    assert_eq!(refusal(individual(&t.app, ASH, 9).await), rules::kept(9));
    assert_eq!(ids(&t, MISTY).await, "9,10");
    t.close().await;
}

#[tokio::test]
async fn shinies_do_not_sell_legendaries_included() {
    let t = TestApp::new("sell-priceless", NOW).await;
    give(&t, 1, ASH, PIDGEY, "shiny").await;
    give(&t, 2, ASH, PIDGEY, "shiny").await;
    give(&t, 3, ASH, MEWTWO, "shiny").await;
    give(&t, 4, ASH, MEWTWO, "shiny").await;
    assert_eq!(
        refusal(individual(&t.app, ASH, 1).await),
        rules::not_for_sale("Roucool")
    );
    assert_eq!(
        refusal(individual(&t.app, ASH, 3).await),
        rules::not_for_sale("Mewtwo")
    );
    assert_eq!(ids(&t, ASH).await, "1,2,3,4");
    t.close().await;
}

/// v1.22.2 : un légendaire en double se revend, mais il arrive verrouillé, et seul le verrou le
/// protège d'un clic.
#[tokio::test]
async fn a_spare_legendary_sells_once_unlocked() {
    let t = TestApp::new("sell-legendary", NOW).await;
    give(&t, 1, ASH, MEWTWO, "locked").await;
    give(&t, 2, ASH, MEWTWO, "locked").await;
    assert_eq!(refusal(individual(&t.app, ASH, 2).await), rules::locked(2));
    t.sql("UPDATE pokemon_owned SET locked = 0 WHERE id = 2")
        .await;
    let sold = individual(&t.app, ASH, 2).await.expect("sold");
    assert_eq!(
        sold.points,
        i64::from(t.app.game_config().pokemon.sell.by_rarity.legendaire)
    );
    assert_eq!(ids(&t, ASH).await, "1");
    t.close().await;
}

#[tokio::test]
async fn a_lot_sells_sterile_then_newest_first_and_keeps_one() {
    let t = TestApp::new("sell-group", NOW).await;
    give(&t, 1, ASH, PIDGEY, "").await;
    give(&t, 9, ASH, PIDGEY, "").await;
    give(&t, 5, ASH, PIDGEY, "sterile").await;
    let sold = group(&t.app, ASH, PIDGEY, 2).await.expect("sold");
    assert_eq!(sold.what, "**2× Roucool**");
    assert_eq!(ids(&t, ASH).await, "1", "il reste le plus ancien");
    assert_eq!(
        refusal(group(&t.app, ASH, PIDGEY, 1).await),
        rules::not_enough("Roucool", 1, 0, 0, 1)
    );
    give(&t, 20, ASH, PIDGEY, "locked").await;
    give(&t, 21, ASH, PIDGEY, "locked").await;
    assert_eq!(
        refusal(group(&t.app, ASH, PIDGEY, 2).await),
        rules::not_enough("Roucool", 3, 1, 2, 2)
    );
    assert_eq!(
        refusal(group(&t.app, ASH, PIDGEY, 0).await),
        rules::BAD_QUANTITY
    );
    t.close().await;
}

#[tokio::test]
async fn items_sell_at_the_catalogue_price() {
    let t = TestApp::new("sell-item", NOW).await;
    t.sql(
        "INSERT INTO pokemon_inventory (user_id, item_key, count) VALUES (1, 'pepite', 2),
                                                                         (1, 'ball_master', 1);",
    )
    .await;
    let config = t.app.game_config();
    let nugget = pcr_core::pokemon::items::get(&config.pokemon, "pepite").expect("pépite");
    let sold = item(&t.app, ASH, "pepite", 2).await.expect("sold");
    assert_eq!(sold.points, 2 * i64::from(nugget.sell_value()));
    assert_eq!(balance(&t, ASH).await, sold.points);
    assert_eq!(
        refusal(item(&t.app, ASH, "pepite", 1).await),
        rules::missing_items(1, nugget.emoji, nugget.label)
    );
    let master = pcr_core::pokemon::items::get(&config.pokemon, "ball_master").expect("master");
    assert_eq!(
        refusal(item(&t.app, ASH, "ball_master", 1).await),
        rules::not_for_sale(master.label)
    );
    assert_eq!(
        refusal(item(&t.app, ASH, "inconnu", 1).await),
        rules::UNKNOWN_ITEM
    );
    crate::config::set(&t.app, "pokemon.enabled", "false", 1)
        .await
        .expect("config");
    assert_eq!(refusal(item(&t.app, ASH, "pepite", 1).await), DISABLED);
    t.close().await;
}

/// Un crédit qui échoue annule tout : le Pokémon reste, l'objet aussi, et rien n'est crédité.
#[tokio::test]
async fn a_failed_credit_sells_nothing() {
    let t = TestApp::new("sell-atomic", NOW).await;
    give(&t, 1, ASH, PIDGEY, "").await;
    give(&t, 2, ASH, PIDGEY, "").await;
    t.sql(
        "INSERT INTO pokemon_inventory (user_id, item_key, count) VALUES (1, 'pepite', 2);
         CREATE TRIGGER panne BEFORE INSERT ON points_log
         BEGIN SELECT RAISE(ABORT, 'panne'); END;",
    )
    .await;
    assert!(matches!(
        individual(&t.app, ASH, 1).await,
        Err(UseCaseError::Db(_))
    ));
    assert!(matches!(
        item(&t.app, ASH, "pepite", 1).await,
        Err(UseCaseError::Db(_))
    ));
    assert_eq!(ids(&t, ASH).await, "1,2");
    assert_eq!(
        t.scalar("SELECT count FROM pokemon_inventory WHERE item_key = 'pepite'")
            .await,
        2
    );
    assert_eq!(balance(&t, ASH).await, 0);
    assert_eq!(t.scalar("SELECT COUNT(*) FROM pokemon_sales").await, 0);
    t.close().await;
}

#[tokio::test]
async fn a_quote_refuses_before_the_confirmation_what_the_sale_would() {
    let t = TestApp::new("sell-quote", NOW).await;
    give(&t, 1, ASH, PIDGEY, "").await;
    give(&t, 2, ASH, PIDGEY, "locked").await;
    give(&t, 3, ASH, MEWTWO, "shiny").await;
    give(&t, 4, ASH, MEWTWO, "shiny").await;
    give(&t, 5, ASH, 19, "").await;
    let price = i64::from(t.app.game_config().pokemon.sell.by_rarity.commun);
    assert_eq!(quote(&t.app, ASH, 1).await.expect("quote"), price);
    let refused = |result: Result<i64, UseCaseError>| match result {
        Err(UseCaseError::Refused(refusal)) => refusal.text().to_owned(),
        other => panic!("expected a refusal, got {other:?}"),
    };
    assert_eq!(refused(quote(&t.app, ASH, 2).await), rules::locked(2));
    assert_eq!(
        refused(quote(&t.app, ASH, 3).await),
        rules::not_for_sale("Mewtwo")
    );
    assert_eq!(
        refused(quote(&t.app, ASH, 5).await),
        rules::kept(5),
        "le dernier Rattata"
    );
    assert_eq!(refused(quote(&t.app, MISTY, 1).await), rules::kept(1));
    assert_eq!(
        t.scalar("SELECT COUNT(*) FROM pokemon_owned").await,
        5,
        "rien n'est écrit"
    );
    t.close().await;
}

#[tokio::test]
async fn an_item_quantity_must_be_positive() {
    let t = TestApp::new("sell-item-quantity", NOW).await;
    t.sql("INSERT INTO pokemon_inventory (user_id, item_key, count) VALUES (1, 'pepite', 2);")
        .await;
    assert_eq!(
        refusal(item(&t.app, ASH, "pepite", 0).await),
        rules::BAD_ITEM_QUANTITY
    );
    assert_eq!(
        refusal(item(&t.app, ASH, "pepite", -1).await),
        rules::BAD_ITEM_QUANTITY
    );
    t.close().await;
}

#[tokio::test]
async fn a_lot_keeps_what_sold_before_a_failure_and_stops_there() {
    let t = TestApp::new("sell-many", NOW).await;
    for id in 1..=4 {
        give(&t, id, ASH, PIDGEY, if id == 2 { "locked" } else { "" }).await;
    }
    give(&t, 9, MISTY, PIDGEY, "").await;
    // La panne frappe après la première vente : #1 part, le reste du lot n'est pas tenté.
    t.sql(
        "CREATE TRIGGER panne BEFORE INSERT ON points_log
         WHEN (SELECT COUNT(*) FROM pokemon_sales) >= 1
         BEGIN SELECT RAISE(ABORT, 'panne'); END;",
    )
    .await;
    let report = many(&t.app, ASH, &[9, 1, 2, 1, 3]).await;
    assert_eq!(report.sold, [1]);
    assert!(report.failed);
    assert_eq!(
        report.refused,
        [
            (9, "❌ Le Pokémon #9 n'est pas dans cette boîte.".to_owned()),
            (2, rules::locked(2)),
            (3, rules::not_sold(3)),
        ]
    );
    assert_eq!(report.points, balance(&t, ASH).await);
    assert_eq!(ids(&t, ASH).await, "2,3,4");
    t.close().await;
}

#[tokio::test]
async fn a_lot_quote_keeps_the_last_locked_and_others_out() {
    let t = TestApp::new("sell-quote-many", NOW).await;
    give(&t, 1, ASH, PIDGEY, "").await;
    give(&t, 2, ASH, PIDGEY, "").await;
    give(&t, 3, ASH, PIDGEY, "locked").await;
    give(&t, 4, ASH, MEWTWO, "").await;
    give(&t, 9, MISTY, PIDGEY, "").await;
    let price = i64::from(t.app.game_config().pokemon.sell.by_rarity.commun);
    // Trois Roucool dont un verrouillé : les deux libres partent, le verrouillé reste.
    assert_eq!(
        quote_many(&t.app, ASH, &[1, 2, 3, 9]).await.expect("quote"),
        (2 * price, 2)
    );
    // Seul de son espèce, Mewtwo reste ; un numéro répété ne compte qu'une fois.
    assert_eq!(
        quote_many(&t.app, ASH, &[4, 1, 1]).await.expect("quote"),
        (price, 1)
    );
    // Rien n'a été écrit.
    assert_eq!(ids(&t, ASH).await, "1,2,3,4");
}
