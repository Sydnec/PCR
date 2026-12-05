//! Les lectures du site : publiques ou réservées aux connectés, la collection d'un autre dresseur
//! lisible une fois connecté, les paramètres refusés.

mod common;

use axum::http::StatusCode;
use pcr_db::pokemon::collection::{NewOwned, insert};
use serde_json::Value;

use common::*;

async fn give(h: &Harness, user: i64, species: i64, shiny: bool, at: i64) -> i64 {
    let mut conn = h.app.db.writer().acquire().await.expect("conn");
    insert(
        &mut conn,
        &NewOwned {
            user,
            species,
            shiny,
            sex: Some("F"),
            form: None,
            ball: Some("poke"),
            origin: "capture",
            locked: false,
            obtained_at: at,
        },
    )
    .await
    .expect("insert")
}

#[tokio::test]
async fn species_and_catalogue_are_public() {
    let h = harness("reads-public").await;
    let list = json_of(h.get("/api/species", None).await).await;
    assert_eq!(list["species"][0]["id"], 1);
    assert_eq!(list["rarities"][0]["key"], "COMMUN");
    let one = h.get("/api/species/25", None).await;
    assert_eq!(one.status(), StatusCode::OK);
    assert_eq!(
        json_of(one).await["chain"],
        serde_json::json!([172, 25, 26])
    );
    let unknown = h.get("/api/species/9999", None).await;
    assert_eq!(unknown.status(), StatusCode::NOT_FOUND);
    assert_eq!(json_of(unknown).await["error"], "Espèce inconnue.");
    let catalogue = json_of(h.get("/api/catalogue", None).await).await;
    let balls = catalogue["balls"].as_array().expect("balls");
    assert_eq!(balls.last().expect("safari")["key"], "safari");
}

#[tokio::test]
async fn collections_need_a_session_and_a_valid_trainer() {
    let h = harness("reads-auth").await;
    for path in [
        "/api/users/me/box",
        "/api/users/me/pokedex",
        "/api/users/me/inventory",
        "/api/me/egg",
        "/api/me/egg/parents",
        "/api/me/lineage/25",
    ] {
        assert_eq!(
            h.get(path, None).await.status(),
            StatusCode::UNAUTHORIZED,
            "{path}"
        );
    }
    let cookie = h.login(MEMBER).await;
    let invalid = h.get("/api/users/abc/box", Some(&cookie)).await;
    assert_eq!(invalid.status(), StatusCode::BAD_REQUEST);
    let empty = h.get("/api/me/pokemon?ids=", Some(&cookie)).await;
    assert_eq!(empty.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn another_trainers_box_reads_filtered_and_paged() {
    let h = harness("reads-box").await;
    let older = give(&h, ADMIN, 25, false, 1_000).await;
    let newer = give(&h, ADMIN, 25, true, 2_000).await;
    give(&h, ADMIN, 1, false, 3_000).await;
    let cookie = h.login(MEMBER).await;
    let path = format!("/api/users/{ADMIN}/box?species=25&pageSize=1&page=1");
    let page = json_of(h.get(&path, Some(&cookie)).await).await;
    assert_eq!(page["total"], 2);
    assert_eq!(page["pages"], 2);
    assert_eq!(page["items"][0]["id"], older);
    assert_eq!(page["items"][0]["last"], false);
    let shiny = json_of(
        h.get(&format!("/api/users/{ADMIN}/box?shiny=true"), Some(&cookie))
            .await,
    )
    .await;
    assert_eq!(shiny["items"][0]["id"], newer);
    let dex = json_of(
        h.get(&format!("/api/users/{ADMIN}/pokedex"), Some(&cookie))
            .await,
    )
    .await;
    assert_eq!(dex["entries"].as_array().map(Vec::len), Some(3));
    // Les Pokémon d'un autre ne se lisent pas par `/api/me/pokemon`.
    let mine = json_of(
        h.get(&format!("/api/me/pokemon?ids={older}"), Some(&cookie))
            .await,
    )
    .await;
    assert_eq!(mine["pokemon"], Value::Array(vec![]));
}

#[tokio::test]
async fn trainers_and_showcases_show_server_names() {
    let h = harness("reads-trainers").await;
    give(&h, ADMIN, 25, false, 1_000).await;
    give(&h, MEMBER, 1, false, 1_000).await;
    // Seul l'administrateur est encore sur le serveur : l'autre dresseur n'apparaît plus.
    *h.discord.cards.lock().expect("lock") = vec![pcr_app::members::Card {
        id: ADMIN,
        name: "Sydnec".into(),
        avatar: "https://cdn.discordapp.com/embed/avatars/0.png".into(),
    }];
    let cookie = h.login(MEMBER).await;
    let list = json_of(h.get("/api/trainers", Some(&cookie)).await).await;
    let trainers = list["trainers"].as_array().expect("trainers");
    assert_eq!(trainers.len(), 1);
    assert_eq!(trainers[0]["id"], ADMIN.to_string());
    assert_eq!(trainers[0]["name"], "Sydnec");
    let mine = json_of(h.get("/api/users/me/showcase", Some(&cookie)).await).await;
    assert_eq!(mine["mine"], true);
    assert_eq!(mine["trainer"]["name"], Value::Null);
    assert_eq!(
        h.get("/api/shop", None).await.status(),
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn an_evolution_plan_reads_without_a_session() {
    let h = harness("reads-evolution").await;
    let plan = h.get("/api/species/25/evolution", None).await;
    assert_eq!(plan.status(), StatusCode::OK);
    let plan = json_of(plan).await;
    assert_eq!(plan["target"], 26);
    assert_eq!(plan["helpers"][0]["held"], Value::Null);
    let none = h.get("/api/species/26/evolution", None).await;
    assert_eq!(none.status(), StatusCode::CONFLICT);
    assert_eq!(json_of(none).await["error"], "Raichu n'a pas d'évolution.");
}

#[tokio::test]
async fn the_rules_page_is_computed_from_the_draws() {
    let h = harness("reads-rules").await;
    let rules = json_of(h.get("/api/rules", None).await).await;
    assert_eq!(rules["generation"], 2);
    let shares: f64 = rules["spawn"]["rarities"]
        .as_array()
        .expect("rarities")
        .iter()
        .filter_map(|rarity| rarity["share"].as_f64())
        .sum();
    assert!((shares - 1.0).abs() < 1e-9, "{shares}");
    assert_eq!(rules["capture"]["balls"][0]["key"], "poke");
    assert!(
        rules["evolution"]["stages"]
            .as_array()
            .is_some_and(|s| !s.is_empty())
    );
    assert_eq!(rules["fishing"]["enabled"], true);
    assert_eq!(rules["points"]["ranks"][0], 750);
}
