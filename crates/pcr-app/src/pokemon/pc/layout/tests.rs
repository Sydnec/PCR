//! Le rangement du PC de bout en bout (valeurs de `test/pc-showcase.test.js` en v1) : places retenues
//! à la lecture, échanges de cases, lots, boîtes déplacées, nommées, archivées, et une panne provoquée
//! qui ne range rien à moitié.

use pcr_core::pokemon::pc::layout as rules;

use super::*;
use crate::testing::TestApp;

const ASH: i64 = 1;
const MISTY: i64 = 2;
const NOW: &str = "2026-11-27T12:00:00Z";

async fn give(t: &TestApp, id: i64, user: i64, pos: Option<i64>) {
    let pos = pos.map_or_else(|| "NULL".to_owned(), |pos| pos.to_string());
    t.sql(format!(
        "INSERT INTO pokemon_owned (id, user_id, species_id, origin, obtained_at, pc_pos)
         VALUES ({id}, {user}, 16, 'capture', {id}, {pos})"
    ))
    .await;
}

async fn pos(t: &TestApp, id: i64) -> i64 {
    t.scalar(format!("SELECT pc_pos FROM pokemon_owned WHERE id = {id}"))
        .await
}

fn refusal(result: Result<impl std::fmt::Debug, UseCaseError>) -> String {
    match result {
        Err(UseCaseError::Refused(refusal)) => refusal.text().to_owned(),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[tokio::test]
async fn reading_places_the_newcomers_and_keeps_their_slots() {
    let t = TestApp::new("pc-read", NOW).await;
    let empty = read(&t.app, ASH).await.expect("read");
    assert_eq!(empty.boxes.len(), 8);
    assert_eq!(empty.boxes[0].name, "Boîte 1");
    give(&t, 1, ASH, Some(0)).await;
    give(&t, 2, ASH, None).await;
    give(&t, 3, MISTY, None).await;
    let pc = read(&t.app, ASH).await.expect("read");
    assert_eq!(pc.layout, BTreeMap::from([(1, 0), (2, 1)]));
    assert_eq!(pos(&t, 2).await, 1, "la place est retenue");
    t.close().await;
}

#[tokio::test]
async fn a_move_swaps_with_the_occupant() {
    let t = TestApp::new("pc-move", NOW).await;
    give(&t, 1, ASH, Some(0)).await;
    give(&t, 2, ASH, Some(5)).await;
    give(&t, 3, MISTY, Some(0)).await;
    move_one(&t.app, ASH, 1, 5).await.expect("move");
    assert_eq!((pos(&t, 1).await, pos(&t, 2).await), (5, 0));
    move_one(&t.app, ASH, 1, 7).await.expect("move");
    assert_eq!(pos(&t, 1).await, 7);
    assert_eq!(
        refusal(move_one(&t.app, ASH, 3, 1).await),
        rules::not_yours(3)
    );
    assert_eq!(
        refusal(move_one(&t.app, ASH, 1, 60 * 30).await),
        rules::NO_SUCH_SLOT
    );
    move_one(&t.app, ASH, 1, 60 * 30 - 1)
        .await
        .expect("la dernière case existe");
    t.close().await;
}

#[tokio::test]
async fn a_lot_overflows_past_archived_boxes_or_moves_nothing() {
    let t = TestApp::new("pc-many", NOW).await;
    crate::config::set(&t.app, "pokemon.pc.slotsPerBox", "6", 1)
        .await
        .expect("set");
    crate::config::set(&t.app, "pokemon.pc.maxBoxes", "3", 1)
        .await
        .expect("set");
    for id in 10..15 {
        give(&t, id, ASH, Some(id - 10)).await;
    }
    give(&t, 3, ASH, Some(6)).await;
    give(&t, 1, ASH, Some(12)).await;
    give(&t, 2, ASH, Some(13)).await;
    archive_box(&t.app, ASH, 1, true).await.expect("archive");
    // La dernière case de la boîte 1, puis la boîte archivée sautée, puis la case que libère le
    // premier parti.
    assert_eq!(move_many(&t.app, ASH, &[2, 1], 0).await.expect("lot"), 2);
    assert_eq!((pos(&t, 1).await, pos(&t, 2).await), (5, 12));
    let all = [10, 11, 12, 13, 14, 3, 1, 2];
    assert_eq!(
        refusal(move_many(&t.app, ASH, &all, 2).await),
        rules::no_room(5, "Boîte 3", 7)
    );
    assert_eq!(pos(&t, 10).await, 0, "rien n'a bougé");
    assert_eq!(
        refusal(move_many(&t.app, ASH, &[], 0).await),
        rules::NOTHING_CHOSEN
    );
    assert_eq!(
        refusal(move_many(&t.app, ASH, &[1, 99], 0).await),
        rules::not_yours(99)
    );
    t.close().await;
}

#[tokio::test]
async fn a_moved_box_takes_its_name_archive_and_pokemon() {
    let t = TestApp::new("pc-box-move", NOW).await;
    give(&t, 1, ASH, Some(30 + 4)).await;
    give(&t, 2, ASH, Some(60)).await;
    rename_box(&t.app, ASH, 1, "  Eau \n douce ")
        .await
        .expect("rename");
    archive_box(&t.app, ASH, 1, true).await.expect("archive");
    move_box(&t.app, ASH, 1, 3).await.expect("move");
    assert_eq!((pos(&t, 1).await, pos(&t, 2).await), (90 + 4, 30));
    let pc = read(&t.app, ASH).await.expect("read");
    assert_eq!(
        (pc.boxes[3].name.as_str(), pc.boxes[3].archived),
        ("Eau douce", true)
    );
    assert!(!pc.boxes[1].custom);
    assert_eq!(
        refusal(move_box(&t.app, ASH, 0, 99).await),
        rules::NO_SUCH_BOX
    );
    t.close().await;
}

#[tokio::test]
async fn a_failed_box_move_moves_nothing() {
    let t = TestApp::new("pc-box-boom", NOW).await;
    give(&t, 1, ASH, Some(30)).await;
    rename_box(&t.app, ASH, 1, "Eau").await.expect("rename");
    t.sql(
        "CREATE TRIGGER boom BEFORE INSERT ON pokemon_pc_boxes
         BEGIN SELECT RAISE(ABORT, 'boom'); END",
    )
    .await;
    assert!(matches!(
        move_box(&t.app, ASH, 1, 2).await,
        Err(UseCaseError::Db(_))
    ));
    assert_eq!(
        pos(&t, 1).await,
        30,
        "le Pokémon n'a pas suivi une boîte restée en place"
    );
    t.close().await;
}

#[tokio::test]
async fn an_empty_box_cannot_be_archived_and_names_clean_up() {
    let t = TestApp::new("pc-archive", NOW).await;
    assert_eq!(
        refusal(archive_box(&t.app, ASH, 0, true).await),
        rules::EMPTY_BOX
    );
    assert_eq!(
        refusal(rename_box(&t.app, ASH, 60, "x").await),
        rules::NO_SUCH_BOX
    );
    let named = rename_box(&t.app, ASH, 0, "").await.expect("rename");
    assert_eq!((named.name.as_str(), named.custom), ("Boîte 1", false));
    assert_eq!(t.scalar("SELECT count(*) FROM pokemon_pc_boxes").await, 0);
    t.close().await;
}

#[tokio::test]
async fn a_lock_lot_only_touches_ones_own_pokemon() {
    let t = TestApp::new("pc-lock-many", NOW).await;
    give(&t, 1, ASH, None).await;
    give(&t, 2, ASH, None).await;
    give(&t, 3, MISTY, None).await;
    let touched = set_lock(&t.app, ASH, &[1, 2, 3, 1], true)
        .await
        .expect("lock");
    assert_eq!(touched, [1, 2]);
    assert_eq!(
        t.scalar("SELECT count(*) FROM pokemon_owned WHERE locked = 1")
            .await,
        2
    );
    t.close().await;
}

#[tokio::test]
async fn sorting_by_number_is_all_or_nothing() {
    let t = TestApp::new("pc-sort", NOW).await;
    give(&t, 1, ASH, Some(0)).await;
    give(&t, 2, ASH, Some(1)).await;
    give(&t, 3, ASH, Some(7)).await;
    give(&t, 4, MISTY, Some(0)).await;
    t.sql("UPDATE pokemon_owned SET species_id = 25 WHERE id = 1")
        .await;
    t.sql("UPDATE pokemon_owned SET species_id = 1 WHERE id = 3")
        .await;
    t.sql(
        "CREATE TRIGGER boom BEFORE UPDATE OF pc_pos ON pokemon_owned WHEN NEW.id = 1
         BEGIN SELECT RAISE(ABORT, 'boom'); END",
    )
    .await;
    assert!(matches!(
        sort_by_number(&t.app, ASH).await,
        Err(UseCaseError::Db(_))
    ));
    assert_eq!(pos(&t, 3).await, 7, "rien n'est rangé à moitié");
    t.sql("DROP TRIGGER boom").await;
    assert_eq!(sort_by_number(&t.app, ASH).await.expect("tri"), 2);
    assert_eq!(
        (pos(&t, 3).await, pos(&t, 2).await, pos(&t, 1).await),
        (0, 1, 2)
    );
    assert_eq!(pos(&t, 4).await, 0, "le PC des autres ne bouge pas");
    t.close().await;
}
