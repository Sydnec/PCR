//! Le Pokédex tient dans les limites de Discord, à la plus grande page que la config accepte :
//! celles d'un embed (description, champs, total) et celles des rangées d'un message classique.

use pcr_app::pokemon::dex::Entry;
use pcr_core::{
    config::{GameConfig, edit},
    pokemon::{
        dex::{Catalog, Owned, Page},
        species,
        weights::Draw,
    },
};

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
        Component::SelectMenu(menu) => ids.push(menu.custom_id.clone()),
        _ => {}
    }
}

#[test]
fn the_fullest_page_fits_in_discord_s_limits() {
    let config = GameConfig::default();
    let draw = Draw::new(&config.pokemon, 2);
    let catalog = Catalog::new(&draw);
    // Tous les filtres posés, chacun à sa valeur la plus longue.
    let filters = Filters::decode(
        "r:PEU_COMMUN,g:2,t:Électrik,o:evolution,v:missing,s:0",
        &catalog,
    );
    assert_eq!(
        filters.encode(),
        "r:PEU_COMMUN,g:2,t:Électrik,o:evolution,v:missing,s:0"
    );
    // La plus grande page que `/admin config` accepte.
    let size = (1..=1000_u32)
        .take_while(|size| edit::parse("pokemon.pokedex.pageSize", &size.to_string()).is_ok())
        .last()
        .expect("a page size");
    assert!(size < 1000, "la taille d'une page doit être bornée");
    let page = Page::of(251, 3, size);
    // Les noms les plus longs, tous possédés en nombre : la page la plus bavarde possible.
    let mut longest: Vec<_> = species::all(2).collect();
    longest.sort_by_key(|species| std::cmp::Reverse(species.name.chars().count()));
    let entries = longest
        .into_iter()
        .take(page.end - page.start)
        .map(|species| Entry {
            species,
            owned: Owned {
                normal: 12_345,
                shiny: 1_234,
            },
            obtention: Obtention::Evolution,
        })
        .collect();
    let dex = Dex {
        user: i64::MAX,
        catalog,
        filters,
        total: 251,
        species: 251,
        shinies: 251,
        captures: 9_999_999,
        matching: 251,
        owned_here: 251,
        page,
        entries,
        unown: true,
    };
    let (embed, components) = panel(&dex, &"W".repeat(32));
    // Les limites d'un embed.
    let chars = |text: &str| text.chars().count();
    let description = embed.description.as_deref().map_or(0, chars);
    assert!(
        description <= 4096,
        "{description} caractères de description"
    );
    assert!(embed.fields.len() <= 25, "{} champs", embed.fields.len());
    for field in &embed.fields {
        assert!(
            chars(&field.value) <= 1024,
            "{} caractères",
            chars(&field.value)
        );
    }
    let total = embed.title.as_deref().map_or(0, chars)
        + description
        + embed
            .footer
            .as_ref()
            .map_or(0, |footer| chars(&footer.text))
        + embed
            .fields
            .iter()
            .map(|field| chars(&field.name) + chars(&field.value))
            .sum::<usize>();
    assert!(total <= 6000, "{total} caractères d'embed");
    // Un message classique : cinq rangées, cinq boutons par rangée.
    assert!(components.len() <= 5, "{} rangées", components.len());
    let (mut count, mut text, mut ids) = (0, 0, Vec::new());
    for row in &components {
        if let Component::ActionRow(row) = row {
            assert!(
                row.components.len() <= 5,
                "{} boutons",
                row.components.len()
            );
        }
        walk(row, &mut count, &mut text, &mut ids);
    }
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
