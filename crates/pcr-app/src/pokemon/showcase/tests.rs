//! La vitrine de bout en bout : ajout et ses trois refus, place, retrait, bascule de la fiche, et
//! l'envoi dans un salon gardé par son délai.

use super::*;
use crate::testing::TestApp;

const ASH: i64 = 1;
const MISTY: i64 = 2;
const NOW: &str = "2026-11-27T12:00:00Z";

fn refusal<T: std::fmt::Debug>(result: Result<T, UseCaseError>) -> String {
    match result {
        Err(UseCaseError::Refused(refusal)) => refusal.text().to_owned(),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

/// Ash a les Pokémon 1 à 8 (des Pikachu), Ondine le 9.
async fn boxes(t: &TestApp) {
    for id in 1..=9 {
        let user = if id == 9 { MISTY } else { ASH };
        t.sql(format!(
            "INSERT INTO pokemon_owned (id, user_id, species_id, origin, obtained_at)
             VALUES ({id}, {user}, 25, 'capture', 1)"
        ))
        .await;
    }
}

fn ids(showcase: &Showcase) -> Vec<i64> {
    showcase.pokemon.iter().map(|found| found.id).collect()
}

#[tokio::test]
async fn exposing_placing_and_withdrawing() {
    let t = TestApp::new("showcase", NOW).await;
    boxes(&t).await;
    for id in 1..=3 {
        expose(&t.app, ASH, id, None).await.expect("expose");
    }
    let changed = expose(&t.app, ASH, 4, Some(1)).await.expect("expose first");
    assert!(changed.individual.showcase);
    assert_eq!(ids(&changed.showcase), [4, 1, 2, 3]);
    assert_eq!(
        refusal(expose(&t.app, ASH, 4, None).await),
        "❌ Le Pokémon #4 est déjà dans ta vitrine."
    );
    assert_eq!(
        refusal(expose(&t.app, ASH, 9, None).await),
        "❌ Le Pokémon #9 n'est pas dans ta boîte."
    );
    for id in 5..=6 {
        expose(&t.app, ASH, id, None).await.expect("expose");
    }
    assert_eq!(
        refusal(expose(&t.app, ASH, 7, None).await),
        "❌ Ta vitrine est pleine (6/6) : retires-en un d'abord."
    );
    let moved = place(&t.app, ASH, 4, 9).await.expect("place");
    assert_eq!(ids(&moved.showcase), [1, 2, 3, 5, 6, 4]);
    assert_eq!(
        refusal(place(&t.app, ASH, 7, 1).await),
        "❌ Le Pokémon #7 n'est pas dans ta vitrine."
    );
    let gone = withdraw(&t.app, ASH, 2).await.expect("withdraw");
    assert!(!gone.individual.showcase);
    assert_eq!(ids(&gone.showcase), [1, 3, 5, 6, 4]);
    assert_eq!(
        refusal(withdraw(&t.app, ASH, 2).await),
        "❌ Le Pokémon #2 n'est pas dans ta vitrine."
    );
    // La fiche bascule : exposé, retiré.
    assert!(
        toggle(&t.app, ASH, 7)
            .await
            .expect("toggle")
            .individual
            .showcase
    );
    assert!(
        !toggle(&t.app, ASH, 7)
            .await
            .expect("toggle")
            .individual
            .showcase
    );
    assert_eq!(
        refusal(toggle(&t.app, MISTY, 7).await),
        "❌ Le Pokémon #7 n'est pas dans cette boîte."
    );
    t.close().await;
}

#[tokio::test]
async fn sharing_waits_for_its_cooldown_unless_released() {
    let t = TestApp::new("showcase-share", NOW).await;
    boxes(&t).await;
    assert_eq!(
        refusal(claim_share(&t.app, ASH).await),
        "❌ Ta vitrine est vide."
    );
    expose(&t.app, ASH, 1, None).await.expect("expose");
    let share = claim_share(&t.app, ASH).await.expect("claim");
    assert_eq!(ids(&share.showcase), [1]);
    let retry = share.shared_at / 1000 + 3600;
    assert_eq!(
        refusal(claim_share(&t.app, ASH).await),
        format!(
            "⏳ Ta vitrine a déjà été montrée il y a peu : prochain envoi possible <t:{retry}:R>."
        )
    );
    release_share(&t.app, ASH, share.shared_at)
        .await
        .expect("release");
    claim_share(&t.app, ASH).await.expect("claim again");
    // Une heure plus tard, l'envoi repart.
    let later = t.at("2026-11-27T13:00:00Z");
    claim_share(&later, ASH).await.expect("after the cooldown");
    t.close().await;
}

/// Une panne au rangement annule l'ajout : le Pokémon n'est pas exposé à moitié.
#[tokio::test]
async fn a_failed_placing_exposes_nothing() {
    let t = TestApp::new("showcase-atomic", NOW).await;
    boxes(&t).await;
    expose(&t.app, ASH, 1, None).await.expect("expose");
    // L'ajout passe (de NULL à une place) ; le rangement, qui déplace un exposé, tombe.
    t.sql(
        "CREATE TRIGGER panne BEFORE UPDATE OF showcase_pos ON pokemon_owned
         WHEN OLD.showcase_pos IS NOT NULL AND NEW.showcase_pos IS NOT NULL
         BEGIN SELECT RAISE(ABORT, 'panne'); END;",
    )
    .await;
    assert!(matches!(
        expose(&t.app, ASH, 2, Some(1)).await,
        Err(UseCaseError::Db(_))
    ));
    assert_eq!(ids(&view(&t.app, ASH).await.expect("view")), [1]);
    t.close().await;
}

/// Un ordre venu d'une page périmée ne range que les Pokémon encore exposés et encore à lui.
#[tokio::test]
async fn an_order_moves_only_what_is_still_shown() {
    let t = TestApp::new("showcase-order", NOW).await;
    boxes(&t).await;
    for id in [1, 2] {
        expose(&t.app, ASH, id, None).await.expect("expose");
    }
    let mut conn = t.app.db.writer().acquire().await.expect("conn");
    let moved = db::order(&mut conn, ASH, &[9, 3, 2, 1])
        .await
        .expect("order");
    drop(conn);
    assert_eq!(moved, 2);
    assert_eq!(ids(&view(&t.app, ASH).await.expect("view")), [2, 1]);
    assert_eq!(
        t.scalar("SELECT count(*) FROM pokemon_owned WHERE showcase_pos IS NOT NULL")
            .await,
        2
    );
    t.close().await;
}
