//! Les quêtes depuis le site : il faut une session, et rien ne se réclame avant d'être fini.

mod common;

use axum::http::StatusCode;
use serde_json::json;

use common::*;

#[tokio::test]
async fn quests_need_a_session_and_something_finished() {
    let h = harness("quests").await;
    assert_eq!(
        h.get("/api/me/quests", None).await.status(),
        StatusCode::UNAUTHORIZED
    );
    let member = h.login(MEMBER).await;
    let view = json_of(h.get("/api/me/quests", Some(&member)).await).await;
    assert_eq!(view["claimable"], json!(0));
    let boards = view["boards"].as_array().expect("boards");
    assert_eq!(boards.len(), 2);
    for board in boards {
        assert_eq!(board["quests"].as_array().expect("quests").len(), 3);
    }
    let refused = h.post("/api/me/quests", &member, &json!({})).await;
    assert!(refused.status().is_client_error());
}
