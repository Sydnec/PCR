//! Le parc safari depuis le site : les mêmes cas d'usage que les boutons Discord, leurs refus en 409.

mod common;

use axum::http::StatusCode;
use serde_json::{Value, json};

use common::*;

#[tokio::test]
async fn a_visit_is_bought_played_and_shared_from_the_site() {
    let h = harness("safari-visit").await;
    assert_eq!(
        h.get("/api/safari", None).await.status(),
        StatusCode::UNAUTHORIZED
    );
    let cookie = h.login(MEMBER).await;
    let page = json_of(h.get("/api/safari", Some(&cookie)).await).await;
    assert_eq!(page["visit"], Value::Null);
    assert_eq!(page["offer"]["enabled"], true);

    // Sans points, l'entrée est refusée avec ses chiffres.
    let refused = h.post("/api/safari/buy", &cookie, &json!({})).await;
    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert!(json_of(refused).await["error"].is_string());
    let bad = h
        .post("/api/safari/buy", &cookie, &json!({ "generations": "1" }))
        .await;
    assert_eq!(bad.status(), StatusCode::BAD_REQUEST);

    pcr_app::points::grant_user(&h.app, MEMBER, 100_000)
        .await
        .expect("grant");
    let bought = json_of(h.post("/api/safari/buy", &cookie, &json!({})).await).await;
    assert_eq!(bought["resumed"], false);
    assert_eq!(bought["ticket"], Value::Null);
    let visit = &bought["visit"];
    let token = visit["token"].as_i64().expect("token");
    assert_eq!(visit["finished"], false);
    assert!(visit["encounter"]["probability"].as_f64().is_some());
    let id = visit["id"].as_i64().expect("id");

    let again = json_of(h.post("/api/safari/buy", &cookie, &json!({})).await).await;
    assert_eq!(again["resumed"], true, "une visite en cours se reprend");

    let invalid = h
        .post(
            "/api/safari/action",
            &cookie,
            &json!({ "sessionId": id, "token": token, "action": "DANCE" }),
        )
        .await;
    assert_eq!(invalid.status(), StatusCode::BAD_REQUEST);
    let stale = h
        .post(
            "/api/safari/action",
            &cookie,
            &json!({ "sessionId": id, "token": token + 1, "action": "BALL" }),
        )
        .await;
    assert_eq!(stale.status(), StatusCode::CONFLICT);
    let played = json_of(
        h.post(
            "/api/safari/action",
            &cookie,
            &json!({ "sessionId": id, "token": token, "action": "BALL" }),
        )
        .await,
    )
    .await;
    assert!(played["outcome"].is_string(), "{played}");
    assert!(played["message"].is_string());
    assert_eq!(played["visit"]["actionsLeft"], token - 1);

    // Une visite en cours ne partage pas encore son bilan ; elle passe en direct, une fois.
    let early = h
        .post("/api/safari/share", &cookie, &json!({ "sessionId": id }))
        .await;
    assert_eq!(early.status(), StatusCode::CONFLICT);
    assert_eq!(json_of(early).await["shared"], false);
    let live = h
        .post("/api/safari/live", &cookie, &json!({ "sessionId": id }))
        .await;
    assert_eq!(live.status(), StatusCode::OK, "{}", json_of(live).await);
    let twice = h
        .post("/api/safari/live", &cookie, &json!({ "sessionId": id }))
        .await;
    assert_eq!(twice.status(), StatusCode::CONFLICT);
    assert_eq!(json_of(twice).await["shared"], true);
    let page = json_of(h.get("/api/safari", Some(&cookie)).await).await;
    assert_eq!(page["visit"]["live"], true);
    assert_eq!(page["visit"]["shared"], true);

    // Le direct se clôt sur le bilan : la visite finie reste « en direct ». L'horloge des tests ne
    // bouge pas : le direct est daté d'avant la fin à la main.
    let mut conn = h.app.db.writer().acquire().await.expect("conn");
    sqlx::query("UPDATE pokemon_safari_sessions SET shared_at = shared_at - 1000")
        .execute(&mut *conn)
        .await
        .expect("update");
    drop(conn);
    let last = last_action(&h, &cookie, id).await;
    assert_eq!(last["visit"]["finished"], true, "{last}");
    assert_eq!(last["visit"]["live"], true);
}

/// Joue la dernière action de la visite `id` (un appât, qui ne finit rien d'autre).
async fn last_action(h: &Harness, cookie: &str, id: i64) -> Value {
    let mut conn = h.app.db.writer().acquire().await.expect("conn");
    sqlx::query("UPDATE pokemon_safari_sessions SET actions_left = 1 WHERE id = ?")
        .bind(id)
        .execute(&mut *conn)
        .await
        .expect("update");
    drop(conn);
    json_of(
        h.post(
            "/api/safari/action",
            cookie,
            &json!({ "sessionId": id, "token": 1, "action": "BAIT" }),
        )
        .await,
    )
    .await
}

#[tokio::test]
async fn a_finished_visit_shares_its_recap_once() {
    let h = harness("safari-recap").await;
    let cookie = h.login(MEMBER).await;
    pcr_app::points::grant_user(&h.app, MEMBER, 100_000)
        .await
        .expect("grant");
    let bought = json_of(
        h.post(
            "/api/safari/buy",
            &cookie,
            &json!({ "generations": [1, 300] }),
        )
        .await,
    )
    .await;
    let id = bought["visit"]["id"].as_i64().expect("id");
    let live = h
        .post("/api/safari/share", &cookie, &json!({ "sessionId": id }))
        .await;
    assert_eq!(live.status(), StatusCode::CONFLICT, "pas encore finie");
    let last = last_action(&h, &cookie, id).await;
    assert_eq!(last["visit"]["finished"], true, "{last}");
    assert_eq!(last["visit"]["live"], false);
    let shared = h
        .post("/api/safari/share", &cookie, &json!({ "sessionId": id }))
        .await;
    assert_eq!(shared.status(), StatusCode::OK);
    let twice = h
        .post("/api/safari/share", &cookie, &json!({ "sessionId": id }))
        .await;
    assert_eq!(twice.status(), StatusCode::CONFLICT);
    let twice = json_of(twice).await;
    assert_eq!(twice["shared"], true);
    assert_eq!(
        twice["error"],
        pcr_core::pokemon::safari::text::ALREADY_SHARED
    );
}

#[tokio::test]
async fn a_closed_park_cannot_be_entered() {
    let h = harness("safari-closed").await;
    let cookie = h.login(MEMBER).await;
    let bad = h.post("/api/safari/enter", &cookie, &json!({})).await;
    assert_eq!(bad.status(), StatusCode::BAD_REQUEST);
    let closed = h
        .post("/api/safari/enter", &cookie, &json!({ "parkId": 42 }))
        .await;
    assert_eq!(closed.status(), StatusCode::CONFLICT);
    assert_eq!(
        json_of(closed).await["error"],
        pcr_core::pokemon::safari::text::PARK_CLOSED
    );
}
