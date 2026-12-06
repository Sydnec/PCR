//! La mise en forme : rubriques omises, en-tête, ajustement à la limite d'un message, annonce.

use std::collections::HashMap;

use super::{config, sections};
use crate::pokemon::{
    season::{
        Parts, PokemonStats, SpeciesCount, Spending, Stats, Throws, TrainerStats, UserCount,
        opening, text,
    },
    species, starter,
};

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
    let species_counts: Vec<SpeciesCount> = species::all(2)
        .take(10)
        .map(|s| SpeciesCount {
            species: s.id,
            count: 99_999,
        })
        .collect();
    let podium: Vec<UserCount> = users
        .iter()
        .take(10)
        .map(|&user| UserCount {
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
    let body = opening::opened_body(&config, 2);
    for s in starter::choices(&config, 2) {
        assert!(body.contains(s.name), "{body}");
    }
    assert!(!opening::opened_title(2).contains('<'));
}

#[test]
fn the_third_generation_announces_its_babies_and_fish_without_reopening_eggs() {
    let config = config();
    let body = opening::opened_body(&config, 3);
    for s in starter::choices(&config, 3) {
        assert!(body.contains(s.name), "{body}");
    }
    assert!(
        body.contains("Nouveaux bébés : Azurill et Okéoké"),
        "{body}"
    );
    assert!(!body.contains("Les œufs s'ouvrent"), "{body}");
    assert!(body.contains("Wailmer"), "{body}");
    assert!(!body.contains("La **pêche** ouvre"), "{body}");
    assert!(body.contains("Dent Océan"), "{body}");
    assert!(body.contains("Charme Chroma (3e gén.)"), "{body}");
}
