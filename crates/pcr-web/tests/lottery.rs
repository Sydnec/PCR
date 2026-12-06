//! La loterie du jour depuis le site : il faut une session, et le tirage ne se joue qu'une fois par
//! jour, comme le bouton du Centre.

mod common;

use axum::http::StatusCode;
use serde_json::json;

use common::*;

#[tokio::test]
async fn lottery_plays_once_a_day() {
    let h = harness("lottery-once").await;
    assert_eq!(
        h.get("/api/me/lottery", None).await.status(),
        StatusCode::UNAUTHORIZED
    );
    let member = h.login(MEMBER).await;
    let before = json_of(h.get("/api/me/lottery", Some(&member)).await).await;
    assert_eq!(before["pending"], json!(true));

    let first = h.post("/api/me/lottery", &member, &json!({})).await;
    assert_eq!(first.status(), StatusCode::OK);
    let first = json_of(first).await;
    assert!(matches!(first["status"].as_str(), Some("won" | "nothing")));
    assert!(first["nextAt"].is_i64());

    let again = json_of(h.post("/api/me/lottery", &member, &json!({})).await).await;
    assert_eq!(again["status"], json!("played"));
    assert_eq!(
        again["message"],
        json!("Tu as déjà tenté ta chance aujourd'hui.")
    );
    let after = json_of(h.get("/api/me/lottery", Some(&member)).await).await;
    assert_eq!(after["pending"], json!(false));
}
