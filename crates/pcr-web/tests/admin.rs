//! L'administration du site : réservée à l'administrateur, la configuration en arbre et sa
//! modification, la courbe des soldes.

mod common;

use axum::http::StatusCode;
use serde_json::{Value, json};

use common::*;

fn leaf<'a>(tree: &'a Value, path: &str) -> &'a Value {
    let mut node = tree;
    let mut prefix = String::new();
    for key in path.split('.') {
        prefix = if prefix.is_empty() {
            key.to_owned()
        } else {
            format!("{prefix}.{key}")
        };
        let list = node
            .as_array()
            .or_else(|| node["children"].as_array())
            .expect("children");
        node = list
            .iter()
            .find(|child| child["path"] == prefix.as_str())
            .unwrap_or_else(|| panic!("{prefix}"));
    }
    node
}

#[tokio::test]
async fn the_admin_reads_and_changes_the_settings() {
    let h = harness("admin-config").await;
    let member = h.login(MEMBER).await;
    let admin = h.login(ADMIN).await;
    for path in ["/api/admin/config", "/api/admin/points"] {
        assert_eq!(
            h.get(path, Some(&member)).await.status(),
            StatusCode::FORBIDDEN
        );
    }
    let body = json!({ "path": "pokemon.eggs.perDay", "value": 3 });
    assert_eq!(
        h.post("/api/admin/config", &member, &body).await.status(),
        StatusCode::FORBIDDEN
    );

    let config = json_of(h.get("/api/admin/config", Some(&admin)).await).await;
    assert_eq!(config["status"], json!({ "ok": true }));
    let per_day = leaf(&config["tree"], "pokemon.eggs.perDay");
    assert_eq!(per_day["type"], "nombre");
    assert_eq!(per_day["modified"], false);
    assert_eq!(per_day["current"], per_day["fallback"]);

    for (bad, error) in [
        (
            json!({ "path": "pokemon.eggs.perDay" }),
            "Réglage invalide.",
        ),
        (json!({ "path": 1, "value": 3 }), "Réglage invalide."),
        (
            json!({ "path": "pokemon.eggs.perDay", "value": " " }),
            "Valeur vide.",
        ),
    ] {
        let response = h.post("/api/admin/config", &admin, &bad).await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{bad}");
        assert_eq!(json_of(response).await["error"], error);
    }
    let unknown = h
        .post(
            "/api/admin/config",
            &admin,
            &json!({ "path": "nope.nope", "value": 1 }),
        )
        .await;
    assert_eq!(unknown.status(), StatusCode::CONFLICT);

    let changed = json_of(h.post("/api/admin/config", &admin, &body).await).await;
    assert_eq!(changed["path"], "pokemon.eggs.perDay");
    assert_eq!(changed["after"], 3);
    let config = json_of(h.get("/api/admin/config", Some(&admin)).await).await;
    let per_day = leaf(&config["tree"], "pokemon.eggs.perDay");
    assert_eq!(
        (per_day["current"].clone(), per_day["modified"].clone()),
        (json!(3), json!(true))
    );
}

#[tokio::test]
async fn the_admin_reads_the_balance_curve() {
    let h = harness("admin-points").await;
    let admin = h.login(ADMIN).await;
    let empty = json_of(h.get("/api/admin/points?days=7", Some(&admin)).await).await;
    assert_eq!(empty["times"].as_array().map(Vec::len), Some(1));
    assert_eq!(empty["trainers"], json!([]));
}

#[tokio::test]
async fn a_rejected_setting_is_named_and_bounds_refuse() {
    let h = harness("admin-rejected").await;
    let admin = h.login(ADMIN).await;
    {
        let mut conn = h.app.db.writer().acquire().await.expect("conn");
        sqlx::query(
            "INSERT INTO config_overrides (key, value, updated_at) VALUES ('nope.gone', '1', 0)",
        )
        .execute(&mut *conn)
        .await
        .expect("override");
    }
    pcr_app::config::reload(&h.app).await.expect("reload");
    let config = json_of(h.get("/api/admin/config", Some(&admin)).await).await;
    assert_eq!(config["status"]["ok"], false);
    assert!(
        config["status"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("`nope.gone`"))
    );
    let negative = h
        .post(
            "/api/admin/config",
            &admin,
            &json!({ "path": "pokemon.eggs.perDay", "value": -1 }),
        )
        .await;
    assert_eq!(negative.status(), StatusCode::CONFLICT);
    let float = h
        .post(
            "/api/admin/config",
            &admin,
            &json!({ "path": "pokemon.eggs.perDay", "value": 2.0 }),
        )
        .await;
    assert_eq!(json_of(float).await["after"], 2);
    for days in ["0", "99999999999999999999", "x"] {
        let response = h
            .get(&format!("/api/admin/points?days={days}"), Some(&admin))
            .await;
        assert_eq!(response.status(), StatusCode::OK, "{days}");
    }
}
