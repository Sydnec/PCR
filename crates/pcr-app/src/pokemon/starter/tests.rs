//! Le starter de génération de bout en bout (valeurs de `test/starters.test.js` en v1) : le choix et
//! ses refus, les paliers rattrapés en cascade, une panne qui ne donne rien, et le rattrapage du
//! démarrage.

use pcr_core::pokemon::charms::required;
use rand::{SeedableRng as _, rngs::StdRng};

use super::*;
use crate::testing::TestApp;

const ASH: i64 = 1;
/// La 2ᵉ génération est ouverte : le choix aussi.
const NOW: &str = "2026-11-27T12:00:00Z";
const CHIKORITA: u16 = 152;
const CYNDAQUIL: u16 = 155;

fn rng() -> StdRng {
    StdRng::seed_from_u64(7)
}

fn refusal<T: std::fmt::Debug>(result: Result<T, UseCaseError>) -> String {
    match result {
        Err(UseCaseError::Refused(refusal)) => refusal.text().to_owned(),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

/// `user` possède déjà ces espèces, une fois chacune.
async fn own(t: &TestApp, user: i64, species: impl IntoIterator<Item = u16>) {
    for id in species {
        t.sql(format!(
            "INSERT INTO pokemon_owned (user_id, species_id, origin, obtained_at)
             VALUES ({user}, {id}, 'capture', 1)"
        ))
        .await;
    }
}

/// Les espèces à compter en 2ᵉ génération, hors la lignée de Germignon.
fn gen2_without_chikorita_line() -> Vec<u16> {
    required(2)
        .map(|s| s.id)
        .filter(|id| !(152..=154).contains(id))
        .collect()
}

#[tokio::test]
async fn the_choice_gives_stage_one_once_and_for_all() {
    let t = TestApp::new("starter-choose", NOW).await;
    let chosen = choose(&t.app, ASH, CYNDAQUIL, &mut rng())
        .await
        .expect("chosen");
    assert_eq!((chosen.generation, chosen.species.name), (2, "Héricendre"));
    assert!(chosen.rewards.is_empty());
    assert_eq!(
        t.scalar(
            "SELECT count(*) FROM pokemon_owned
              WHERE user_id = 1 AND species_id = 155 AND origin = 'starter' AND ball IS NULL"
        )
        .await,
        1
    );
    // Définitif : ni un autre starter, ni le même.
    let already = rules::already_chosen("Héricendre", 2);
    assert_eq!(
        refusal(choose(&t.app, ASH, CHIKORITA, &mut rng()).await),
        already
    );
    assert_eq!(refusal(ask(&t.app, ASH, CHIKORITA).await), already);
    assert_eq!(t.scalar("SELECT count(*) FROM pokemon_owned").await, 1);
    // Le panneau : son starter, aucun palier atteint.
    let view = view(&t.app, ASH).await.expect("view");
    assert_eq!(view.len(), 1);
    assert_eq!(view[0].chosen.map(|s| s.name), Some("Héricendre"));
    assert_eq!(view[0].progress.have, 1);
    assert!(
        view[0]
            .tiers
            .iter()
            .all(|tier| !tier.given && !tier.reached)
    );
    t.close().await;
}

#[tokio::test]
async fn a_choice_is_refused_outside_the_offer() {
    let t = TestApp::new("starter-refusals", NOW).await;
    assert_eq!(
        refusal(choose(&t.app, ASH, 1, &mut rng()).await),
        rules::NOT_OFFERED
    );
    // La 1ʳᵉ génération seule : rien à choisir.
    let october = t.at("2026-10-01T12:00:00Z");
    assert_eq!(
        refusal(choose(&october, ASH, CYNDAQUIL, &mut rng()).await),
        rules::NOT_OFFERED
    );
    assert!(view(&october, ASH).await.expect("view").is_empty());
    assert_eq!(t.scalar("SELECT count(*) FROM pokemon_starters").await, 0);
    t.close().await;
}

/// Un choix tardif rattrape tout : chaque récompense compte au Pokédex et atteint la suivante, jusqu'au
/// stade 1 shiny ; le Pokédex complété donne aussi le Charme Chroma.
#[tokio::test]
async fn a_late_choice_catches_up_every_tier_in_cascade() {
    let t = TestApp::new("starter-cascade", NOW).await;
    own(&t, ASH, gen2_without_chikorita_line()).await;
    let chosen = choose(&t.app, ASH, CHIKORITA, &mut rng())
        .await
        .expect("chosen");
    let rewards: Vec<(u32, &str, bool)> = chosen
        .rewards
        .iter()
        .map(|r| (r.percent, r.species.name, r.shiny))
        .collect();
    assert_eq!(
        rewards,
        [
            (33, "Macronium", false),
            (66, "Méganium", false),
            (100, "Germignon", true)
        ]
    );
    assert_eq!(chosen.charms, [2]);
    assert_eq!(
        t.scalar("SELECT count(*) FROM pokemon_starter_rewards")
            .await,
        3
    );
    assert_eq!(
        t.scalar("SELECT count(*) FROM pokemon_owned WHERE species_id = 152 AND is_shiny = 1")
            .await,
        1
    );
    // Rien de plus à donner : la vérification se rappelle sans effet.
    let config = t.app.game_config();
    let mut tx = t.app.db.writer().begin().await.expect("tx");
    let again = check(&mut tx, &config, 2, ASH, 0, &mut rng())
        .await
        .expect("check");
    assert!(again.is_empty());
    // L'écrivain unique est rendu avant de fermer la base.
    drop(tx);
    t.close().await;
}

/// Une panne au don annule tout : ni choix revendiqué, ni Pokémon, ni palier.
#[tokio::test]
async fn a_failed_gift_claims_nothing() {
    let t = TestApp::new("starter-atomic", NOW).await;
    t.sql(
        "CREATE TRIGGER panne BEFORE INSERT ON pokemon_owned
         BEGIN SELECT RAISE(ABORT, 'panne'); END;",
    )
    .await;
    assert!(matches!(
        choose(&t.app, ASH, CYNDAQUIL, &mut rng()).await,
        Err(UseCaseError::Db(_))
    ));
    assert_eq!(t.scalar("SELECT count(*) FROM pokemon_starters").await, 0);
    t.close().await;
}

/// Au démarrage : un choix sans stade 1 (une coupure v1 entre les deux) le reçoit, et les paliers
/// dus suivent.
#[tokio::test]
async fn the_startup_repair_gives_what_a_cut_left_behind() {
    let t = TestApp::new("starter-repair", NOW).await;
    let required: Vec<u16> = required(2)
        .map(|s| s.id)
        .filter(|id| *id != CYNDAQUIL)
        .take(31)
        .collect();
    own(&t, ASH, required).await;
    t.sql("INSERT INTO pokemon_starters (user_id, generation, species_id, chosen_at) VALUES (1, 2, 155, 1)")
        .await;
    let repaired = repair(&t.app, &mut rng()).await.expect("repair");
    assert_eq!(repaired.len(), 1);
    let rewards: Vec<(u32, &str)> = repaired[0]
        .rewards
        .iter()
        .map(|r| (r.percent, r.species.name))
        .collect();
    assert_eq!(rewards, [(33, "Feurisson")]);
    assert_eq!(
        t.scalar("SELECT count(*) FROM pokemon_owned WHERE species_id = 155")
            .await,
        1
    );
    // Une seconde fois, rien.
    assert!(repair(&t.app, &mut rng()).await.expect("repair").is_empty());
    t.close().await;
}
