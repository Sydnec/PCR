//! Les quêtes de bout en bout : un tirage par période pour tous, l'avancée lue dans les journaux, une
//! récompense payée une seule fois, encore réclamable la période d'après, et rendue par une panne.

use pcr_db::pokemon::collection::{self, NewOwned};
use rand::{SeedableRng as _, rngs::StdRng};

use super::*;
use crate::testing::TestApp;

const ASH: i64 = 1;
const MISTY: i64 = 2;
/// Un mardi.
const NOW: &str = "2026-12-22T12:00:00Z";
const TOMORROW: &str = "2026-12-23T12:00:00Z";

fn rng() -> StdRng {
    StdRng::seed_from_u64(5)
}

fn ms(at: &str) -> i64 {
    crate::testing::at(at).as_millisecond()
}

fn refusal<T: std::fmt::Debug>(result: Result<T, UseCaseError>) -> String {
    match result {
        Err(UseCaseError::Refused(refusal)) => refusal.text().to_owned(),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

/// Un jour à une seule quête : 2 captures, une Super Ball ; son bonus, un Super Bonbon.
async fn draw_day(t: &TestApp, day: &str) {
    t.sql(format!(
        r#"INSERT INTO pokemon_quests (scope, period, slot, kind, target, reward) VALUES
           ('day', '{day}', 0, 'captures', 2, '[["ball_super",1]]'),
           ('day', '{day}', 1, 'bonus', 1, '[["super_bonbon",1],["appat",1]]')"#
    ))
    .await;
}

async fn catch(t: &TestApp, species: i64, origin: &str, at: &str) {
    let mut conn = t.app.db.writer().acquire().await.expect("conn");
    let owned = NewOwned {
        user: ASH,
        species,
        shiny: false,
        sex: None,
        form: None,
        ball: None,
        origin,
        locked: false,
        obtained_at: ms(at),
    };
    collection::insert(&mut conn, &owned).await.expect("caught");
}

async fn held(t: &TestApp, item: &str) -> i64 {
    t.scalar(format!(
        "SELECT coalesce(sum(count), 0) FROM pokemon_inventory
          WHERE user_id = {ASH} AND item_key = '{item}'"
    ))
    .await
}

#[tokio::test]
async fn everyone_reads_the_same_draw() {
    let t = TestApp::new("quests-draw", NOW).await;
    assert_eq!(pending(&t.app, ASH).await.expect("pending"), 0);
    let first = view(&t.app, ASH, &mut rng()).await.expect("view");
    let second = view(&t.app, MISTY, &mut StdRng::seed_from_u64(99))
        .await
        .expect("view");
    assert_eq!(first, second);
    assert_eq!(first.current.len(), 2);
    assert!(first.current.iter().all(|board| board.entries.len() == 3));
    assert!(first.late.is_empty());
    t.close().await;
}

#[tokio::test]
async fn a_finished_quest_pays_once_with_its_bonus() {
    let t = TestApp::new("quests-claim", NOW).await;
    draw_day(&t, "2026-12-22").await;
    catch(&t, 16, "capture", NOW).await;
    // La veille ne compte pas, ni un Pokémon reçu autrement.
    catch(&t, 19, "capture", "2026-12-21T12:00:00Z").await;
    catch(&t, 10, "echange", NOW).await;
    assert_eq!(refusal(claim(&t.app, ASH).await), rules::NOTHING);
    catch(&t, 16, "safari", NOW).await;
    assert_eq!(pending(&t.app, ASH).await.expect("pending"), 2);

    let claimed = claim(&t.app, ASH).await.expect("claimed");
    assert_eq!(claimed.rewards.len(), 2);
    assert_eq!(held(&t, "ball_super").await, 1);
    assert_eq!(held(&t, "super_bonbon").await, 1);
    assert_eq!(
        t.scalar("SELECT count(*) FROM pokemon_ball_units WHERE user_id = 1 AND ball = 'appat'")
            .await,
        1
    );
    assert_eq!(refusal(claim(&t.app, ASH).await), rules::NOTHING);
    assert_eq!(held(&t, "ball_super").await, 1);
    t.close().await;
}

/// Seule la première capture d'une espèce est nouvelle.
#[tokio::test]
async fn the_capture_journal_knows_a_new_species() {
    let t = TestApp::new("quests-new", NOW).await;
    catch(&t, 10, "echange", NOW).await;
    catch(&t, 10, "capture", NOW).await;
    catch(&t, 16, "capture", NOW).await;
    catch(&t, 16, "safari", NOW).await;
    assert_eq!(t.scalar("SELECT count(*) FROM pokemon_captures").await, 3);
    assert_eq!(
        t.scalar("SELECT species_id FROM pokemon_captures WHERE is_new = 1")
            .await,
        16
    );
    t.close().await;
}

#[tokio::test]
async fn yesterday_can_still_be_claimed_but_not_the_day_before() {
    let t = TestApp::new("quests-late", NOW).await;
    draw_day(&t, "2026-12-22").await;
    for _ in 0..2 {
        catch(&t, 16, "capture", NOW).await;
    }
    let after = t.at("2026-12-24T12:00:00Z");
    assert_eq!(pending(&after, ASH).await.expect("pending"), 0);
    let tomorrow = t.at(TOMORROW);
    let seen = view(&tomorrow, ASH, &mut rng()).await.expect("view");
    assert_eq!(seen.late.len(), 1);
    assert_eq!(seen.claimable(), 2);
    claim(&tomorrow, ASH).await.expect("claimed");
    assert_eq!(held(&t, "ball_super").await, 1);
    t.close().await;
}

/// La quête de la semaine compte les quêtes du jour finies, réclamées ou non, sans les bonus.
#[tokio::test]
async fn the_week_counts_finished_daily_quests() {
    let t = TestApp::new("quests-week", TOMORROW).await;
    t.sql(
        r#"INSERT INTO pokemon_quests (scope, period, slot, kind, target, reward) VALUES
           ('week', '2026-12-21', 0, 'dailyQuests', 2, '[["ball_super",5]]')"#,
    )
    .await;
    for day in ["2026-12-22", "2026-12-23"] {
        draw_day(&t, day).await;
        assert_eq!(held(&t, "ball_super").await, 0);
        for _ in 0..2 {
            catch(&t, 16, "capture", &format!("{day}T12:00:00Z")).await;
        }
    }
    claim(&t.app, ASH).await.expect("claimed");
    // Deux jours à une Super Ball, et cinq pour la semaine.
    assert_eq!(held(&t, "ball_super").await, 7);
    t.close().await;
}

/// Les autres journaux : lancers du salon (ni touche, ni lancer rendu), pêche, loterie, œufs,
/// évolution.
#[tokio::test]
async fn progress_reads_every_journal() {
    let t = TestApp::new("quests-journals", NOW).await;
    let now = ms(NOW);
    t.sql(format!(
        "INSERT INTO pokemon_spawns
             (id, species_id, catch_rate, rarity, status, fished, reserved_for, spawned_at) VALUES
             (1, 16, 255, 'COMMUN', 'FLED', 0, NULL, {now}),
             (2, 129, 255, 'COMMUN', 'FLED', 1, {ASH}, {now});
         INSERT INTO pokemon_throws (spawn_id, user_id, ball, cost, result, thrown_at) VALUES
             (1, {ASH}, 'poke', 100, 'MISS', {now}), (1, {ASH}, 'poke', 0, 'VOID', {now}),
             (1, {MISTY}, 'poke', 100, 'MISS', {now}), (2, {ASH}, 'poke', 100, 'MISS', {now});
         INSERT INTO pokemon_lottery_draws (user_id, won, drawn_at) VALUES ({ASH}, 0, {now});
         INSERT INTO pokemon_evolutions (user_id, from_species_id, to_species_id, duplicates_spent,
             points_spent, created_at) VALUES ({ASH}, 16, 17, 2, 1500, {now});
         INSERT INTO pokemon_eggs (user_id, species_id, father_species_id, mother_species_id, status,
             hatch_messages, laid_at, hatch_at, hatched_at)
             VALUES ({ASH}, 172, 25, 25, 'HATCHED', 200, 1, {now}, {now});"
    ))
    .await;
    let mut conn = t.app.db.reader().acquire().await.expect("conn");
    let day = Period::at(Scope::Day, t.app.clock.now());
    let read = activity(&mut conn, ASH, day).await.expect("activity");
    drop(conn);
    assert_eq!(
        read,
        Activity {
            throws: 1,
            lottery: 1,
            fishing: 1,
            evolutions: 1,
            laid: 0,
            hatched: 1,
            ..Activity::default()
        }
    );
    t.close().await;
}

#[tokio::test]
async fn a_failure_gives_nothing_and_keeps_the_claim() {
    let t = TestApp::new("quests-atomic", NOW).await;
    draw_day(&t, "2026-12-22").await;
    for _ in 0..2 {
        catch(&t, 16, "capture", NOW).await;
    }
    t.sql(
        "CREATE TRIGGER panne BEFORE INSERT ON pokemon_ball_units
         BEGIN SELECT RAISE(ABORT, 'panne'); END",
    )
    .await;
    assert!(matches!(claim(&t.app, ASH).await, Err(UseCaseError::Db(_))));
    assert_eq!(held(&t, "ball_super").await, 0);
    t.sql("DROP TRIGGER panne").await;
    assert_eq!(pending(&t.app, ASH).await.expect("pending"), 2);
    claim(&t.app, ASH).await.expect("claimed");
    t.close().await;
}

#[tokio::test]
async fn closed_quests_are_refused() {
    let t = TestApp::new("quests-closed", NOW).await;
    crate::config::set(&t.app, "pokemon.quests.enabled", "non", 1)
        .await
        .expect("set");
    assert_eq!(refusal(view(&t.app, ASH, &mut rng()).await), rules::CLOSED);
    assert_eq!(refusal(claim(&t.app, ASH).await), rules::CLOSED);
    t.close().await;
}
