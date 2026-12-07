//! Les échanges depuis le site : proposer, lire, accepter, refuser, annuler. Rien ne bouge avant
//! l'acceptation, et une acceptation à laquelle il manque un côté ne débite personne.

mod common;

use axum::http::StatusCode;
use pcr_app::members::Card;
use serde_json::{Value, json};

use common::*;

async fn sql(h: &Harness, sql: String) {
    let mut conn = h.app.db.writer().acquire().await.expect("conn");
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
        .execute(&mut *conn)
        .await
        .expect("sql");
}

async fn scalar(h: &Harness, sql: &'static str) -> i64 {
    let mut conn = h.app.db.writer().acquire().await.expect("conn");
    sqlx::query_scalar(sql)
        .fetch_one(&mut *conn)
        .await
        .expect("scalar")
}

async fn error_of(response: axum::response::Response, status: StatusCode) -> Value {
    assert_eq!(response.status(), status);
    json_of(response).await["error"].clone()
}

/// Deux Roucool pour le membre (#1 peut partir), 800 points pour l'admin ; les deux sont sur le
/// serveur.
async fn setup(name: &str) -> (Harness, String, String) {
    let h = harness(name).await;
    *h.discord.cards.lock().expect("lock") = [(MEMBER, "Sacha"), (ADMIN, "Ondine")]
        .into_iter()
        .map(|(id, name)| Card {
            id,
            name: name.to_owned(),
            avatar: String::new(),
        })
        .collect();
    for id in [1, 2] {
        sql(
            &h,
            format!(
                "INSERT INTO pokemon_owned (id, user_id, species_id, origin, obtained_at)
                 VALUES ({id}, {MEMBER}, 16, 'capture', {id})"
            ),
        )
        .await;
    }
    sql(
        &h,
        format!("INSERT INTO points (user_id, balance) VALUES ({ADMIN}, 800)"),
    )
    .await;
    let member = h.login(MEMBER).await;
    let admin = h.login(ADMIN).await;
    (h, member, admin)
}

fn offer_to_admin(points: i64) -> Value {
    json!({
        "to": ADMIN.to_string(),
        "give": { "kind": "pokemon", "pokemonId": 1 },
        "get": { "kind": "points", "amount": points },
    })
}

#[tokio::test]
async fn trades_need_a_session_and_valid_sides() {
    let (h, member, _) = setup("trades-guard").await;
    assert_eq!(
        h.get("/api/me/trades", None).await.status(),
        StatusCode::UNAUTHORIZED
    );
    let missing = h
        .post("/api/me/trades", &member, &json!({ "to": null }))
        .await;
    assert_eq!(
        error_of(missing, StatusCode::BAD_REQUEST).await,
        "Ce que tu donnes invalide."
    );
    let mut stranger = offer_to_admin(10);
    stranger["to"] = json!("444444444444444444");
    let refused = h.post("/api/me/trades", &member, &stranger).await;
    assert_eq!(
        error_of(refused, StatusCode::CONFLICT).await,
        "Ce dresseur n'est pas sur le serveur."
    );
    assert_eq!(scalar(&h, "SELECT COUNT(*) FROM pokemon_trades").await, 0);
    assert_eq!(
        scalar(&h, "SELECT COUNT(*) FROM pokemon_trade_drafts").await,
        0
    );
}

#[tokio::test]
async fn an_offer_moves_nothing_until_it_is_accepted() {
    let (h, member, admin) = setup("trades-accept").await;
    let sent = h
        .post("/api/me/trades", &member, &offer_to_admin(500))
        .await;
    assert_eq!(sent.status(), StatusCode::OK);
    assert_eq!(
        scalar(&h, "SELECT COUNT(*) FROM pokemon_trade_drafts").await,
        0,
        "le brouillon se referme une fois l'offre partie"
    );

    let board = json_of(h.get("/api/me/trades", Some(&admin)).await).await;
    let trade = &board["trades"][0];
    assert_eq!(trade["forMe"], true);
    assert_eq!(trade["offer"]["pokemonId"], 1);
    assert_eq!(trade["request"]["amount"], 500);
    assert_eq!(trade["from"]["name"], "Sacha");
    let id = trade["id"].as_i64().expect("id");
    let path = format!("/api/me/trades/{id}/accept");

    // L'auteur n'accepte pas sa propre offre.
    let own = h.post(&path, &member, &json!({})).await;
    assert_eq!(
        error_of(own, StatusCode::CONFLICT).await,
        "Cet échange ne t'est pas destiné."
    );
    // Les points ont fondu depuis l'offre : l'acceptation n'écrit rien, le Roucool reste chez son
    // dresseur et personne n'est débité.
    sql(
        &h,
        format!("UPDATE points SET balance = 100 WHERE user_id = {ADMIN}"),
    )
    .await;
    let short = h.post(&path, &admin, &json!({})).await;
    assert_eq!(short.status(), StatusCode::CONFLICT);
    assert_eq!(
        scalar(&h, "SELECT user_id FROM pokemon_owned WHERE id = 1").await,
        MEMBER
    );
    assert_eq!(scalar(&h, "SELECT SUM(balance) FROM points").await, 100);
    // Comme sur Discord, il manquait un côté à l'unique destinataire : l'offre a échoué.
    assert_eq!(
        scalar(&h, "SELECT status = 'FAILED' FROM pokemon_trades").await,
        1
    );

    sql(
        &h,
        format!("UPDATE points SET balance = 800 WHERE user_id = {ADMIN}"),
    )
    .await;
    let sent = h
        .post("/api/me/trades", &member, &offer_to_admin(500))
        .await;
    assert_eq!(sent.status(), StatusCode::OK);
    let board = json_of(h.get("/api/me/trades", Some(&admin)).await).await;
    let id = board["trades"][0]["id"].as_i64().expect("id");
    let path = format!("/api/me/trades/{id}/accept");
    let done = json_of(h.post(&path, &admin, &json!({})).await).await;
    assert_eq!(done["done"], true);
    assert_eq!(
        scalar(&h, "SELECT user_id FROM pokemon_owned WHERE id = 1").await,
        ADMIN
    );
    assert_eq!(
        scalar(
            &h,
            "SELECT balance FROM points WHERE user_id = 333333333333333333"
        )
        .await,
        300
    );
    assert_eq!(
        scalar(
            &h,
            "SELECT balance FROM points WHERE user_id = 111111111111111111"
        )
        .await,
        500
    );
    let again = h.post(&path, &admin, &json!({})).await;
    assert_eq!(
        error_of(again, StatusCode::CONFLICT).await,
        "Cet échange a déjà été traité."
    );
}

#[tokio::test]
async fn offers_are_declined_and_cancelled_by_the_right_side() {
    let (h, member, admin) = setup("trades-close").await;
    for _ in 0..2 {
        h.post("/api/me/trades", &member, &offer_to_admin(100))
            .await;
    }
    let first = json_of(h.get("/api/me/trades", Some(&member)).await).await["trades"][0]["id"]
        .as_i64()
        .expect("id");
    assert_eq!(
        scalar(&h, "SELECT COUNT(*) FROM pokemon_trades").await,
        1,
        "une offre identique ne part pas deux fois"
    );

    let wrong = h
        .post(
            &format!("/api/me/trades/{first}/cancel"),
            &admin,
            &json!({}),
        )
        .await;
    assert_eq!(
        error_of(wrong, StatusCode::CONFLICT).await,
        "Seul l'auteur de l'offre peut l'annuler."
    );
    let declined = json_of(
        h.post(
            &format!("/api/me/trades/{first}/decline"),
            &admin,
            &json!({}),
        )
        .await,
    )
    .await;
    assert_eq!(declined["status"], "DECLINED");
    let board = json_of(h.get("/api/me/trades", Some(&member)).await).await;
    assert_eq!(board["trades"].as_array().expect("trades").len(), 0);
}

#[tokio::test]
async fn a_private_offer_stays_between_its_two_trainers() {
    const THIRD: i64 = 222_222_222_222_222_222;
    let (h, member, _) = setup("trades-private").await;
    h.discord
        .members
        .lock()
        .expect("lock")
        .insert(THIRD, Some(vec![ROLE]));
    let third = h.login(THIRD).await;
    h.post("/api/me/trades", &member, &offer_to_admin(100))
        .await;
    let id = scalar(&h, "SELECT id FROM pokemon_trades").await;

    let board = json_of(h.get("/api/me/trades", Some(&third)).await).await;
    assert_eq!(board["trades"].as_array().expect("trades").len(), 0);
    for action in ["accept", "decline"] {
        let refused = h
            .post(&format!("/api/me/trades/{id}/{action}"), &third, &json!({}))
            .await;
        assert_eq!(
            error_of(refused, StatusCode::CONFLICT).await,
            "Cet échange ne t'est pas destiné.",
            "{action}"
        );
    }
    assert_eq!(
        scalar(&h, "SELECT user_id FROM pokemon_owned WHERE id = 1").await,
        MEMBER
    );
}

#[tokio::test]
async fn a_refused_offer_leaves_neither_offer_nor_draft() {
    let (h, member, _) = setup("trades-refused").await;
    sql(
        &h,
        "UPDATE pokemon_owned SET locked = 1 WHERE id = 1".to_owned(),
    )
    .await;
    let refused = h
        .post("/api/me/trades", &member, &offer_to_admin(100))
        .await;
    assert_eq!(refused.status(), StatusCode::CONFLICT);
    let mut unnamed = offer_to_admin(100);
    unnamed["give"] = json!({ "kind": "pokemon" });
    let refused = h.post("/api/me/trades", &member, &unnamed).await;
    assert_eq!(
        error_of(refused, StatusCode::CONFLICT).await,
        "Choisis le Pokémon que tu donnes."
    );
    assert_eq!(scalar(&h, "SELECT COUNT(*) FROM pokemon_trades").await, 0);
    assert_eq!(
        scalar(&h, "SELECT COUNT(*) FROM pokemon_trade_drafts").await,
        0,
        "le brouillon refusé se referme"
    );
}

#[tokio::test]
async fn a_trainer_trades_with_themself_as_on_discord() {
    // Comme le clic droit › Échanger sur soi : l'offre part vers soi et s'accepte soi-même, ce qui
    // marque le Pokémon « reçu en échange » (les évolutions par échange en dépendent).
    let (h, member, _) = setup("trades-self").await;
    let mut own = offer_to_admin(0);
    own["to"] = json!(MEMBER.to_string());
    let sent = h.post("/api/me/trades", &member, &own).await;
    assert_eq!(sent.status(), StatusCode::OK);
    let board = json_of(h.get("/api/me/trades", Some(&member)).await).await;
    let trade = &board["trades"][0];
    assert_eq!(trade["mine"], true);
    assert_eq!(trade["forMe"], true);
    let id = trade["id"].as_i64().expect("id");
    let done = json_of(
        h.post(&format!("/api/me/trades/{id}/accept"), &member, &json!({}))
            .await,
    )
    .await;
    assert_eq!(done["done"], true);
    assert_eq!(
        scalar(&h, "SELECT user_id FROM pokemon_owned WHERE id = 1").await,
        MEMBER
    );
}
