use rand::{SeedableRng, rngs::StdRng};

use super::*;
use crate::config::Pokemon;

fn config() -> Pokemon {
    Pokemon::default()
}

#[test]
fn bait_doubles_the_odds_up_to_its_cap() {
    let safari = config().safari;
    let factors: Vec<f64> = (0..4).map(|stacks| bait_factor(&safari, stacks)).collect();
    assert_eq!(factors, [1.0, 2.0, 4.0, 4.0]);
    assert!(!bait_capped(&safari, 1));
    assert!(bait_capped(&safari, 2));
}

#[test]
fn each_bait_makes_the_pokemon_more_nervous() {
    let safari = config().safari;
    let chances: Vec<f64> = (0..3).map(|stacks| flee_chance(&safari, stacks)).collect();
    for (chance, expected) in chances.iter().zip([0.05, 0.08, 0.11]) {
        assert!((chance - expected).abs() < 1e-9, "{chance} ≠ {expected}");
    }
}

#[test]
fn the_safari_ball_and_bait_multiply_the_wild_formula() {
    let config = config();
    let base = catch_probability(&config, 45, 0);
    assert!((base - 45.0 * 1.5 / 765.0).abs() < 1e-12);
    let baited = catch_probability(&config, 45, 2);
    assert!((baited - 45.0 * 1.5 * 4.0 / 765.0).abs() < 1e-12);
    // Le plancher de capture vaut aussi au parc.
    let legendary = catch_probability(&config, 3, 0);
    assert!((legendary - 10.0 * 1.5 / 765.0).abs() < 1e-12);
}

#[test]
fn a_bait_is_drawn_at_the_nervousness_before_the_berry() {
    let config = config();
    let bait = |stacks, roll| resolve(&config, Action::Bait, 45, stacks, (roll, 0.0));
    assert_eq!(bait(0, 0.04), Outcome::BaitFled);
    assert_eq!(bait(0, 0.06), Outcome::Bait);
    assert_eq!(bait(1, 0.07), Outcome::BaitFled);
    assert_eq!(bait(1, 0.09), Outcome::Bait);
}

#[test]
fn a_missed_ball_can_scare_the_pokemon_away() {
    let config = config();
    let ball = |stacks, rolls| resolve(&config, Action::Ball, 45, stacks, rolls);
    assert_eq!(ball(0, (0.999, 0.04)), Outcome::MissFled);
    assert_eq!(ball(0, (0.999, 0.06)), Outcome::Miss);
    assert_eq!(ball(2, (0.999, 0.10)), Outcome::MissFled);
    assert_eq!(ball(2, (0.999, 0.12)), Outcome::Miss);
    let probability = catch_probability(&config, 45, 0);
    assert_eq!(ball(0, (probability - 1e-6, 0.0)), Outcome::Catch);
}

#[test]
fn fleeing_fails_one_time_in_ten() {
    let config = config();
    let flee = |roll| resolve(&config, Action::Flee, 45, 0, (roll, 0.0));
    assert_eq!(flee(0.09), Outcome::FleeFailed);
    assert_eq!(flee(0.11), Outcome::Fled);
}

#[test]
fn outcomes_keep_their_v1_keys() {
    for key in [
        "CATCH",
        "MISS",
        "MISS_FLED",
        "FLED",
        "FLEE_FAILED",
        "BAIT",
        "BAIT_FLED",
    ] {
        assert_eq!(Outcome::from_key(key).map(Outcome::key), Some(key));
    }
    assert!(Outcome::Catch.next_encounter());
    assert!(!Outcome::FleeFailed.next_encounter());
    assert!(!Outcome::Bait.next_encounter());
}

#[test]
fn targeted_generations_are_cleaned_and_all_means_none() {
    assert_eq!(generations("2", 2), Some(vec![2]));
    assert_eq!(generations("2,1", 2), None, "toutes : pas de filtre");
    assert_eq!(generations("1,1,9", 3), Some(vec![1]));
    assert_eq!(generations("", 2), None);
    assert_eq!(generations("x", 2), None);
    assert_eq!(encode_generations(&[1, 3]), "1,3");
}

#[test]
fn an_encounter_comes_only_from_targeted_generations() {
    let config = config();
    let draw = Draw::new(&config, 2);
    let mut rng = StdRng::seed_from_u64(7);
    for _ in 0..50 {
        let encounter = roll(&draw, Some(&[2]), &[], &mut rng).expect("pool");
        assert_eq!(encounter.species.generation, 2);
    }
    let choices = generation_choices(&draw);
    assert_eq!(
        choices.iter().map(|c| c.generation).collect::<Vec<_>>(),
        [1, 2]
    );
    assert!(choices.iter().all(|choice| choice.species > 0));
}

#[test]
fn a_visit_lasts_as_long_as_its_park_with_a_floor() {
    let safari = config().safari;
    let hour = 3_600_000;
    assert_eq!(session_expiry(&safari, 0, Some(10 * hour)), 10 * hour);
    assert_eq!(session_expiry(&safari, 0, Some(hour / 6)), hour);
    assert_eq!(session_expiry(&safari, 0, None), hour);
}

#[test]
fn a_paid_entry_waits_twelve_hours() {
    let safari = config().safari;
    let hour = 3_600_000;
    assert_eq!(paid_retry_at(&safari, None, 100 * hour), None);
    assert_eq!(
        paid_retry_at(&safari, Some(95 * hour), 100 * hour),
        Some(107 * hour)
    );
    assert_eq!(paid_retry_at(&safari, Some(88 * hour), 100 * hour), None);
}

#[test]
fn the_buttons_keep_their_v1_ids() {
    for id in [
        "poke_safari_enter|4",
        "poke_safari_gens|park|4",
        "poke_safari_gens|paid|0",
        "poke_safari_go|park|4|1,2",
        "poke_safari_go|paid|0|2",
        "poke_safari_cancel",
        "poke_safari_ball|7|25",
        "poke_safari_bait|7|3",
        "poke_safari_flee|7|1",
        "poke_safari_share|7",
        "poke_safari_live|7",
    ] {
        let button = Button::parse(id).expect(id);
        assert_eq!(button.encode(), id);
    }
    assert_eq!(Button::parse("poke_safari_ball|7|0"), None);
    assert_eq!(Button::parse("poke_safari_gens|park|0"), None);
}

#[test]
fn the_pokedex_line_tells_what_the_encounter_brings() {
    assert_eq!(text::owned_line(0, 0, false, false), "🆕 Il te manque !");
    assert_eq!(text::owned_line(3, 0, false, false), "✅ Déjà capturé (×3)");
    assert_eq!(
        text::owned_line(0, 1, false, true),
        "✅ Déjà capturé (en shiny)"
    );
    assert_eq!(
        text::owned_line(1, 0, true, false),
        "🆕 Shiny inédit ! (tu as la normale)"
    );
    assert_eq!(
        text::owned_line(0, 0, true, true),
        "🆕 Shiny inédit, et l'espèce lui manque !"
    );
}

#[test]
fn a_miss_says_the_same_pokemon_stays_unless_the_visit_is_over() {
    let safari = config().safari;
    assert_eq!(
        text::outcome_line(Outcome::Miss, "Marill", &safari, false),
        "❌ Raté ! Ta Safari Ball n'a pas suffi, mais **Marill** est toujours là !"
    );
    assert_eq!(
        text::outcome_line(Outcome::Miss, "Marill", &safari, true),
        "❌ Raté ! **Marill** s'est dégagé de ta Safari Ball."
    );
}
