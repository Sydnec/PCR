//! La boîte et la fiche d'un Pokémon tiennent dans les limites de Discord, à la plus grande page et au
//! plus long surnom que la config accepte.

use pcr_core::{config::edit, pokemon::dex::Page};

use super::*;

/// Ce que Discord compte d'un message : ses composants, son texte et ses `custom_id`.
fn walk(component: &Component, count: &mut usize, text: &mut usize, ids: &mut Vec<String>) {
    *count += 1;
    match component {
        Component::Container(container) => {
            for child in &container.components {
                walk(child, count, text, ids);
            }
        }
        Component::ActionRow(row) => {
            for child in &row.components {
                walk(child, count, text, ids);
            }
        }
        Component::Section(section) => {
            for child in &section.components {
                walk(child, count, text, ids);
            }
            walk(&section.accessory, count, text, ids);
        }
        Component::TextDisplay(display) => *text += display.content.chars().count(),
        Component::Button(button) => ids.extend(button.custom_id.clone()),
        Component::SelectMenu(menu) => {
            ids.push(menu.custom_id.clone());
            for option in menu.options.iter().flatten() {
                assert!(option.label.chars().count() <= 100, "{}", option.label);
                assert!(
                    option
                        .description
                        .as_ref()
                        .is_none_or(|description| description.chars().count() <= 100)
                );
            }
        }
        _ => {}
    }
}

/// La plus grande valeur que `/admin config` accepte pour `key`.
fn largest(key: &str) -> u32 {
    let largest = (1..=1000_u32)
        .take_while(|value| edit::parse(key, &value.to_string()).is_ok())
        .last()
        .expect("a value");
    assert!(largest < 1000, "{key} doit être borné");
    largest
}

/// Un Pokémon aussi bavard que possible : shiny, forme, surnom au plus long, ball à emoji de
/// serveur, reçu en échange, verrouillé, exposé, stérile.
fn chatty(id: i64, nickname: usize) -> Individual {
    Individual {
        id,
        user: i64::MAX,
        species: 201,
        shiny: true,
        sex: None,
        form: Some("w".to_owned()),
        ball: Some("safari".to_owned()),
        origin: rules::TRADED.to_owned(),
        sterile: true,
        locked: true,
        obtained_at: 1_793_835_000_000,
        nickname: Some("_".repeat(nickname)),
        showcase: true,
    }
}

#[test]
fn the_fullest_box_page_fits_in_discord_s_limits() {
    let mut config = GameConfig::default();
    // L'emoji de serveur le plus long que Discord connaisse : animé, nom de 32 caractères.
    config.pokemon.safari.ball.emoji = format!("<a:{}:{}>", "w".repeat(32), u64::MAX);
    let size = largest("pokemon.box.pageSize");
    let nickname = usize::try_from(largest("pokemon.pc.nicknameLength")).expect("length");
    let page = Page::of(10_000, 300, size);
    let found = BoxPage {
        user: i64::MAX,
        species: species::get(201),
        total: 10_000,
        page,
        individuals: (0..i64::from(size))
            .map(|n| chatty(9_999_999_999 - n, nickname))
            .collect(),
    };
    let (mut count, mut text, mut ids) = (0, 0, Vec::new());
    walk(
        &panel(&config, &found, &"W".repeat(32), true),
        &mut count,
        &mut text,
        &mut ids,
    );
    assert!(count <= 40, "{count} composants");
    assert!(text <= 4000, "{text} caractères");
    assert!(ids.iter().all(|id| id.chars().count() <= 100), "{ids:?}");
    let mut unique = ids.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(
        unique.len(),
        ids.len(),
        "deux composants partagent un custom_id"
    );
}

#[test]
fn an_individual_sheet_fits_and_shows_its_owner_s_buttons_only_to_him() {
    let config = GameConfig::default();
    let from = individual::From {
        species: 201,
        page: 300,
    };
    let individual = chatty(9_999_999_999, 24);
    let ids_of = |mine| {
        let (mut count, mut text, mut ids) = (0, 0, Vec::new());
        walk(
            &individual::tests_panel(&config, 2, &individual, mine, from),
            &mut count,
            &mut text,
            &mut ids,
        );
        assert!(count <= 40 && text <= 4000);
        assert!(ids.iter().all(|id| id.chars().count() <= 100), "{ids:?}");
        ids.into_iter()
            .map(|id| id.split('|').next().unwrap_or_default().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(ids_of(true), ["pk:lock", "pk:nick", "pk:vitx", "pk:box"]);
    assert_eq!(
        ids_of(false),
        ["pk:box"],
        "chez un autre : seulement le retour"
    );
}

#[test]
fn a_free_sellable_pokemon_offers_its_sale_and_evolution_to_its_owner_only() {
    let config = GameConfig::default();
    let from = individual::From {
        species: 0,
        page: 0,
    };
    let pidgey = Individual {
        species: 16,
        shiny: false,
        locked: false,
        form: None,
        ball: Some("poke".to_owned()),
        ..chatty(12, 3)
    };
    let actions = |individual: &Individual, mine| {
        let (mut count, mut text, mut ids) = (0, 0, Vec::new());
        walk(
            &individual::tests_panel(&config, 1, individual, mine, from),
            &mut count,
            &mut text,
            &mut ids,
        );
        ids.into_iter()
            .map(|id| id.split('|').next().unwrap_or_default().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        actions(&pidgey, true),
        [
            "pk:lock", "pk:nick", "pk:sell", "pk:vitx", "pk:evo", "pk:tdx", "pk:box"
        ]
    );
    assert_eq!(actions(&pidgey, false), ["pk:box"]);
    // Verrouillé : ni revente ni échange ; shiny : pas de revente.
    let locked = Individual {
        locked: true,
        ..pidgey.clone()
    };
    assert_eq!(
        actions(&locked, true),
        ["pk:lock", "pk:nick", "pk:vitx", "pk:evo", "pk:box"]
    );
    let shiny = Individual {
        shiny: true,
        ..pidgey.clone()
    };
    assert_eq!(
        actions(&shiny, true),
        [
            "pk:lock", "pk:nick", "pk:vitx", "pk:evo", "pk:tdx", "pk:box"
        ]
    );
    // Sans évolution (Tauros), pas de bouton « Évoluer ».
    let tauros = Individual {
        species: 128,
        ..pidgey
    };
    assert_eq!(
        actions(&tauros, true),
        [
            "pk:lock", "pk:nick", "pk:sell", "pk:vitx", "pk:tdx", "pk:box"
        ]
    );
}

#[test]
fn a_fertile_parent_offers_to_lay_once_a_baby_exists() {
    let config = GameConfig::default();
    let from = individual::From {
        species: 0,
        page: 0,
    };
    let pikachu = Individual {
        species: 25,
        shiny: false,
        locked: false,
        sterile: false,
        form: None,
        ball: Some("poke".to_owned()),
        ..chatty(12, 3)
    };
    let actions = |individual: &Individual, generation| {
        let (mut count, mut text, mut ids) = (0, 0, Vec::new());
        walk(
            &individual::tests_panel(&config, generation, individual, true, from),
            &mut count,
            &mut text,
            &mut ids,
        );
        ids.into_iter()
            .map(|id| id.split('|').next().unwrap_or_default().to_owned())
            .collect::<Vec<_>>()
    };
    // Sept boutons : ils passent sur deux rangées.
    assert_eq!(
        actions(&pikachu, 2),
        [
            "pk:lock", "pk:nick", "pk:sell", "pk:vitx", "pk:evo", "pk:lay", "pk:tdx", "pk:box"
        ]
    );
    // En génération 1, aucun bébé : personne ne pond.
    assert!(!actions(&pikachu, 1).contains(&"pk:lay".to_owned()));
    let sterile = Individual {
        sterile: true,
        ..pikachu
    };
    assert!(!actions(&sterile, 2).contains(&"pk:lay".to_owned()));
}
