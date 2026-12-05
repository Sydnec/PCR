//! L'onglet Capture du site : l'apparition vue par un dresseur, avec les chiffres des boutons Discord.

mod common;

use axum::http::StatusCode;
use pcr_db::pokemon::spawn::{NewSpawn, insert};
use serde_json::Value;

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
