//! La pêche de bout en bout : le lancer (Canne de base donnée, débit, touche réservée), une touche à
//! la fois puis sa fuite, les refus avec leurs chiffres, et une panne qui ne débite rien.

use pcr_db::pokemon::spawn::Status;
use rand::{SeedableRng as _, rngs::StdRng};

use super::*;
use crate::testing::TestApp;

const ASH: i64 = 1;
/// La 2ᵉ génération est ouverte : la pêche aussi.
const NOW: &str = "2026-11-27T12:00:00Z";
const NOW_MS: i64 = 1_795_780_800_000;

fn rng() -> StdRng {
    StdRng::seed_from_u64(3)
}

async fn credit(t: &TestApp, points: i64) {
    t.sql(format!(
        "INSERT INTO points (user_id, balance) VALUES ({ASH}, {points})"
    ))
    .await;
}

fn refusal<T: std::fmt::Debug>(result: Result<T, UseCaseError>) -> String {
    match result {
        Err(UseCaseError::Refused(refusal)) => refusal.text().to_owned(),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[tokio::test]
async fn a_cast_debits_the_rod_and_reserves_the_bite() {
    let t = TestApp::new("fishing-cast", NOW).await;
    credit(&t, 1_000).await;
    let view = view(&t.app, ASH).await.expect("view");
    assert!(view.open && view.touch.is_none());
    let owned: Vec<(&str, bool)> = view.rods.iter().map(|r| (r.key, r.owned)).collect();
    assert_eq!(
        owned,
        [
            ("canne", true),
            ("super_canne", false),
            ("mega_canne", false)
        ]
    );
    // La lecture n'écrit rien : la Canne arrive au premier lancer.
    assert_eq!(t.scalar("SELECT count(*) FROM pokemon_inventory").await, 0);

    let Cast::Bitten {
        touch,
        price,
        label,
    } = cast(&t.app, ASH, "canne", &mut rng()).await.expect("cast")
    else {
        panic!("expected a bite");
    };
    assert_eq!((price, label.as_str()), (100, "Canne"));
    let spawn = &touch.spawn;
    assert_eq!(spawn.status, Status::Fishing);
    assert!(spawn.fished);
    assert_eq!(spawn.reserved_for, Some(ASH));
    assert_eq!(spawn.flees_at, Some(NOW_MS + 120_000));
    assert!(
        rules::pool("old", 2)
            .iter()
            .any(|(s, _)| s.id == touch.species.id)
    );
    assert_eq!(
        t.scalar("SELECT balance FROM points WHERE user_id = 1")
            .await,
        900
    );
    assert_eq!(
        t.scalar("SELECT count(*) FROM points_log WHERE source = 'fishing' AND delta = -100")
            .await,
        1
    );
    assert_eq!(
        t.scalar("SELECT count FROM pokemon_inventory WHERE item_key = 'canne'")
            .await,
        1
    );

    // Une touche à la fois : la suivante est refusée sans rien débiter, la touche remise sous les
    // yeux.
    let again = cast(&t.app, ASH, "canne", &mut rng()).await.expect("cast");
    assert_eq!(again, Cast::Waiting(touch.clone()));
    assert_eq!(
        t.scalar("SELECT balance FROM points WHERE user_id = 1")
            .await,
        900
    );
    assert_eq!(view_touch(&t.app).await, Some(spawn.id));

    // Elle s'enfuit à son échéance : la pêche suivante la range et mord à nouveau.
    let later = t.at("2026-11-27T12:02:00Z");
    assert_eq!(view_touch(&later).await, None);
    assert!(matches!(
        cast(&later, ASH, "canne", &mut rng()).await,
        Ok(Cast::Bitten { .. })
    ));
    assert_eq!(
        t.scalar(&format!(
            "SELECT count(*) FROM pokemon_spawns WHERE id = {} AND status = 'FLED'",
            spawn.id
        ))
        .await,
        1
    );
    assert_eq!(
        t.scalar("SELECT balance FROM points WHERE user_id = 1")
            .await,
        800
    );
    t.close().await;
}

async fn view_touch(app: &App) -> Option<i64> {
    touch(app, ASH).await.expect("touch").map(|t| t.spawn.id)
}

#[tokio::test]
async fn a_cast_is_refused_with_the_numbers_and_costs_nothing() {
    let t = TestApp::new("fishing-refusals", NOW).await;
    credit(&t, 40).await;
    let config = t.app.game_config();
    assert_eq!(
        refusal(cast(&t.app, ASH, "canne", &mut rng()).await),
        rules::too_expensive("Canne", 100, 40)
    );
    assert_eq!(
        refusal(cast(&t.app, ASH, "super_canne", &mut rng()).await),
        rules::not_owned("Super Canne")
    );
    assert_eq!(
        refusal(cast(&t.app, ASH, "pepite", &mut rng()).await),
        rules::UNKNOWN_ROD
    );
    let october = t.at("2026-10-01T12:00:00Z");
    assert_eq!(
        refusal(cast(&october, ASH, "canne", &mut rng()).await),
        rules::cast_closed(&config.pokemon)
    );
    assert!(!view(&october, ASH).await.expect("view").open);
    // Rien n'a bougé : ni points, ni Canne, ni touche.
    assert_eq!(
        t.scalar("SELECT balance FROM points WHERE user_id = 1")
            .await,
        40
    );
    assert_eq!(t.scalar("SELECT count(*) FROM pokemon_inventory").await, 0);
    assert_eq!(t.scalar("SELECT count(*) FROM pokemon_spawns").await, 0);
    t.close().await;
}

/// Une panne à l'écriture de la touche annule tout : ni débit, ni Canne.
#[tokio::test]
async fn a_failed_bite_debits_nothing() {
    let t = TestApp::new("fishing-atomic", NOW).await;
    credit(&t, 1_000).await;
    t.sql(
        "CREATE TRIGGER panne BEFORE INSERT ON pokemon_spawns
         BEGIN SELECT RAISE(ABORT, 'panne'); END;",
    )
    .await;
    assert!(matches!(
        cast(&t.app, ASH, "canne", &mut rng()).await,
        Err(UseCaseError::Db(_))
    ));
    assert_eq!(
        t.scalar("SELECT balance FROM points WHERE user_id = 1")
            .await,
        1_000
    );
    assert_eq!(t.scalar("SELECT count(*) FROM pokemon_inventory").await, 0);
    t.close().await;
}
