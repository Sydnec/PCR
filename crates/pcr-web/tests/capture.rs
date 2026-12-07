//! L'onglet Capture du site : l'apparition vue par un dresseur, avec les chiffres des boutons Discord.

mod common;

use axum::http::StatusCode;
use pcr_db::pokemon::spawn::{NewSpawn, insert};
use serde_json::{Value, json};

use common::*;

#[tokio::test]
async fn the_capture_tab_shows_the_spawn_with_its_chances() {
    let h = harness("capture-spawn").await;
    assert_eq!(
        h.get("/api/spawn", None).await.status(),
        StatusCode::UNAUTHORIZED
    );
    let cookie = h.login(MEMBER).await;
    let empty = json_of(h.get("/api/spawn", Some(&cookie)).await).await;
    assert_eq!(empty["spawn"], Value::Null);
    assert_eq!(empty["safari"]["enabled"], true);
    assert_eq!(empty["wallet"]["balance"], 0);

    let mut conn = h.app.db.writer().acquire().await.expect("conn");
    let spawned_at = h.app.clock.now_ms();
    let id = insert(
        &mut conn,
        &NewSpawn {
            species_id: 25,
            is_shiny: false,
            charm_shiny: false,
            catch_rate: 190,
            rarity: "PEU_COMMUN",
            held_item: Some("pepite"),
            sex: Some("F"),
            form: None,
            spawned_at,
            flees_at: spawned_at + 3_600_000,
            announcement: None,
            pings_role: false,
        },
    )
    .await
    .expect("spawn");
    drop(conn);
    let page = json_of(h.get("/api/spawn", Some(&cookie)).await).await;
    let spawn = &page["spawn"];
    assert_eq!(spawn["id"], id);
    assert_eq!(spawn["rarityLabel"], "Peu commun");
    assert_eq!(spawn["difficulty"]["label"], "Très facile");
    // L'objet tenu reste secret.
    assert!(spawn.get("heldItem").is_none());
    let poke = &spawn["balls"][0];
    assert_eq!(poke["key"], "poke");
    // Sans points ni ball en poche, la Poké Ball ne se lance pas.
    assert_eq!(poke["usable"], false);
    // Une ball en poche part avant les points : elle se lance même sans solde.
    let mut conn = h.app.db.writer().acquire().await.expect("conn");
    pcr_db::pokemon::items::credit(&mut conn, MEMBER, "ball_poke", 1, None, "test", spawned_at)
        .await
        .expect("credit");
    drop(conn);
    let page = json_of(h.get("/api/spawn", Some(&cookie)).await).await;
    let spawn = &page["spawn"];
    assert_eq!(spawn["balls"][0]["free"], 1);
    assert_eq!(spawn["balls"][0]["usable"], true);
    // Sans solde, l'entrée payante du parc est bloquée.
    assert_eq!(page["safari"]["blocked"], "balance");
    assert_eq!(page["safari"]["canBuy"], false);
    let master = spawn["balls"]
        .as_array()
        .expect("balls")
        .last()
        .cloned()
        .expect("master");
    assert_eq!(master["probability"], 1.0);
}

/// Un Pikachu femelle qui tient une Pépite, facile ; rend son numéro.
async fn spawn_holding(h: &Harness) -> i64 {
    let mut conn = h.app.db.writer().acquire().await.expect("conn");
    let spawned_at = h.app.clock.now_ms();
    insert(
        &mut conn,
        &NewSpawn {
            species_id: 25,
            is_shiny: false,
            charm_shiny: false,
            catch_rate: 190,
            rarity: "PEU_COMMUN",
            held_item: Some("pepite"),
            sex: Some("F"),
            form: None,
            spawned_at,
            flees_at: spawned_at + 3_600_000,
            announcement: None,
            pings_role: false,
        },
    )
    .await
    .expect("spawn")
}

async fn credit(h: &Harness, user: i64, item: &str) {
    let mut conn = h.app.db.writer().acquire().await.expect("conn");
    pcr_db::pokemon::items::credit(&mut conn, user, item, 1, None, "test", h.app.clock.now_ms())
        .await
        .expect("credit");
}

#[tokio::test]
async fn a_throw_from_the_site_plays_the_discord_throw() {
    let h = harness("capture-throw").await;
    let cookie = h.login(MEMBER).await;
    for (body, error) in [
        (json!({ "spawnId": 0, "ball": "poke" }), "spawnId invalide."),
        (
            json!({ "spawnId": "x", "ball": "poke" }),
            "spawnId invalide.",
        ),
        (json!({ "spawnId": 1 }), "ball manquante."),
        (
            json!({ "spawnId": 1, "ball": "poke", "expectedPrice": -1 }),
            "expectedPrice invalide.",
        ),
    ] {
        let response = h.post("/api/spawn/throw", &cookie, &body).await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_eq!(json_of(response).await["error"], error);
    }
    let unknown = json_of(
        h.post(
            "/api/spawn/throw",
            &cookie,
            &json!({ "spawnId": 1, "ball": "nope" }),
        )
        .await,
    )
    .await;
    assert_eq!(unknown["status"], "unknown-ball");
    assert_eq!(unknown["final"], false);

    let id = spawn_holding(&h).await;
    credit(&h, MEMBER, "ball_master").await;
    // `Number()` de la v1 : un identifiant en texte passe.
    let caught = json_of(
        h.post(
            "/api/spawn/throw",
            &cookie,
            &json!({ "spawnId": id.to_string(), "ball": "master", "requireItem": true }),
        )
        .await,
    )
    .await;
    assert_eq!(caught["status"], "catch", "{caught}");
    assert_eq!(caught["final"], true);
    assert_eq!(caught["pokemon"]["sex"], "F");
    assert_eq!(caught["pokemon"]["shiny"], false);
    assert!(caught["pokemon"]["id"].as_i64().is_some());
    assert!(
        caught["message"]
            .as_str()
            .expect("message")
            .starts_with("🎉")
    );

    let again = json_of(
        h.post(
            "/api/spawn/throw",
            &cookie,
            &json!({ "spawnId": id, "ball": "poke" }),
        )
        .await,
    )
    .await;
    // Le délai ne se lit qu'une fois l'apparition relue : partie, elle l'emporte sur lui.
    assert_eq!(again["status"], "gone");
}

#[tokio::test]
async fn fishing_refusals_are_game_outcomes() {
    let h = harness("capture-fishing").await;
    let cookie = h.login(MEMBER).await;
    let missing = h.post("/api/fishing/cast", &cookie, &json!({})).await;
    assert_eq!(missing.status(), StatusCode::BAD_REQUEST);
    let refused = json_of(
        h.post("/api/fishing/cast", &cookie, &json!({ "rod": "nope" }))
            .await,
    )
    .await;
    assert_eq!(refused["ok"], false);
    assert!(refused["message"].is_string());
    assert_eq!(refused["price"], Value::Null);
}

#[tokio::test]
async fn a_dropped_item_is_refused_to_its_captor_then_raced() {
    let h = harness("capture-drop").await;
    pcr_app::config::set(&h.app, "pokemon.spawn.itemDropChance", "1", 1)
        .await
        .expect("set");
    let captor = h.login(MEMBER).await;
    let other = h.login(ADMIN).await;
    let id = spawn_holding(&h).await;
    credit(&h, MEMBER, "ball_master").await;
    let caught = json_of(
        h.post(
            "/api/spawn/throw",
            &captor,
            &json!({ "spawnId": id, "ball": "master" }),
        )
        .await,
    )
    .await;
    assert_eq!(caught["status"], "catch", "{caught}");
    let drop: i64 = sqlx_scalar(&h, "SELECT id FROM pokemon_drops WHERE status = 'OPEN'").await;
    let path = format!("/api/drops/{drop}/claim");

    let response = h.post(&path, &captor, &json!({})).await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let response = h.post(&path, &other, &json!({})).await;
    assert_eq!(response.status(), StatusCode::OK);
    let picked = json_of(response).await;
    assert_eq!(picked["item"]["key"], "pepite");
    assert_eq!(picked["sold"], Value::Null);
    let response = h.post(&path, &captor, &json!({})).await;
    assert_eq!(response.status(), StatusCode::CONFLICT);
    let response = h.post("/api/drops/abc/claim", &other, &json!({})).await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

async fn sqlx_scalar(h: &Harness, query: &'static str) -> i64 {
    let mut conn = h.app.db.reader().acquire().await.expect("conn");
    sqlx::query_scalar(query)
        .fetch_one(&mut *conn)
        .await
        .expect("scalar")
}

#[tokio::test]
async fn the_live_stream_says_refresh_after_a_public_change() {
    use http_body_util::BodyExt as _;

    let h = harness("capture-events").await;
    assert_eq!(
        h.get("/api/events", None).await.status(),
        StatusCode::UNAUTHORIZED
    );
    let cookie = h.login(MEMBER).await;
    let response = h.get("/api/events", Some(&cookie)).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["content-type"], "text/event-stream");
    let mut body = response.into_body();
    h.app.public_messages_changed();
    let frame = tokio::time::timeout(std::time::Duration::from_secs(5), body.frame())
        .await
        .expect("a signal")
        .expect("a frame")
        .expect("no error");
    let text = String::from_utf8(frame.into_data().expect("data").to_vec()).expect("UTF-8");
    assert!(text.contains("event: refresh"), "{text}");
}

#[tokio::test]
async fn the_live_stream_closes_when_the_server_stops() {
    use http_body_util::BodyExt as _;
    use tower::ServiceExt as _;

    let h = harness("capture-events-stop").await;
    let cookie = h.login(MEMBER).await;
    let (close, closing) = tokio::sync::watch::channel(false);
    let site = pcr_web::Site::closing_on(h.app.clone(), h.discord.clone(), closing);
    let request = axum::http::Request::get("/api/events")
        .header(axum::http::header::COOKIE, &cookie)
        .body(axum::body::Body::empty())
        .expect("request");
    let response = pcr_web::router(site)
        .oneshot(request)
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::OK);
    let mut body = response.into_body();
    close.send_replace(true);
    let end = tokio::time::timeout(std::time::Duration::from_secs(5), body.frame())
        .await
        .expect("the stream ends instead of holding the shutdown");
    assert!(end.is_none());
}
