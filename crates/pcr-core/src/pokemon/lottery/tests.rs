//! Valeurs de référence de la v1 (`test/lottery-charms.test.js`), le jour en heure de Paris.

use super::*;

fn at(s: &str) -> Timestamp {
    s.parse().expect("RFC 3339")
}

const RODS: [&str; 2] = ["super_canne", "mega_canne"];

#[test]
fn the_lottery_day_is_a_paris_day_and_comes_back_at_paris_midnight() {
    // En octobre, Paris a deux heures d'avance sur UTC.
    assert_eq!(day(at("2026-10-01T21:59:59Z")), "2026-10-01");
    assert_eq!(day(at("2026-10-01T22:00:00Z")), "2026-10-02");
    assert_eq!(
        next_draw(at("2026-10-01T11:13:00Z")),
        at("2026-10-01T22:00:00Z")
    );
    assert_eq!(
        next_draw(at("2026-12-31T12:00:00Z")),
        at("2026-12-31T23:00:00Z")
    );
}

#[test]
fn each_extra_copy_is_half_as_likely() {
    let config = Pokemon::default();
    assert_eq!(
        lot_at(&config, (2, 2), 0.7),
        2,
        "un lot d'un seul exemplaire"
    );
    // Poids 1, 0,5 et 0,25 : les bornes tombent à 1/1,75 et 1,5/1,75 du tirage.
    assert_eq!(lot_at(&config, (1, 3), 0.5), 1);
    assert_eq!(lot_at(&config, (1, 3), 0.7), 2);
    assert_eq!(lot_at(&config, (1, 3), 0.95), 3);
    assert_eq!(
        lot_at(&config, (1, 3), 0.999_999_9),
        3,
        "le dernier fait filet"
    );
}

#[test]
fn at_one_the_decay_disappears_and_a_silly_setting_falls_back_to_it() {
    for decay in [1.0, 0.0, -2.0, f64::NAN] {
        let mut config = Pokemon::default();
        config.lottery.lot_decay = decay;
        assert_eq!(lot_at(&config, (1, 3), 0.2), 1);
        assert_eq!(lot_at(&config, (1, 3), 0.5), 2);
        assert_eq!(lot_at(&config, (1, 3), 0.9), 3);
    }
}

#[test]
fn the_gate_follows_the_setting_and_a_nil_chance_never_wins() {
    let config = Pokemon::default();
    let chance = Table::Lottery.chance(&config, 1);
    assert!((chance - config.lottery.win_chance).abs() < 1e-12);
    assert!(draw_at(&config, 1, &[], [chance + 0.001, 0.0, 0.0]).is_none());
    let prize = draw_at(&config, 1, &[], [0.0, 0.0, 0.0]).expect("un lot");
    assert!(prize.quantity >= 1);
    let mut closed = Pokemon::default();
    closed.lottery.win_chance = 0.0;
    assert!(draw_at(&closed, 1, &[], [0.0, 0.0, 0.0]).is_none());
}

#[test]
fn an_item_without_lottery_weight_never_comes_out() {
    let config = Pokemon::default();
    for step in 0..100 {
        let roll = f64::from(step) / 100.0;
        let prize = draw_at(&config, 1, &[], [0.0, roll, 0.0]).expect("un lot");
        assert!(
            Table::Lottery.weight(&prize.item, &config, 1) > 0.0,
            "{}",
            prize.item.key
        );
    }
}

/// Les poids cumulés suivent l'ordre du catalogue : un balayage fin du second hasard passe par chaque
/// objet tiré.
fn sweep(config: &Pokemon, held: &[(String, i64)]) -> Vec<&'static str> {
    (0..1000)
        .map(|step| {
            draw_at(config, 2, held, [0.0, f64::from(step) / 1000.0, 0.0])
                .expect("un lot")
                .item
                .key
        })
        .collect()
}

#[test]
fn with_both_rods_the_lottery_gives_no_more_without_touching_the_gate() {
    let config = Pokemon::default();
    let both: Vec<(String, i64)> = RODS.iter().map(|key| ((*key).to_owned(), 1)).collect();
    assert!(sweep(&config, &[]).iter().any(|key| RODS.contains(key)));
    assert!(!sweep(&config, &both).iter().any(|key| RODS.contains(key)));
    assert!(chain_full(&config, &both, "super_canne"));
    let chance = Table::Lottery.chance(&config, 2);
    assert!(draw_at(&config, 2, &both, [chance - 0.0001, 0.5, 0.0]).is_some());
    // Une seule canne : les deux sortent encore.
    let one = [("mega_canne".to_owned(), 1)];
    let won = sweep(&config, &one);
    assert!(RODS.iter().all(|key| won.contains(key)));
    // Un objet seul (la Master Ball) n'a pas de chaîne.
    assert!(upgrade_chain(&config, "ball_master").is_empty());
}

#[test]
fn texts_say_what_v1_said() {
    assert_eq!(
        won("🍬", 2, "Super Bonbon"),
        "🍬 Tu gagnes **2× Super Bonbon** !"
    );
    assert_eq!(
        next_line(at("2026-10-01T22:00:00Z")),
        "Prochain tirage <t:1790892000:R>."
    );
}
