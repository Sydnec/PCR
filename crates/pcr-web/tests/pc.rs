//! La boîte PC du site : la lire, ranger, verrouiller, surnommer ; ses refus et ses 400.

mod common;

use axum::http::StatusCode;
use serde_json::{Value, json};

use common::*;

async fn give(h: &Harness, id: i64, user: i64) {
    let mut conn = h.app.db.writer().acquire().await.expect("conn");
    sqlx::query(
        "INSERT INTO pokemon_owned (id, user_id, species_id, origin, obtained_at)
         VALUES (?, ?, 16, 'capture', ?)",
    )
    .bind(id)
    .bind(user)
    .bind(id)
    .execute(&mut *conn)
    .await
    .expect("give");
}

#[tokio::test]
async fn the_pc_is_read_and_arranged_from_the_site() {
    let h = harness("pc-site").await;
    assert_eq!(
        h.get("/api/me/pc", None).await.status(),
        StatusCode::UNAUTHORIZED
    );
    let cookie = h.login(MEMBER).await;
    give(&h, 1, MEMBER).await;
    give(&h, 2, MEMBER).await;
    give(&h, 3, ADMIN).await;
    let pc = json_of(h.get("/api/me/pc", Some(&cookie)).await).await;
    assert_eq!(pc["boxes"].as_array().expect("boxes").len(), 8);
    assert_eq!(pc["boxes"][0]["defaultName"], "Boîte 1");
    assert_eq!(pc["pokemon"][1]["id"], 2);
    assert_eq!(pc["pokemon"][1]["pos"], 1);

    let bad = h
        .post("/api/me/pc/move", &cookie, &json!({ "pokemonId": 1 }))
        .await;
    assert_eq!(bad.status(), StatusCode::BAD_REQUEST);
    let moved = json_of(
        h.post(
            "/api/me/pc/move",
            &cookie,
            &json!({ "pokemonId": 1, "pos": 1 }),
        )
        .await,
    )
    .await;
    assert_eq!(
        moved["pokemon"][0]["id"], 2,
        "l'occupant a pris la place quittée"
    );
    let theirs = h
        .post(
            "/api/me/pc/move",
            &cookie,
            &json!({ "pokemonId": 3, "pos": 4 }),
        )
        .await;
    assert_eq!(theirs.status(), StatusCode::CONFLICT);
    assert_eq!(
        json_of(theirs).await["error"],
        "Le Pokémon #3 n'est pas à toi."
    );

    let lot = json_of(
        h.post(
            "/api/me/pc/move-many",
            &cookie,
            &json!({ "pokemonIds": [1, 2], "box": 2 }),
        )
        .await,
    )
    .await;
    assert_eq!(
        (lot["moved"].clone(), lot["skipped"].clone()),
        (json!(2), json!(0))
    );
    let invalid = h
        .post(
            "/api/me/pc/move-many",
            &cookie,
            &json!({ "pokemonIds": [1], "box": null }),
        )
        .await;
    assert_eq!(invalid.status(), StatusCode::BAD_REQUEST);

    let named = json_of(
        h.post(
            "/api/me/pc/boxes/2/name",
            &cookie,
            &json!({ "name": " Eau " }),
        )
        .await,
    )
    .await;
    assert_eq!(named, json!({ "name": "Eau", "custom": true }));
    let archived = json_of(
        h.post(
            "/api/me/pc/boxes/2/archive",
            &cookie,
            &json!({ "archived": true }),
        )
        .await,
    )
    .await;
    assert_eq!(archived["boxes"][2]["archived"], true);
    let empty = h
        .post(
            "/api/me/pc/boxes/0/archive",
            &cookie,
            &json!({ "archived": true }),
        )
        .await;
    assert_eq!(empty.status(), StatusCode::CONFLICT);
    let moved = json_of(
        h.post("/api/me/pc/boxes/2/move", &cookie, &json!({ "to": 0 }))
            .await,
    )
    .await;
    assert_eq!(moved["boxes"][0]["name"], "Eau");
}

#[tokio::test]
async fn locks_and_nicknames_only_touch_ones_own_box() {
    let h = harness("pc-lock").await;
    let cookie = h.login(MEMBER).await;
    give(&h, 1, MEMBER).await;
    give(&h, 2, MEMBER).await;
    give(&h, 3, ADMIN).await;
    let locked = json_of(
        h.post(
            "/api/me/pokemon/1/lock",
            &cookie,
            &json!({ "locked": true }),
        )
        .await,
    )
    .await;
    assert_eq!(locked, json!({ "id": 1, "locked": true }));
    let theirs = h
        .post(
            "/api/me/pokemon/3/lock",
            &cookie,
            &json!({ "locked": true }),
        )
        .await;
    assert_eq!(theirs.status(), StatusCode::NOT_FOUND);
    let bad = h
        .post("/api/me/pokemon/1/lock", &cookie, &json!({ "locked": 1 }))
        .await;
    assert_eq!(bad.status(), StatusCode::BAD_REQUEST);
    let many = json_of(
        h.post(
            "/api/me/pokemon/lock-many",
            &cookie,
            &json!({ "pokemonIds": [1, 2, 3], "locked": false }),
        )
        .await,
    )
    .await;
    assert_eq!(many, json!({ "locked": false, "changed": 2, "skipped": 1 }));
    let bad = h
        .post(
            "/api/me/pokemon/lock-many",
            &cookie,
            &json!({ "pokemonIds": [], "locked": false }),
        )
        .await;
    assert_eq!(bad.status(), StatusCode::BAD_REQUEST);

    let named = json_of(
        h.post(
            "/api/me/pokemon/1/nickname",
            &cookie,
            &json!({ "nickname": "  Pipou " }),
        )
        .await,
    )
    .await;
    assert_eq!(named, json!({ "nickname": "Pipou" }));
    let cleared = json_of(
        h.post("/api/me/pokemon/1/nickname", &cookie, &json!({}))
            .await,
    )
    .await;
    assert_eq!(cleared["nickname"], Value::Null);
    let theirs = h
        .post(
            "/api/me/pokemon/3/nickname",
            &cookie,
            &json!({ "nickname": "x" }),
        )
        .await;
    assert_eq!(theirs.status(), StatusCode::CONFLICT);
}
