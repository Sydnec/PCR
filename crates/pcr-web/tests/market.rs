//! La revente, la boutique et la vitrine depuis le site : leurs formes, leurs refus et leurs 400.

mod common;

use axum::http::StatusCode;
use serde_json::{Value, json};

use common::*;

async fn sql(h: &Harness, sql: String) {
    let mut conn = h.app.db.writer().acquire().await.expect("conn");
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
        .execute(&mut *conn)
        .await
        .expect("sql");
}

async fn give(h: &Harness, id: i64, user: i64, locked: bool) {
    let locked = i64::from(locked);
    sql(
        h,
        format!(
            "INSERT INTO pokemon_owned (id, user_id, species_id, origin, locked, obtained_at)
             VALUES ({id}, {user}, 16, 'capture', {locked}, {id})"
        ),
    )
    .await;
}

async fn error_of(response: axum::response::Response, status: StatusCode) -> Value {
    assert_eq!(response.status(), status);
    json_of(response).await["error"].clone()
}

#[tokio::test]
async fn pokemon_and_items_sell_from_the_site() {
    let h = harness("market-sell").await;
    let cookie = h.login(MEMBER).await;
    for id in 1..=4 {
        give(&h, id, MEMBER, id == 2).await;
    }
    give(&h, 9, ADMIN, false).await;

    for (body, error) in [
        (json!({ "pokemonId": 0 }), "Pokémon : pokemonId invalide."),
        (json!({ "pokemonId": "x" }), "Pokémon : pokemonId invalide."),
        (json!({ "speciesId": 9999 }), "Pokémon : espèce inconnue."),
    ] {
        let response = h.post("/api/me/sell", &cookie, &body).await;
        assert_eq!(
            error_of(response, StatusCode::BAD_REQUEST).await,
            error,
            "{body}"
        );
    }
    let theirs = h
        .post("/api/me/sell", &cookie, &json!({ "pokemonId": 9 }))
        .await;
    assert_eq!(
        error_of(theirs, StatusCode::NOT_FOUND).await,
        "Le Pokémon #9 n'est pas dans cette boîte."
    );
    let locked = h
        .post("/api/me/sell", &cookie, &json!({ "pokemonId": 2 }))
        .await;
    assert_eq!(
        error_of(locked, StatusCode::CONFLICT).await,
        "Le Pokémon #2 est verrouillé 🛡️ : déverrouille-le depuis sa fiche pour le revendre."
    );

    let one = json_of(
        h.post("/api/me/sell", &cookie, &json!({ "pokemonId": 1 }))
            .await,
    )
    .await;
    assert_eq!(one["sold"], 1);
    assert!(one["unit"].as_i64().expect("unit") > 0);
    assert_eq!(one["points"], one["unit"]);

    // Restent #2 (verrouillé), #3 et #4 : un groupe de 5 ne passe pas, de 1 si.
    let group = h
        .post(
            "/api/me/sell",
            &cookie,
            &json!({ "speciesId": 16, "quantity": "5" }),
        )
        .await;
    assert_eq!(group.status(), StatusCode::CONFLICT);
    let group = json_of(
        h.post(
            "/api/me/sell",
            &cookie,
            &json!({ "speciesId": "16", "quantity": 1 }),
        )
        .await,
    )
    .await;
    assert_eq!(group["sold"], 1);

    let missing = h.post("/api/me/sell-item", &cookie, &json!({})).await;
    assert_eq!(
        error_of(missing, StatusCode::BAD_REQUEST).await,
        "Objet manquant."
    );
    let unknown = h
        .post("/api/me/sell-item", &cookie, &json!({ "key": "nope" }))
        .await;
    assert_eq!(
        error_of(unknown, StatusCode::CONFLICT).await,
        "Objet inconnu."
    );
    sql(
        &h,
        format!(
            "INSERT INTO pokemon_inventory (user_id, item_key, count) VALUES ({MEMBER}, 'pepite', 3)"
        ),
    )
    .await;
    let items = json_of(
        h.post(
            "/api/me/sell-item",
            &cookie,
            &json!({ "key": "pepite", "quantity": 2 }),
        )
        .await,
    )
    .await;
    assert_eq!(items["sold"], 2);
    assert_eq!(
        items["points"].as_i64(),
        items["unit"].as_i64().map(|unit| unit * 2)
    );
}

#[tokio::test]
async fn a_lot_sells_what_it_can_and_says_why_the_rest_stays() {
    let h = harness("market-sell-many").await;
    let cookie = h.login(MEMBER).await;
    for id in 1..=3 {
        give(&h, id, MEMBER, id == 2).await;
    }
    give(&h, 9, ADMIN, false).await;
    let bad = h
        .post("/api/me/sell-many", &cookie, &json!({ "pokemonIds": [0] }))
        .await;
    assert_eq!(
        error_of(bad, StatusCode::BAD_REQUEST).await,
        "pokemonIds : une liste de Pokémon."
    );
    let report = json_of(
        h.post(
            "/api/me/sell-many",
            &cookie,
            &json!({ "pokemonIds": [1, 2, 9, 1, 3] }),
        )
        .await,
    )
    .await;
    // #1 part, #2 est verrouillé, #9 n'est pas à lui, le doublon de #1 ne compte pas, et #3 part :
    // le verrouillé #2 reste, l'espèce garde un exemplaire.
    assert_eq!(report["sold"], json!([1, 3]));
    assert_eq!(report["failed"], false);
    assert_eq!(report["refused"][0]["id"], 2);
    assert_eq!(
        report["refused"][1],
        json!({ "id": 9, "reason": "Le Pokémon #9 n'est pas dans cette boîte." })
    );
    assert!(report["points"].as_i64().expect("points") > 0);
}

#[tokio::test]
async fn the_shop_answers_a_refusal_with_the_shop() {
    let h = harness("market-shop").await;
    let cookie = h.login(MEMBER).await;
    for (body, error) in [
        (json!({}), "ball manquante."),
        (
            json!({ "ball": "appat", "quantity": 0 }),
            "quantity invalide.",
        ),
        (
            json!({ "ball": "appat", "quantity": "2" }),
            "quantity invalide.",
        ),
    ] {
        let response = h.post("/api/shop/buy", &cookie, &body).await;
        assert_eq!(
            error_of(response, StatusCode::BAD_REQUEST).await,
            error,
            "{body}"
        );
    }
    let refused = h
        .post("/api/shop/buy", &cookie, &json!({ "ball": "nope" }))
        .await;
    assert_eq!(refused.status(), StatusCode::OK);
    let refused = json_of(refused).await;
    assert_eq!(refused["ok"], false);
    assert_eq!(refused["partial"], false);
    assert_eq!(refused["bought"], 0);
    assert_eq!(refused["message"], "Cette ball n'est pas en vente.");
    assert!(refused["balls"].is_array());
}

#[tokio::test]
async fn the_showcase_is_arranged_from_the_site() {
    let h = harness("market-showcase").await;
    let cookie = h.login(MEMBER).await;
    for id in 1..=3 {
        give(&h, id, MEMBER, false).await;
    }
    give(&h, 9, ADMIN, false).await;
    for (body, error) in [
        (json!({ "shown": true }), "pokemonId invalide."),
        (json!({ "pokemonId": 1 }), "shown : true ou false."),
        (
            json!({ "pokemonId": 1, "shown": true, "place": 0 }),
            "place : un entier à partir de 1.",
        ),
    ] {
        let response = h.post("/api/me/showcase", &cookie, &body).await;
        assert_eq!(
            error_of(response, StatusCode::BAD_REQUEST).await,
            error,
            "{body}"
        );
    }
    let expose = |id: i64, place: Option<i64>| {
        let mut body = json!({ "pokemonId": id, "shown": true });
        if let Some(place) = place {
            body["place"] = json!(place);
        }
        body
    };
    h.post("/api/me/showcase", &cookie, &expose(1, None)).await;
    h.post("/api/me/showcase", &cookie, &expose(2, None)).await;
    let placed = json_of(
        h.post("/api/me/showcase", &cookie, &expose(3, Some(1)))
            .await,
    )
    .await;
    assert_eq!(placed["mine"], true);
    let order = |showcase: &Value| -> Vec<i64> {
        showcase["pokemon"]
            .as_array()
            .expect("pokemon")
            .iter()
            .filter_map(|pokemon| pokemon["id"].as_i64())
            .collect()
    };
    assert_eq!(order(&placed), [3, 1, 2]);

    let twice = h.post("/api/me/showcase", &cookie, &expose(1, None)).await;
    assert_eq!(
        error_of(twice, StatusCode::CONFLICT).await,
        "Le Pokémon #1 est déjà dans ta vitrine."
    );
    let theirs = h.post("/api/me/showcase", &cookie, &expose(9, None)).await;
    assert_eq!(
        error_of(theirs, StatusCode::CONFLICT).await,
        "Le Pokémon #9 n'est pas dans ta boîte."
    );
    let ordered = json_of(
        h.post(
            "/api/me/showcase/order",
            &cookie,
            &json!({ "order": [2, 3, 1, 9] }),
        )
        .await,
    )
    .await;
    assert_eq!(order(&ordered), [2, 3, 1]);
    let bad = h
        .post("/api/me/showcase/order", &cookie, &json!({ "order": [] }))
        .await;
    assert_eq!(bad.status(), StatusCode::BAD_REQUEST);

    let withdrawn = json_of(
        h.post(
            "/api/me/showcase",
            &cookie,
            &json!({ "pokemonId": 3, "shown": false }),
        )
        .await,
    )
    .await;
    assert_eq!(order(&withdrawn), [2, 1]);
    let again = h
        .post(
            "/api/me/showcase",
            &cookie,
            &json!({ "pokemonId": 3, "shown": false }),
        )
        .await;
    assert_eq!(
        error_of(again, StatusCode::CONFLICT).await,
        "Le Pokémon #3 n'est pas dans ta vitrine."
    );
}
