//! Valeurs de référence du bilan de saison, reprises des tests de la v1 (`season-recap.test.js`).

use std::collections::HashMap;

use super::{
    Champion, Fled, Lottery, Luck, Parts, PokemonStats, Spending, Stats, Streak, Throws,
    TrainerStats, opening_of,
    rank::{self, ItemPool},
    text,
};
use crate::{
    config::Pokemon,
    pokemon::{charms, species, starter},
};

const ROUCOOL: u16 = 16;
const RATTATA: u16 = 19;
const PIAFABEC: u16 = 21;
const CHENIPAN: u16 = 10;
const ASPICOT: u16 = 13;
const ABO: u16 = 23;

fn config() -> Pokemon {
    Pokemon::default()
}

fn ids(list: &[super::SpeciesCount]) -> Vec<u16> {
    list.iter().map(|e| e.species).collect()
}

/// Les champs d'un bilan, par nom de rubrique.
fn sections(config: &Pokemon, stats: &Stats) -> HashMap<String, String> {
    text::blocks(config, stats, "")
        .into_iter()
        .flat_map(|b| b.sections)
        .map(|s| (s.name, s.lines.join("\n")))
        .collect()
}

#[test]
fn a_season_opens_at_its_scheduled_date_or_else_at_its_announcement() {
    let mut config = config();
    let open2 = 1_748_779_200_000; // 2025-06-01T12:00:00Z
    config
        .generation_openings
        .insert(2, "2025-06-01T12:00:00Z".to_owned());
    let later = open2 + 3 * 86_400_000;
    assert_eq!(opening_of(&config, 1, None, later), Some(0));
    assert_eq!(opening_of(&config, 2, None, later), Some(open2));
    // Le bot éteint a annoncé en retard : la date programmée, passée, fait foi.
    assert_eq!(opening_of(&config, 2, Some(later), later), Some(open2));
    // Ouverte avant l'heure : la date à venir n'a rien ouvert, l'annonce fait foi.
    assert_eq!(opening_of(&config, 2, None, open2 - 1), None);
    assert_eq!(
        opening_of(&config, 2, Some(open2 - 10), open2 - 1),
        Some(open2 - 10)
    );
    config
        .generation_openings
        .insert(2, "pas une date".to_owned());
    assert_eq!(opening_of(&config, 2, Some(42), later), Some(42));
}

#[test]
fn the_most_seen_break_ties_by_pokedex_number() {
    let spawns = [
        (ROUCOOL, 4, 0),
        (PIAFABEC, 3, 0),
        (RATTATA, 3, 0),
        (CHENIPAN, 2, 0),
        (ASPICOT, 1, 0),
        (ABO, 1, 0),
    ];
    let seen = rank::most_seen(&spawns, 5);
    assert_eq!(ids(&seen), [ROUCOOL, RATTATA, PIAFABEC, CHENIPAN, ASPICOT]);
    assert_eq!(rank::most_seen(&spawns, 2).len(), 2);
}

#[test]
fn the_shyest_are_what_could_spawn_zero_included() {
    // Tout le Pokédex de la saison 2 est venu trois fois, sauf Roucool, Rattata, Piafabec... et des
    // espèces qui ne peuvent pas apparaître : légendaire, bébé, évolution par échange.
    let zero_but_impossible = [150, 172, 65];
    let spawns: Vec<rank::Seen> = species::all(2)
        .map(|s| {
            let count = match s.id {
                ROUCOOL => 0,
                RATTATA => 1,
                PIAFABEC => 2,
                id if zero_but_impossible.contains(&id) => 0,
                _ => 3,
            };
            (s.id, count, 0)
        })
        .collect();
    let shyest = rank::shyest(&config(), 2, &spawns, 5).expect("des apparitions");
    assert_eq!(ids(&shyest[..3]), [ROUCOOL, RATTATA, PIAFABEC]);
    assert!(shyest[3..].iter().all(|e| e.count == 3));
    assert_eq!(shyest.len(), 5);
    assert_eq!(rank::shyest(&config(), 2, &[], 5), None);
    // La saison 1 ne parle que de la 1re génération.
    let first = rank::shyest(&config(), 1, &[(ROUCOOL, 1, 0)], 5).expect("des apparitions");
    assert!(first.iter().all(|e| e.species <= 151));
}

#[test]
fn the_most_fled_is_a_rate_with_a_minimum_of_spawns() {
    let spawns = [
        (ROUCOOL, 10, 7),
        (PIAFABEC, 20, 10),
        (CHENIPAN, 5, 5),
        (RATTATA, 4, 4),
        (ASPICOT, 6, 0),
    ];
    let fled = |min| -> Vec<(u16, i64, i64)> {
        rank::most_fled(&spawns, min, 5)
            .iter()
            .map(|e: &Fled| (e.species, e.fled, e.seen))
            .collect()
    };
    assert_eq!(
        fled(5),
        [(CHENIPAN, 5, 5), (ROUCOOL, 7, 10), (PIAFABEC, 10, 20)]
    );
    assert_eq!(fled(6), [(ROUCOOL, 7, 10), (PIAFABEC, 10, 20)]);
}

/// Les espèces du Pokédex de la saison 2, légendaires exclus.
fn dex() -> Vec<u16> {
    species::all(2)
        .filter(|s| !s.is_legendary())
        .map(|s| s.id)
        .collect()
}

#[test]
fn the_champions_hold_the_most_species_at_the_end_and_the_fastest_wins_a_tie() {
    let dex = dex();
    let (start, end) = (1_000, 100_000);
    // `count` espèces du Pokédex pour `user`, la i-ième acquise à `from + i`.
    let run = |user: i64, count: usize, from: i64| -> Vec<(i64, u16, i64)> {
        dex.iter()
            .take(count)
            .zip(from..)
            .map(|(&s, at)| (user, s, at))
            .collect()
    };
    let mut held = run(3, 5, start + 1); // c : 5 espèces
    held.extend(run(1, 4, start + 1)); // a : 4 espèces, la dernière à +4
    held.push((1, 150, start + 3)); // un légendaire ne compte pas
    held.extend(run(2, 3, start + 1));
    held.push((2, dex[3], start + 10)); // b : 4 espèces, la dernière à +10
    held.extend(run(5, 4, start + 20));
    held.push((5, dex[4], end)); // e : la cinquième, à la fin, est de la saison suivante
    let champions = rank::champions(2, &held, &HashMap::new(), end, 3).expect("des champions");
    let summary: Vec<(i64, i64)> = champions
        .entries
        .iter()
        .map(|c| (c.user, c.owned))
        .collect();
    assert_eq!(summary, [(3, 5), (1, 4), (2, 4)]);
    let charm_total = charms::required(1).count() + charms::required(2).count();
    assert_eq!(
        champions.total,
        i64::try_from(charm_total).expect("un compte")
    );
    let stats = Stats {
        trainers: TrainerStats {
            champions: Some(champions.clone()),
            ..TrainerStats::default()
        },
        ..Stats::default()
    };
    assert_eq!(
        sections(&config(), &stats)["Les champions de la saison"]
            .lines()
            .next(),
        Some(format!("🥇 <@3> — 5/{} espèces", champions.total).as_str())
    );
    assert_eq!(
        rank::champions(2, &held, &HashMap::new(), end, 2)
            .expect("une valeur")
            .entries
            .len(),
        2
    );
}

#[test]
fn an_acquisition_event_dates_a_species_over_its_box_row() {
    let dex = dex();
    let end = 100_000;
    let run = |user: i64| {
        dex.iter()
            .take(4)
            .zip(10..)
            .map(move |(&s, at)| (user, s, at))
    };
    let held: Vec<(i64, u16, i64)> = run(2).chain(run(1)).collect();
    // La 4e espèce d'A vient d'une évolution tardive, sur une ligne datée de sa capture.
    let mut events = HashMap::from([((1, dex[3]), 50)]);
    let entries = |events: &HashMap<(i64, u16), i64>| -> Vec<Champion> {
        rank::champions(2, &held, events, end, 3)
            .expect("une valeur")
            .entries
    };
    let summary: Vec<(i64, i64, i64)> = entries(&events)
        .iter()
        .map(|c| (c.user, c.owned, c.reached_at))
        .collect();
    assert_eq!(summary, [(2, 4, 13), (1, 4, 50)]);
    // Une évolution faite à la fin de la saison est de la suivante ; juste avant, de celle-ci.
    events.insert((1, dex[3]), end);
    assert_eq!(entries(&events)[1].owned, 3);
    events.insert((1, dex[3]), end - 1);
    assert_eq!(entries(&events)[1].reached_at, end - 1);
}

#[test]
fn the_luckiest_are_above_one_and_the_unluckiest_below_never_both() {
    let rows = [
        (1, 40, 28, 20.0),
        (8, 40, 24, 20.0),
        (2, 40, 20, 20.0),
        (3, 40, 10, 20.0),
        (5, 30, 3, 15.0),
        (4, 29, 29, 14.5),
    ];
    let (lucky, unlucky) = rank::capture_luck(&rows, 30, 3);
    let users = |list: &[Luck]| list.iter().map(|p| p.user).collect::<Vec<_>>();
    assert_eq!(users(&lucky), [1, 8]);
    assert_eq!(users(&unlucky), [5, 3]);
    assert!((lucky[0].ratio - 1.4).abs() < 1e-12);
    let stats = Stats {
        trainers: TrainerStats {
            lucky: Some(lucky),
            unlucky: Some(unlucky),
            ..TrainerStats::default()
        },
        ..Stats::default()
    };
    let fields = sections(&config(), &stats);
    assert_eq!(
        fields["Les plus chanceux"].lines().next(),
        Some("🥇 <@1> — ×1,40 (28 captures pour 20 attendues)")
    );
    assert_eq!(
        fields["Les moins chanceux"].lines().next(),
        Some("🥇 <@5> — ×0,20 (3 captures pour 15 attendues)")
    );
    // 30 lancers à 50 % : 12 à 14 captures sous ×1, 15 pile, 16 et plus au-dessus.
    let rows: Vec<_> = (0..9).map(|u| (u, 30, 12 + u, 15.0)).collect();
    let (lucky, unlucky) = rank::capture_luck(&rows, 30, 3);
    assert_eq!(users(&unlucky), [0, 1, 2]);
    assert_eq!(users(&lucky), [8, 7, 6]);
    assert_eq!(rank::capture_luck(&[(1, 12, 9, 6.0)], 30, 3).0, []);
    assert_eq!(rank::capture_luck(&[(1, 12, 9, 6.0)], 10, 3).0.len(), 1);
}

#[test]
fn item_luck_weighs_each_item_by_the_rarity_of_its_own_table() {
    let config = config();
    let rarity = |key: &str, lottery: bool, season: u8| -> f64 {
        let pool = if lottery {
            ItemPool::Lottery
        } else {
            ItemPool::Drop
        };
        let one = vec![(1, key.to_owned(), pool, 1)];
        rank::item_luck(&config, season, &one, 3).map_or(0.0, |e| e[0].score)
    };
    assert!(rarity("ball_master", true, 1) > 100.0 * rarity("ball_poke", true, 1));
    assert!((rarity("ball_poke", true, 1) - rarity("ball_poke", false, 1)).abs() > 1e-9);
    let rows = vec![
        (1, "ball_poke".to_owned(), ItemPool::Drop, 3),
        (1, "pepite".to_owned(), ItemPool::Drop, 1),
        (1, "ball_poke".to_owned(), ItemPool::Lottery, 2),
        (2, "ball_master".to_owned(), ItemPool::Lottery, 1),
    ];
    let luck = rank::item_luck(&config, 1, &rows, 3).expect("une valeur");
    assert_eq!(luck.iter().map(|e| e.user).collect::<Vec<_>>(), [2, 1]);
    assert_eq!(
        (
            luck[1].items,
            luck[1].rarest.as_ref().expect("une valeur").item.as_str()
        ),
        (6, "pepite")
    );
    let expected = 3.0 * rarity("ball_poke", false, 1)
        + rarity("pepite", false, 1)
        + 2.0 * rarity("ball_poke", true, 1);
    assert!((luck[1].score - expected).abs() < 1e-9);
    // Un objet de la 2e génération n'a pas pu tomber en saison 1.
    let stone = vec![(1, "pierre_soleil".to_owned(), ItemPool::Drop, 1)];
    assert_eq!(rank::item_luck(&config, 1, &stone, 3), None);
    assert!(rank::item_luck(&config, 2, &stone, 3).is_some());
}

#[test]
fn the_lottery_losers_are_under_the_season_rate() {
    let row = |user, wins, draws| Lottery { user, wins, draws };
    let rows = [
        row(1, 3, 10),
        row(2, 0, 5),
        row(3, 0, 4),
        row(4, 15, 20),
        row(5, 6, 6),
    ];
    assert_eq!(
        rank::lottery_losers(&rows, 5, 3),
        Some(vec![row(2, 0, 5), row(1, 3, 10)])
    );
    let ties = [row(1, 0, 6), row(2, 0, 9), row(3, 20, 20)];
    let users = |min| {
        rank::lottery_losers(&ties, min, 3).map(|l| l.iter().map(|r| r.user).collect::<Vec<_>>())
    };
    assert_eq!(users(5), Some(vec![2, 1]));
    assert_eq!(users(8), Some(vec![2]));
    assert_eq!(
        rank::lottery_losers(&[row(1, 6, 6), row(2, 5, 5)], 5, 3),
        None
    );
    assert_eq!(
        rank::lottery_losers(&[row(1, 0, 6), row(2, 0, 5)], 5, 3),
        None
    );
    let stats = Stats {
        trainers: TrainerStats {
            lottery: rank::lottery_losers(&rows, 5, 3),
            ..TrainerStats::default()
        },
        ..Stats::default()
    };
    assert_eq!(
        sections(&config(), &stats)["Les moins chanceux à la loterie"]
            .lines()
            .next(),
        Some("🥇 <@2> — 0/5 tirages gagnés")
    );
}

#[test]
fn the_unluckiest_streak_is_one_spawn_and_the_smallest_chance() {
    let misses = [
        (1, 10, 0.5),
        (1, 10, 0.5),
        (1, 10, 0.5),
        (2, 20, 0.2),
        (3, 30, 0.5),
        (3, 30, 0.5),
        (1, 40, 0.5),
        (1, 40, 0.5),
    ];
    assert_eq!(rank::unluckiest_streak(&misses), Some((1, 10, 3, 0.125)));
    assert_eq!(rank::unluckiest_streak(&[(1, 10, 1.0)]), None);
    let stats = Stats {
        pokemon: PokemonStats {
            unluckiest_streak: Some(Streak {
                user: 1,
                species: ROUCOOL,
                misses: 3,
                chance: 0.125,
            }),
            ..PokemonStats::default()
        },
        ..Stats::default()
    };
    assert_eq!(
        sections(&config(), &stats)["La malchance de la saison"],
        "<@1> a raté **Roucool** 3 fois : 1 chance sur 8."
    );
}

#[test]
fn an_empty_section_is_left_out_and_an_empty_season_has_nothing() {
    assert!(text::blocks(&config(), &Stats::default(), "").is_empty());
    let stats = Stats {
        pokemon: PokemonStats {
            spawns: Some(3),
            throws: Some(Throws {
                total: 6,
                safari: 4,
            }),
            spending: Some(Spending {
                total: 600,
                parts: Parts {
                    throws: 100,
                    fusions: 500,
                    ..Parts::default()
                },
            }),
            ..PokemonStats::default()
        },
        ..Stats::default()
    };
    let blocks = text::blocks(&config(), &stats, "");
    assert_eq!(
        blocks.iter().map(|b| b.title).collect::<Vec<_>>(),
        ["Les Pokémon"]
    );
    let fields = sections(&config(), &stats);
    assert!(fields["Apparitions"].contains("3** Pokémon sont apparus, touches de pêche comprises"));
    assert!(fields["Lancers"].contains("6** lancers (dont 4 au safari)"));
    assert_eq!(
        fields["Points dépensés"],
        "**600** points\n▫️ lancers : 100\n▫️ évolutions : 500"
    );
}

#[test]
fn the_header_says_where_the_season_starts() {
    let stats = |start| Stats {
        season: 2,
        start,
        end: 2_000_000,
        ..Stats::default()
    };
    assert_eq!(
        text::header(&stats(1_000_000)),
        "📊 **Bilan de la saison 2**\nDu <t:1000:D> au <t:2000:D>."
    );
    assert_eq!(
        text::header(&stats(0)),
        "📊 **Bilan de la saison 2**\nDepuis le début, jusqu'au <t:2000:D>."
    );
}

#[test]
fn a_huge_season_fits_in_one_message_and_keeps_each_podium_top() {
    let config = config();
    let users: Vec<i64> = (0..60).map(|i| 1_000_000_000_000_000_000 + i).collect();
    let species_counts: Vec<super::SpeciesCount> = species::all(2)
        .take(10)
        .map(|s| super::SpeciesCount {
            species: s.id,
            count: 99_999,
        })
        .collect();
    let podium: Vec<super::UserCount> = users
        .iter()
        .take(10)
        .map(|&user| super::UserCount {
            user,
            count: 99_999,
        })
        .collect();
    let stats = Stats {
        pokemon: PokemonStats {
            spawns: Some(999_999),
            most_seen: Some(species_counts.clone()),
            shyest: Some(species_counts.clone()),
            most_caught: Some(species_counts.clone()),
            most_sold: Some(species_counts),
            ..PokemonStats::default()
        },
        trainers: TrainerStats {
            cleaners: Some(podium.clone()),
            fishers: Some(podium.clone()),
            traders: Some(podium),
            ..TrainerStats::default()
        },
        ..Stats::default()
    };
    let header = text::header(&Stats {
        season: 2,
        start: 1,
        end: 2,
        ..Stats::default()
    });
    let blocks = text::blocks(&config, &stats, &header);
    let total: usize = blocks.iter().map(|b| b.text().chars().count()).sum();
    assert!(total + header.chars().count() <= text::TEXT_LIMIT);
    assert!(
        blocks
            .iter()
            .flat_map(|b| &b.sections)
            .all(|s| !s.lines.is_empty())
    );
    let fields: HashMap<String, String> = blocks
        .into_iter()
        .flat_map(|b| b.sections)
        .map(|s| (s.name, s.lines.join("\n")))
        .collect();
    assert!(fields["Les meilleurs nettoyeurs"].starts_with("🥇"));
}

#[test]
fn a_generation_announces_what_it_brings_from_the_data() {
    let config = config();
    let body = super::opening::opened_body(&config, 2);
    for s in starter::choices(&config, 2) {
        assert!(body.contains(s.name), "{body}");
    }
    assert!(!super::opening::opened_title(2).contains('<'));
}
