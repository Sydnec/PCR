//! Valeurs de référence de la v1 (`test/economy.test.js`, « revente d'un Pokémon »).

use super::*;
use crate::pokemon::{
    capture::catch_probability,
    species,
    weights::{Draw, Pool},
};

fn named(name: &str) -> &'static Species {
    species::all_data()
        .iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("{name}"))
}

#[test]
fn the_price_follows_rarity_legendaries_included_and_shiny_do_not_sell() {
    let config = Pokemon::default();
    let table = &config.sell.by_rarity;
    assert_eq!(
        pokemon_price(&config, named("Roucool"), false),
        table.commun
    );
    assert_eq!(
        pokemon_price(&config, named("Roucoups"), false),
        table.peu_commun
    );
    assert_eq!(
        pokemon_price(&config, named("Roucarnage"), false),
        table.rare
    );
    assert_eq!(
        pokemon_price(&config, named("Dracaufeu"), false),
        table.tres_rare
    );
    assert_eq!(pokemon_price(&config, named("Roucool"), true), 0);
    assert_eq!(pokemon_price(&config, named("Mewtwo"), false), 3500);
    assert_eq!(
        pokemon_price(&config, named("Mew"), false),
        table.legendaire,
        "un fabuleux aussi"
    );
    assert_eq!(pokemon_price(&config, named("Mewtwo"), true), 0);
    let mut doubled = Pokemon::default();
    doubled.sell.shiny_multiplier = 2.0;
    assert_eq!(pokemon_price(&doubled, named("Roucool"), true), 500);
    doubled.sell.shiny_multiplier = f64::NAN;
    assert_eq!(pokemon_price(&doubled, named("Roucool"), true), 0);
}

/// La règle du barème : la chasse n'est pas une imprimerie à points. Le très rare est l'exception
/// décidée : il dépasse un peu sa capture espérée, de 20 % au plus.
#[test]
fn no_price_beats_the_expected_cost_of_a_capture() {
    let config = Pokemon::default();
    let hyper = &config.capture.balls.hyper;
    let draw = Draw::new(&config, 1);
    let pool = Pool::spawn(&config);
    let wild: Vec<&'static Species> = species::all(1)
        .filter(|s| draw.weight(s, pool) > 0.0)
        .collect();
    for rarity in [
        Rarity::Common,
        Rarity::Uncommon,
        Rarity::Rare,
        Rarity::VeryRare,
    ] {
        let rates: Vec<f64> = wild
            .iter()
            .filter(|s| rarity_of(s, &config) == rarity)
            .map(|s| f64::from(s.catch_rate))
            .collect();
        #[allow(clippy::cast_precision_loss)] // Quelques dizaines d'espèces.
        let average = rates.iter().sum::<f64>() / rates.len() as f64;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let average = average as u32;
        let cost =
            f64::from(hyper.price) / catch_probability(&config.capture, average, hyper.multiplier);
        let price = f64::from(pokemon_price(
            &config,
            wild.iter()
                .find(|s| rarity_of(s, &config) == rarity)
                .expect("une espèce"),
            false,
        ));
        if rarity == Rarity::VeryRare {
            assert!(price <= cost * 1.2, "{rarity:?} : {price} > {cost}");
        } else {
            assert!(price < cost, "{rarity:?} : {price} ≥ {cost}");
        }
    }
}

#[test]
fn refusals_say_what_v1_said() {
    assert_eq!(not_for_sale("Mewtwo"), "❌ **Mewtwo** ne se revend pas.");
    assert_eq!(
        not_enough("Roucool", 3, 1, 2, 2),
        "❌ Tu as **3** Roucool, dont **1** revendable et **2** verrouillés 🛡️ : impossible d'en \
         revendre **2**. Il reste toujours au moins un exemplaire de chaque Pokémon."
    );
    assert_eq!(
        not_enough("Roucool", 2, 1, 0, 2),
        "❌ Tu as **2** Roucool, dont **1** revendable : impossible d'en revendre **2**. Il reste \
         toujours au moins un exemplaire de chaque Pokémon."
    );
    assert_eq!(
        kept(12),
        "❌ Le Pokémon #12 ne peut pas être revendu : c'est ton dernier de son espèce, ou il n'est \
         plus à toi."
    );
    assert_eq!(
        missing_items(2, "🍬", "Super Bonbon"),
        "❌ Tu n'as pas **2** 🍬 Super Bonbon à revendre."
    );
    assert_eq!(
        sold(&pokemon_lot(2, "Roucool ♂"), 1_500),
        "✅ Tu revends **2× Roucool ♂** pour **1\u{202f}500** points."
    );
    assert_eq!(
        sold(&item_lot(1, "💎", "Pépite"), 5_000),
        "✅ Tu revends 💎 **1× Pépite** pour **5\u{202f}000** points."
    );
}

#[test]
fn buttons_read_back_as_written() {
    for button in [
        Button::Ask {
            pokemon: 12,
            species: 16,
            page: 2,
        },
        Button::Confirm {
            pokemon: 12,
            species: 0,
            page: 0,
        },
        Button::Item { user: 7 },
        Button::ItemForm { key: "pepite" },
    ] {
        assert_eq!(Button::parse(&button.encode()), Some(button));
    }
    assert_eq!(Button::parse("pk:sellim|"), None);
    assert_eq!(Button::parse("pk:sell|0|0|0"), None);
}
