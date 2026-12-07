//! La rencontre d'une mue (Munja) : réservée à son dresseur, elle s'enfuit au hasard après un raté,
//! et sa capture n'appelle personne dans le salon.

use std::convert::Infallible;

use super::*;

/// Des tirages dans l'ordre : le lancer, puis la fuite.
struct Seq(Vec<u64>);

impl rand::TryRng for Seq {
    type Error = Infallible;

    fn try_next_u32(&mut self) -> Result<u32, Infallible> {
        Ok(u32::try_from(self.try_next_u64()? >> 32).unwrap_or(u32::MAX))
    }

    fn try_next_u64(&mut self) -> Result<u64, Infallible> {
        Ok(if self.0.is_empty() {
            u64::MAX
        } else {
            self.0.remove(0)
        })
    }

    fn try_fill_bytes(&mut self, dst: &mut [u8]) -> Result<(), Infallible> {
        dst.fill(0);
        Ok(())
    }
}

/// Munja sorti de la mue, réservé à Ash : rend son numéro.
async fn shed(t: &TestApp) -> i64 {
    t.sql(format!(
        "INSERT INTO pokemon_spawns (id, species_id, catch_rate, rarity, status, fished, reserved_for,
                                     spawned_at, flees_at)
         VALUES (92, 292, 45, 'PEU_COMMUN', 'FISHING', 0, {ASH}, {NOW_MS}, {})",
        NOW_MS + 300_000
    ))
    .await;
    92
}

#[tokio::test]
async fn a_miss_lets_it_flee_with_the_configured_chance() {
    let t = TestApp::new("throw-shed-flee", NOW).await;
    grant(&t, ASH, 1000).await;
    let id = shed(&t).await;
    // Raté, puis un tirage au-dessus de la chance de fuite : il reste.
    let stays = throw(
        &t.app,
        &request(ASH, id, "poke"),
        &mut Seq(vec![u64::MAX, u64::MAX]),
    )
    .await
    .expect("throw");
    assert!(matches!(stays.outcome, Outcome::Miss { .. }));
    assert_eq!(
        t.scalar("SELECT count(*) FROM pokemon_spawns WHERE id = 92 AND status = 'FISHING'")
            .await,
        1
    );
    // Raté, puis un tirage sous la chance de fuite : il part, et le lancer est payé.
    // Après le délai entre deux lancers.
    let later = t.at("2026-11-27T12:00:10Z");
    let fled = throw(
        &later,
        &request(ASH, id, "poke"),
        &mut Seq(vec![u64::MAX, 0]),
    )
    .await
    .expect("throw");
    assert!(matches!(fled.outcome, Outcome::MissFled { .. }));
    assert!(fled.outcome.is_final());
    assert_eq!(
        t.scalar("SELECT count(*) FROM pokemon_spawns WHERE id = 92 AND status = 'FLED'")
            .await,
        1
    );
    assert_eq!(balance(&t, ASH).await, 800);
    t.close().await;
}

#[tokio::test]
async fn a_fishing_bite_never_flees_on_a_miss() {
    let t = TestApp::new("throw-fished-no-flee", NOW).await;
    grant(&t, ASH, 1000).await;
    t.sql(format!(
        "INSERT INTO pokemon_spawns (id, species_id, catch_rate, rarity, status, fished, reserved_for,
                                     spawned_at, flees_at)
         VALUES (93, 129, 255, 'COMMUN', 'FISHING', 1, {ASH}, {NOW_MS}, {})",
        NOW_MS + 60_000
    ))
    .await;
    let thrown = throw(
        &t.app,
        &request(ASH, 93, "poke"),
        &mut Seq(vec![u64::MAX, 0]),
    )
    .await
    .expect("throw");
    assert!(matches!(thrown.outcome, Outcome::Miss { .. }));
    t.close().await;
}

#[tokio::test]
async fn its_capture_calls_no_one_to_the_channel() {
    let t = TestApp::new("throw-shed-catch", NOW).await;
    grant(&t, ASH, 1000).await;
    let id = shed(&t).await;
    let result = outcome(&t.app, &request(ASH, id, "poke"), &mut caught()).await;
    assert!(matches!(result, Outcome::Catch { .. }));
    assert_eq!(
        t.scalar("SELECT count(*) FROM pokemon_owned WHERE user_id = 1 AND species_id = 292")
            .await,
        1
    );
    assert_eq!(
        t.scalar("SELECT count(*) FROM pokemon_spawns WHERE status = 'ACTIVE'")
            .await,
        0,
        "une mue n'appelle pas de Pokémon dans le salon"
    );
    t.close().await;
}

#[tokio::test]
async fn what_it_holds_goes_to_its_trainer_never_to_the_channel() {
    let t = TestApp::new("throw-shed-held", NOW).await;
    grant(&t, ASH, 1000).await;
    let id = shed(&t).await;
    t.sql("UPDATE pokemon_spawns SET held_item = 'pepite' WHERE id = 92")
        .await;
    // Un tirage à 0 lâcherait l'objet dans le salon, s'il s'agissait d'une apparition du salon.
    let result = outcome(&t.app, &request(ASH, id, "poke"), &mut caught()).await;
    assert!(matches!(result, Outcome::Catch { held: Some(ref held), .. } if !held.dropped));
    assert_eq!(t.scalar("SELECT count(*) FROM pokemon_drops").await, 0);
    assert_eq!(
        t.scalar("SELECT count FROM pokemon_inventory WHERE user_id = 1 AND item_key = 'pepite'")
            .await,
        1
    );
    t.close().await;
}
