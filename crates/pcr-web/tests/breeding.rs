//! L'évolution et la ponte depuis le site : leurs formes, le verrou à confirmer, leurs 400 et 404.

mod common;

use axum::http::StatusCode;
use serde_json::json;

use common::*;

const RATTATA: i64 = 19;
const RATTATAC: i64 = 20;

async fn sql(h: &Harness, sql: String) {
    let mut conn = h.app.db.writer().acquire().await.expect("conn");
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
        .execute(&mut *conn)
        .await
        .expect("sql");
}

async fn give(h: &Harness, id: i64, user: i64, species: i64, sex: &str, locked: bool) {
    let locked = i64::from(locked);
    sql(
        h,
        format!(
            "INSERT INTO pokemon_owned (id, user_id, species_id, sex, origin, locked, obtained_at)
             VALUES ({id}, {user}, {species}, '{sex}', 'capture', {locked}, {id})"
        ),
    )
    .await;
}

#[tokio::test]
async fn an_individual_evolves_from_the_site() {
    let h = harness("breeding-evolve").await;
    let cookie = h.login(MEMBER).await;
    for id in 1..=3 {
        give(&h, id, MEMBER, RATTATA, "M", id == 3).await;
    }
    give(&h, 9, ADMIN, RATTATA, "M", false).await;
    sql(
        &h,
        format!("INSERT INTO points (user_id, balance) VALUES ({MEMBER}, 5000)"),
    )
    .await;

    let group = h
        .post("/api/me/evolve", &cookie, &json!({ "speciesId": RATTATA }))
        .await;
    assert_eq!(group.status(), StatusCode::BAD_REQUEST);
    let theirs = h
        .post("/api/me/evolve", &cookie, &json!({ "pokemonId": 9 }))
        .await;
    assert_eq!(theirs.status(), StatusCode::NOT_FOUND);

    let impossible = h
        .post(
            "/api/me/evolve",
            &cookie,
            &json!({ "pokemonId": 1, "speciesId": RATTATA, "targetId": 99_999 }),
        )
        .await;
    assert_eq!(impossible.status(), StatusCode::CONFLICT);
    assert_eq!(
        json_of(impossible).await["error"],
        "Rattata ne peut pas évoluer en cette forme."
    );

    let body = json!({ "pokemonId": 3, "speciesId": RATTATA });
    let locked = h.post("/api/me/evolve", &cookie, &body).await;
    assert_eq!(locked.status(), StatusCode::CONFLICT);
    assert_eq!(json_of(locked).await["locked"], true);

    let mut confirmed = body.clone();
    confirmed["confirmLocked"] = json!(true);
    let done = h.post("/api/me/evolve", &cookie, &confirmed).await;
    assert_eq!(done.status(), StatusCode::OK);
    let done = json_of(done).await;
    assert_eq!(done["pokemon"]["id"], 3);
    assert_eq!(done["pokemon"]["speciesId"], RATTATAC);
    assert_eq!(done["sacrificesSpent"], 1);
    assert_eq!(done["dittosSpent"], 0);
    assert!(done["pointsSpent"].as_i64().expect("points") > 0);
    assert_eq!(done["helper"], json!(null));

    // Un second envoi : il n'est plus un Rattata.
    let twice = h.post("/api/me/evolve", &cookie, &confirmed).await;
    assert_eq!(twice.status(), StatusCode::CONFLICT);
}

#[tokio::test]
async fn a_traded_evolution_shows_as_free_and_is() {
    const KADABRA: i64 = 64;
    let h = harness("breeding-traded").await;
    let cookie = h.login(MEMBER).await;
    for id in 1..=2 {
        give(&h, id, MEMBER, KADABRA, "M", false).await;
    }
    give(&h, 9, ADMIN, KADABRA, "M", false).await;
    sql(
        &h,
        "UPDATE pokemon_owned SET origin = 'echange' WHERE id = 1".to_owned(),
    )
    .await;
    let shown = |id: i64| format!("/api/species/{KADABRA}/evolution?pokemonId={id}");

    let traded = json_of(h.get(&shown(1), Some(&cookie)).await).await;
    assert_eq!(traded["traded"], true);
    assert_eq!(traded["points"], 0);
    assert_eq!(traded["sacrifices"], 0);
    assert_eq!(traded["helpers"], json!([]), "un objet la rendrait payante");

    let caught = json_of(h.get(&shown(2), Some(&cookie)).await).await;
    assert_eq!(caught["traded"], false);
    assert!(caught["points"].as_i64().expect("points") > 0);
    assert_ne!(caught["helpers"], json!([]));

    let theirs = h.get(&shown(9), Some(&cookie)).await;
    assert_eq!(theirs.status(), StatusCode::CONFLICT);

    // Le solde est vide : ce que l'écran annonce est bien ce qui se paie.
    let done = h
        .post(
            "/api/me/evolve",
            &cookie,
            &json!({ "pokemonId": 1, "speciesId": KADABRA }),
        )
        .await;
    assert_eq!(done.status(), StatusCode::OK);
    assert_eq!(json_of(done).await["pointsSpent"], 0);
}

#[tokio::test]
async fn two_groups_lay_an_egg_from_the_site() {
    let h = harness("breeding-eggs").await;
    let cookie = h.login(MEMBER).await;
    give(&h, 1, MEMBER, 25, "M", false).await;
    give(&h, 2, MEMBER, 26, "F", false).await;

    let bad = h
        .post(
            "/api/me/eggs",
            &cookie,
            &json!({ "parent1": { "pokemonId": -1 }, "parent2": { "speciesId": 26 } }),
        )
        .await;
    assert_eq!(bad.status(), StatusCode::BAD_REQUEST);
    assert_eq!(json_of(bad).await["error"], "parent1 : pokemonId invalide.");
    let missing = h
        .post(
            "/api/me/eggs",
            &cookie,
            &json!({ "parent1": { "pokemonId": 1 } }),
        )
        .await;
    assert_eq!(json_of(missing).await["error"], "parent2 manquant.");

    let parents = json!({
        "parent1": { "speciesId": 25, "isShiny": false, "sex": "M" },
        "parent2": { "speciesId": 26, "isShiny": false, "sex": "F" },
    });
    let laid = h.post("/api/me/eggs", &cookie, &parents).await;
    assert_eq!(laid.status(), StatusCode::OK);
    let laid = json_of(laid).await;
    assert!(laid["egg"].is_object(), "{laid}");

    // Les deux parents sont stériles, et un œuf couve déjà.
    let again = h.post("/api/me/eggs", &cookie, &parents).await;
    assert_eq!(again.status(), StatusCode::CONFLICT);
}

#[tokio::test]
async fn two_individuals_lay_once_in_their_life() {
    let h = harness("breeding-individuals").await;
    let cookie = h.login(MEMBER).await;
    give(&h, 1, MEMBER, 25, "M", false).await;
    give(&h, 2, MEMBER, 26, "F", false).await;
    give(&h, 3, MEMBER, 26, "F", false).await;
    let laid = h
        .post(
            "/api/me/eggs",
            &cookie,
            &json!({ "parent1": { "pokemonId": 2 }, "parent2": { "pokemonId": 1 } }),
        )
        .await;
    assert_eq!(laid.status(), StatusCode::OK);
    // L'œuf éclos ou non, #1 ne pond plus : il est stérile.
    sql(&h, "DELETE FROM pokemon_eggs".to_owned()).await;
    let sterile = h
        .post(
            "/api/me/eggs",
            &cookie,
            &json!({ "parent1": { "pokemonId": 1 }, "parent2": { "pokemonId": 3 } }),
        )
        .await;
    assert_eq!(sterile.status(), StatusCode::CONFLICT);
    assert!(
        json_of(sterile).await["error"]
            .as_str()
            .is_some_and(|error| error.starts_with("Le Pokémon #1 ne peut plus pondre"))
    );
}
