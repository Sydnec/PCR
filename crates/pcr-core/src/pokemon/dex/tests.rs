//! Valeurs de référence des tests v1 (`test/dex-filter.test.js`, `test/zarbis.test.js`).

use super::*;
use crate::config::Pokemon;

fn named(name: &str) -> &'static Species {
    species::all_data()
        .iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("{name}"))
}

fn ids(draw: &Draw<'_>, filters: &Filters, owned: impl Fn(u16) -> Owned) -> Vec<u16> {
    species::all(draw.generation)
        .filter(|s| filters.matches(s, draw, owned(s.id)))
        .map(|s| s.id)
        .collect()
}

#[test]
fn rarity_generation_type_and_obtention_read_with_the_draw_functions() {
    let config = Pokemon::default();
    let draw = Draw::new(&config, 2);
    let catalog = Catalog::new(&draw);
    let none = |_| Owned::default();
    let only = |code: &str| ids(&draw, &Filters::decode(code, &catalog), none);
    let all_where = |keep: &dyn Fn(&'static Species) -> bool| -> Vec<u16> {
        species::all(2).filter(|s| keep(s)).map(|s| s.id).collect()
    };
    assert_eq!(
        only("r:LEGENDAIRE"),
        all_where(&|s| rarity_of(s, &config) == Rarity::Legendary)
    );
    assert_eq!(only("g:2"), all_where(&|s| s.generation == 2));
    assert_eq!(
        only("t:Feu,g:1"),
        all_where(&|s| s.types.contains(&"Feu") && s.generation == 1)
    );
    let eggs = only("o:egg");
    assert_eq!(eggs, all_where(&|s| draw.obtention(s) == Obtention::Egg));
    assert!(!eggs.is_empty(), "la 2ᵉ génération a des bébés");
    assert!(only("o:evolution").contains(&named("Alakazam").id));
}

#[test]
fn owned_missing_and_shiny_follow_the_collection() {
    let config = Pokemon::default();
    let draw = Draw::new(&config, 2);
    let catalog = Catalog::new(&draw);
    let (rattata, pidgey) = (named("Rattata").id, named("Roucool").id);
    let owned = |id: u16| match id {
        _ if id == rattata => Owned {
            normal: 1,
            shiny: 0,
        },
        _ if id == pidgey => Owned {
            normal: 0,
            shiny: 1,
        },
        _ => Owned::default(),
    };
    let only = |code: &str| ids(&draw, &Filters::decode(code, &catalog), owned);
    assert_eq!(only("v:owned"), [pidgey, rattata]);
    assert_eq!(only("v:missing").len(), 251 - 2);
    assert_eq!(only("s:1"), [pidgey]);
    assert_eq!(only("s:0,v:owned"), [rattata]);
}

#[test]
fn a_broken_or_stale_code_does_not_filter_what_it_does_not_know() {
    let config = Pokemon::default();
    let gen2 = Catalog::new(&Draw::new(&config, 2));
    let decoded = Filters::decode("r:FAUX,g:9,t:Feu,x:1,o", &gen2);
    assert_eq!(decoded.encode(), "t:Feu");
    let code = "r:RARE,g:2,s:0";
    assert_eq!(Filters::decode(code, &gen2).encode(), code);
    // L'ordre d'écriture est celui des menus, quel que soit celui du code reçu.
    assert_eq!(Filters::decode("s:0,g:2,r:RARE", &gen2).encode(), code);
    let gen1 = Catalog::new(&Draw::new(&config, 1));
    assert_eq!(
        Filters::decode("g:2,r:RARE", &gen1).encode(),
        "r:RARE",
        "une génération refermée ne filtre plus"
    );
    assert!(Filters::decode("", &gen1).is_empty());
}

#[test]
fn the_filters_tell_what_they_keep_in_menu_order() {
    let config = Pokemon::default();
    let catalog = Catalog::new(&Draw::new(&config, 2));
    let filters = Filters::decode("g:2,r:LEGENDAIRE", &catalog);
    assert_eq!(filters.describe(&catalog), "Légendaire · 2ᵉ génération");
    assert_eq!(
        Filters::decode("g:1,v:owned,o:wild", &catalog).describe(&catalog),
        "1ʳᵉ génération · À l'état sauvage · Possédées"
    );
    assert_eq!(filters.label(Key::Rarity, &catalog), Some("Légendaire"));
    assert_eq!(filters.label(Key::Type, &catalog), None);
}

#[test]
fn a_toggle_cycles_through_its_values_then_back_to_all() {
    let config = Pokemon::default();
    let catalog = Catalog::new(&Draw::new(&config, 2));
    let owned = Filters::default().toggle(Key::View, &catalog);
    assert_eq!(owned.label(Key::View, &catalog), Some("Possédées"));
    let missing = owned.toggle(Key::View, &catalog);
    assert_eq!(missing.label(Key::View, &catalog), Some("Manquantes"));
    assert!(missing.toggle(Key::View, &catalog).is_empty());
    let shiny = Filters::default().toggle(Key::Shiny, &catalog);
    assert_eq!(shiny.encode(), "s:1");
    // Un menu pose sa valeur, « tous » ou une valeur inconnue la retire.
    let rare = Filters::default().set(Key::Rarity, Some("RARE"), &catalog);
    assert_eq!(rare.encode(), "r:RARE");
    assert!(
        rare.clone()
            .set(Key::Rarity, Some(ALL), &catalog)
            .is_empty()
    );
    assert!(rare.set(Key::Rarity, None, &catalog).is_empty());
}

#[test]
fn the_catalog_offers_only_what_the_open_generations_hold() {
    let config = Pokemon::default();
    let gen1 = Catalog::new(&Draw::new(&config, 1));
    let values = |catalog: &Catalog, key| -> Vec<String> {
        catalog
            .choices(key)
            .iter()
            .map(|choice| choice.value.clone())
            .collect()
    };
    assert_eq!(values(&gen1, Key::Generation), ["1"]);
    assert_eq!(values(&gen1, Key::Obtention), ["wild", "evolution"]);
    assert_eq!(
        values(&gen1, Key::Rarity),
        ["COMMUN", "PEU_COMMUN", "RARE", "TRES_RARE", "LEGENDAIRE"]
    );
    assert!(
        !values(&gen1, Key::Type).contains(&"Ténèbres".to_owned()),
        "aucun type Ténèbres en 1ʳᵉ génération"
    );
    let gen2 = Catalog::new(&Draw::new(&config, 2));
    assert_eq!(values(&gen2, Key::Generation), ["1", "2"]);
    assert_eq!(gen2.choices(Key::Generation)[0].label, "1ʳᵉ génération");
    assert_eq!(values(&gen2, Key::Obtention), ["wild", "evolution", "egg"]);
    assert!(
        values(&gen2, Key::Type).contains(&"Ténèbres".to_owned()),
        "Noctali et Cornèbre l'apportent"
    );
    assert_eq!(values(&gen2, Key::View), ["owned", "missing"]);
    assert_eq!(values(&gen2, Key::Shiny), ["1", "0"]);
}

#[test]
fn a_page_out_of_bounds_falls_back_on_the_last_and_the_arrows_wrap() {
    let page = Page::of(251, 99, 30);
    assert_eq!((page.current, page.pages), (8, 9));
    assert_eq!((page.start, page.end), (240, 251));
    assert_eq!((page.previous(), page.next()), (7, 0));
    let empty = Page::of(0, 3, 30);
    assert_eq!(
        (empty.current, empty.pages, empty.start, empty.end),
        (0, 1, 0, 0)
    );
    assert_eq!((empty.previous(), empty.next()), (0, 0));
    assert_eq!(Page::of(5, 0, 0).pages, 5, "une taille nulle vaut une");
}

#[test]
fn the_progress_rounds_like_math_round() {
    assert_eq!(progress(2, 26), (8, format!("🟩{}", "⬛".repeat(9))));
    assert_eq!(progress(1, 8).0, 13, "12,5 s'arrondit au-dessus");
    assert_eq!(
        progress(45, 100).1,
        format!("{}{}", "🟩".repeat(5), "⬛".repeat(5))
    );
    assert_eq!(progress(26, 26), (100, "🟩".repeat(10)));
    assert_eq!(progress(0, 0), (0, "⬛".repeat(10)));
}

#[test]
fn every_custom_id_fits_in_discord_s_100_characters_even_with_all_filters() {
    let config = Pokemon::default();
    let catalog = Catalog::new(&Draw::new(&config, 2));
    let filters = Filters::decode(
        "r:PEU_COMMUN,g:2,t:Électrik,o:evolution,v:missing,s:0",
        &catalog,
    );
    let code = filters.encode();
    assert_eq!(code.split(',').count(), 6);
    let user = 99_999_999_999_999_999_i64;
    let buttons = [
        Button::Page {
            user,
            filters: &code,
            page: 99,
            nav: Nav::Previous,
        },
        Button::Toggle {
            user,
            filters: &code,
            key: Key::Shiny,
        },
        Button::Select {
            user,
            filters: &code,
            key: Key::Obtention,
        },
        Button::Ranking {
            user,
            filters: &code,
            page: 99,
        },
        Button::Letters {
            user,
            filters: &code,
            page: 99,
        },
    ];
    for button in buttons {
        let id = button.encode();
        assert!(id.chars().count() <= 100, "{id}");
        assert_eq!(Button::parse(&id), Some(button), "{id}");
    }
}

#[test]
fn the_panel_buttons_read_their_own_grammar_only() {
    assert_eq!(
        Button::parse("pk:dex|12||0|next"),
        Some(Button::Page {
            user: 12,
            filters: "",
            page: 0,
            nav: Nav::Next,
        })
    );
    assert_eq!(
        Button::Page {
            user: 12,
            filters: "g:2",
            page: 3,
            nav: Nav::Back,
        }
        .encode(),
        "pk:dex|12|g:2|3|back"
    );
    assert_eq!(Button::parse("pk:dex|12||0"), None, "sans sens");
    assert_eq!(Button::parse("pk:dext|12||x"), None, "filtre inconnu");
    assert_eq!(Button::parse("pk:dexr|0||0"), None);
    // Les panneaux de la v1 ne se relisent pas : ils répondent « panneau expiré ».
    assert_eq!(Button::parse("poke_dexf|12|g:2|0|next"), None);
    assert_eq!(Button::parse(NOOP), None);
}

#[test]
fn unown_tells_when_it_arrives() {
    assert_eq!(
        unown_closed(species::unown()),
        "❌ Zarbi n'est pas encore dans le Pokédex : il arrive avec la 2ᵉ génération."
    );
    assert_eq!(
        unown_closed(None),
        "❌ Zarbi n'est pas encore dans le Pokédex."
    );
}
