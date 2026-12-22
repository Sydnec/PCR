use jiff::Timestamp;
use rand::{SeedableRng as _, rngs::StdRng};

use super::*;
use crate::pokemon::inflation;

const GENERATION: u8 = 2;

fn at(s: &str) -> Timestamp {
    s.parse().expect("RFC 3339")
}

/// La valeur d'une récompense : prix de la ball, ou de revente de l'objet.
fn value(config: &Pokemon, reward: &Reward) -> u32 {
    reward
        .iter()
        .map(|(key, quantity)| {
            let item = items::get(config, key);
            let ball = item
                .and_then(|item| item.item.ball.as_deref())
                .and_then(|ball| config.capture.balls.get(ball))
                .map(|ball| ball.price);
            let special = throw::open_specials(config, GENERATION)
                .find(|(ball, _)| ball == key)
                .map(|(_, ball)| ball.price);
            quantity
                * ball
                    .or(item.map(|item| item.sell_value()))
                    .or(special)
                    .expect(key)
        })
        .sum()
}

/// Varier la récompense ne doit pas changer ce que vaut une quête, et un palier vaut toujours plus
/// que celui d'en dessous, inflation comprise.
#[test]
fn lots_of_a_tier_are_worth_the_same_and_tiers_never_overlap() {
    for generation in [2, 3] {
        let config = inflation::apply(&Pokemon::default(), generation);
        let mut floor = 0;
        for tier in [Tier::Easy, Tier::Medium, Tier::Weekly, Tier::Hard] {
            let mut rng = StdRng::seed_from_u64(1);
            let values: Vec<u32> = (0..100)
                .map(|_| {
                    let reward = reward(&config, generation, tier, None, &mut rng).expect("a lot");
                    value(&config, &reward)
                })
                .collect();
            let (min, max) = (
                *values.iter().min().expect("min"),
                *values.iter().max().expect("max"),
            );
            assert!(min > floor, "{tier:?} : {min} après {floor}");
            assert!(max * 4 <= min * 5, "{tier:?} : de {min} à {max}");
            floor = max;
        }
    }
}

#[test]
fn a_draw_is_distinct_playable_and_never_repeats_a_reward() {
    let config = Pokemon::default();
    for scope in [Scope::Day, Scope::Week] {
        let mut last = Vec::new();
        let mut rng = StdRng::seed_from_u64(7);
        for _ in 0..200 {
            let quests = draw(&config, GENERATION, scope, &last, &mut rng);
            assert_eq!(quests.len(), 3);
            assert_eq!(quests[2].kind, Kind::Bonus);
            assert_eq!(quests[2].target, 2);
            for (index, quest) in quests.iter().enumerate() {
                assert!(quests[..index].iter().all(|other| other.kind != quest.kind));
                assert_eq!(quest.kind == Kind::Typed, quest.param.is_some());
                assert_eq!(Kind::from_key(quest.kind.key()), Some(quest.kind));
                // Le bonus rare de la semaine n'a qu'un lot.
                if (scope, quest.kind) != (Scope::Week, Kind::Bonus) {
                    assert!(
                        last.iter()
                            .all(|(kind, reward)| *kind != quest.kind || *reward != quest.reward)
                    );
                }
                last.retain(|(kind, _)| *kind != quest.kind);
                last.push((quest.kind, quest.reward.clone()));
            }
        }
    }
}

/// Le Ticket Safari est rare : jamais promis, seulement au bonus de la semaine, au taux réglé.
#[test]
fn a_safari_ticket_is_a_rare_weekly_bonus() {
    let mut config = Pokemon::default();
    let mut rng = StdRng::seed_from_u64(2);
    let mut tickets = |config: &Pokemon, scope| {
        (0..4000)
            .flat_map(|_| draw(config, GENERATION, scope, &[], &mut rng))
            .filter(|quest| quest.reward.iter().any(|(key, _)| key == "ticket_safari"))
            .inspect(|quest| assert_eq!(quest.kind, Kind::Bonus))
            .count()
    };
    assert_eq!(tickets(&config, Scope::Day), 0);
    let weekly = tickets(&config, Scope::Week);
    assert!(
        (140..=260).contains(&weekly),
        "{weekly} sur 4000 (200 attendus)"
    );
    config.quests.weekly.rare_bonus_chance = 0.0;
    assert_eq!(tickets(&config, Scope::Week), 0);
}

/// En 1ʳᵉ génération, ni pêche ni œuf, et aucune récompense d'une génération fermée.
#[test]
fn closed_features_never_come_out() {
    let mut config = Pokemon::default();
    config.lottery.enabled = false;
    config.quests.daily.throws.target = 0;
    let mut rng = StdRng::seed_from_u64(3);
    for _ in 0..200 {
        for scope in [Scope::Day, Scope::Week] {
            for quest in draw(&config, 1, scope, &[], &mut rng) {
                assert!(!matches!(
                    quest.kind,
                    Kind::Fishing | Kind::Lottery | Kind::Throws | Kind::Lay | Kind::Hatch
                ));
                assert!(
                    quest
                        .reward
                        .iter()
                        .all(|(key, _)| available(&config, 1, key))
                );
            }
        }
    }
    config.quests.daily.count = 0;
    assert!(draw(&config, 1, Scope::Day, &[], &mut rng).is_empty());
}

#[test]
fn only_frequent_types_are_asked() {
    let config = Pokemon::default();
    for generation in 1..=3 {
        let types = common_types(&config, generation);
        assert!(types.len() >= 3, "{types:?}");
        assert!(types.contains(&"Eau"));
        assert!(!types.contains(&"Dragon") && !types.contains(&"Spectre"));
    }
}

#[test]
fn periods_follow_paris() {
    // Mardi 22 décembre, 0 h 30 à Paris.
    let now = at("2026-12-21T23:30:00Z");
    let day = Period::at(Scope::Day, now);
    assert_eq!(day.key(), "2026-12-22");
    assert_eq!(day.start, at("2026-12-21T23:00:00Z"));
    assert_eq!(day.end, at("2026-12-22T23:00:00Z"));
    assert_eq!(day.previous().key(), "2026-12-21");
    let week = Period::at(Scope::Week, now);
    assert_eq!(week.key(), "2026-12-21");
    assert_eq!(week.end, at("2026-12-27T23:00:00Z"));
    assert_eq!(week.previous().end, week.start);
    assert_eq!(week.days().count(), 7);
    // La semaine du passage à l'heure d'été n'a que 167 heures.
    let dst = Period::at(Scope::Week, at("2026-03-29T12:00:00Z"));
    assert_eq!(dst.start, at("2026-03-22T23:00:00Z"));
    assert_eq!(dst.end, at("2026-03-29T22:00:00Z"));
}

#[test]
fn progress_reads_the_activity() {
    let config = Pokemon::default();
    let quest = |kind, target, param: Option<&str>| Quest {
        kind,
        target,
        param: param.map(str::to_owned),
        reward: Vec::new(),
    };
    let capture = |species, shiny, new, safari| Capture {
        species,
        shiny,
        new,
        safari,
    };
    let mut activity = Activity {
        throws: 9,
        // Roucool, Magicarpe (Eau), puis Mewtwo au parc.
        captures: vec![
            capture(16, false, true, false),
            capture(129, false, false, false),
            capture(150, false, false, true),
        ],
        ..Activity::default()
    };
    let quests = [
        quest(Kind::Throws, 5, None),
        quest(Kind::Captures, 15, None),
        quest(Kind::Typed, 1, Some("Eau")),
        quest(Kind::Safari, 3, None),
        quest(Kind::Rare, 1, None),
        quest(Kind::NewSpecies, 2, None),
        quest(Kind::Bonus, 6, None),
    ];
    assert_eq!(board(&config, &quests, &activity), [5, 3, 1, 1, 1, 1, 3]);
    activity.captures[1].shiny = true;
    assert_eq!(board(&config, &quests, &activity), [5, 3, 1, 1, 1, 2, 4]);
}

#[test]
fn the_button_reads_back_as_written() {
    assert_eq!(Button::parse(&Button::Claim.encode()), Some(Button::Claim));
    assert_eq!(Button::parse("pk:quest|autre"), None);
}
