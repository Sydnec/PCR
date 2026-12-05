//! La vitrine (`/pk vitrine` en v1) : les Pokémon qu'un dresseur expose aux autres, pour frimer. Du
//! décor, comme le rangement du PC : elle ne change rien au jeu, et un Pokémon exposé reste jouable.
//! Son rang vit dans sa ligne (`pokemon_owned.showcase_pos`) : un Pokémon revendu ou sacrifié quitte
//! la vitrine avec la boîte, un échangé la quitte en changeant de dresseur, et un Pokémon qui évolue y
//! reste, sous sa nouvelle forme.
//!
//! Ici : le nombre de places, le déplacement, les lignes et les textes de la v1, et les boutons
//! `pk:vit…` (Mon aventure › 🏆 Vitrine, fiche d'un individu, clic droit › Vitrine). Le bouton
//! `poke_showcase_share` de la v1 garde son identifiant.

use super::{display, pc, rarity, species::Species};
use crate::{config::Pokemon, format, ids};

/// Combien de Pokémon une vitrine expose au plus (`showcase.slots`, une place au moins).
pub fn slots(config: &Pokemon) -> usize {
    usize::try_from(config.showcase.slots.max(1)).unwrap_or(1)
}

/// La vitrine rangée après avoir mis `id` à la place `place` (1 = la première), les autres se
/// décalant ; `None` : il n'y est pas. Une place trop loin le met au bout.
pub fn moved(shown: &[i64], id: i64, place: usize) -> Option<Vec<i64>> {
    let mut order: Vec<i64> = shown.iter().copied().filter(|other| *other != id).collect();
    if order.len() == shown.len() {
        return None;
    }
    let at = place.saturating_sub(1).min(order.len());
    order.insert(at, id);
    Some(order)
}

/// « de Sacha », « d'Ondine ».
pub fn of_name(name: &str) -> String {
    let vowel = name.chars().next().is_some_and(|first| {
        "aeiouyàâäéèêëîïôöûüù".contains(first.to_lowercase().next().unwrap_or(first))
    });
    if vowel {
        format!("d'{name}")
    } else {
        format!("de {name}")
    }
}

/// Un Pokémon exposé, tel que sa ligne le montre.
#[derive(Debug, Clone, Copy)]
pub struct Shown<'a> {
    pub id: i64,
    pub species: &'static Species,
    /// Son nom complet (shiny, sexe, forme).
    pub name: &'a str,
    /// Son surnom, déjà échappé.
    pub nickname: Option<&'a str>,
    pub ball: Option<&'a str>,
    pub origin: &'a str,
}

/// La ligne d'un Pokémon exposé, à la place `index` (à partir de 0), texte de la v1.
pub fn line(config: &Pokemon, index: usize, shown: &Shown<'_>) -> String {
    let rarity = rarity::rarity_of(shown.species, config);
    let name = match shown.nickname {
        Some(nickname) => format!("**{nickname}** · {}", shown.name),
        None => format!("**{}**", shown.name),
    };
    format!(
        "**{}.** {name} · {} {} · {} · `#{}`",
        index + 1,
        rarity.icon(),
        rarity.label(),
        pc::provenance(config, shown.ball, shown.origin),
        shown.id
    )
}

/// La couleur d'une vitrine : celle de son premier Pokémon.
pub fn color(species: &Species, shiny: bool) -> u32 {
    display::color(species, shiny)
}

/// Le titre de sa propre vitrine : « Ta vitrine · 3/6 ».
pub fn own_title(shown: usize, slots: usize) -> String {
    format!("Ta vitrine · {shown}/{slots}")
}

/// Le titre de la vitrine d'un autre (`name` échappé) : « Vitrine de Sacha ».
pub fn title_of(name: &str) -> String {
    format!("Vitrine {}", of_name(name))
}

/// Sa vitrine vide : elle se remplit depuis la fiche d'un Pokémon (la v1 citait `/pk vitrine
/// ajouter`).
pub fn own_empty(slots: usize) -> String {
    format!(
        "🏆 Ta vitrine est vide : expose jusqu'à {} Pokémon depuis leur fiche, dans ta boîte \
         (🏆 Exposer).",
        format::number(i64::try_from(slots).unwrap_or(i64::MAX))
    )
}

/// La vitrine vide d'un autre (`name` échappé).
pub fn empty_of(name: &str) -> String {
    format!("🏆 **{name}** n'expose encore aucun Pokémon.")
}

pub const BOT: &str = "❌ Les bots n'exposent pas de Pokémon.";

/// `label` : « #12 Pikachu ♂ ».
pub fn joined(label: &str) -> String {
    format!("🏆 **{label}** rejoint ta vitrine.")
}

pub fn moved_text(label: &str) -> String {
    format!("🏆 **{label}** change de place dans ta vitrine.")
}

pub fn left(id: i64) -> String {
    format!("↩️ Le Pokémon #{id} quitte ta vitrine.")
}

pub fn not_shown(id: i64) -> String {
    format!("❌ Le Pokémon #{id} n'est pas dans ta vitrine.")
}

pub fn not_in_box(id: i64) -> String {
    format!("❌ Le Pokémon #{id} n'est pas dans ta boîte.")
}

pub fn already(id: i64) -> String {
    format!("❌ Le Pokémon #{id} est déjà dans ta vitrine.")
}

pub fn full(shown: usize, slots: usize) -> String {
    format!(
        "❌ Ta vitrine est pleine ({}/{slots}) : retires-en un d'abord.",
        shown.min(slots)
    )
}

pub const SHARE_EMPTY: &str = "❌ Ta vitrine est vide.";

/// Le délai entre deux envois : `retry_ms`, l'heure du prochain possible.
pub fn share_cooldown(retry_ms: i64) -> String {
    format!(
        "⏳ Ta vitrine a déjà été montrée il y a peu : prochain envoi possible <t:{}:R>.",
        (retry_ms + 999).div_euclid(1000)
    )
}

/// Le délai entre deux envois d'une vitrine, en ms.
pub fn share_cooldown_ms(config: &Pokemon) -> i64 {
    i64::from(config.showcase.share_cooldown_minutes) * 60_000
}

/// L'heure du prochain envoi après un envoi à `shared_ms`.
pub fn share_retry_at(config: &Pokemon, shared_ms: i64) -> i64 {
    shared_ms + share_cooldown_ms(config)
}

/// `channel` : la mention du salon.
pub fn shared_in(channel: &str) -> String {
    format!("✅ Ta vitrine est montrée dans {channel}.")
}

pub fn cannot_post(channel: &str) -> String {
    format!("❌ Je n'ai pas pu publier dans {channel}. Tu peux réessayer.")
}

pub const SHARE_UNSURE: &str =
    "⚠️ L'envoi a échoué, mais il a peut-être abouti quand même : va voir le salon.";

/// Les boutons de la vitrine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// `pk:vit|<dresseur>` : sa vitrine, à la place du panneau (depuis Mon aventure).
    View { user: i64 },
    /// `pk:vitx|<pokémon>|<espèce>|<page>` : expose ou retire, depuis la fiche (l'espèce qui filtre la
    /// boîte et la page, pour la redessiner).
    Toggle {
        pokemon: i64,
        species: u16,
        page: usize,
    },
    /// `pk:vitp` : le menu de sa vitrine ; le Pokémon choisi arrive avec le clic.
    Pick,
    /// `pk:vitm|<pokémon>|<place>` : le change de place.
    Move { pokemon: i64, place: usize },
    /// `pk:vitr|<pokémon>` : le retire.
    Remove { pokemon: i64 },
    /// `poke_showcase_share` (v1) : la montre dans le salon.
    Share,
}

const SHARE: &str = "poke_showcase_share";

impl Button {
    pub fn parse(custom_id: &str) -> Option<Self> {
        let parsed = ids::Parsed::new(custom_id);
        Some(match parsed.action {
            "pk:vit" => Self::View {
                user: parsed.id(0)?,
            },
            "pk:vitx" => Self::Toggle {
                pokemon: parsed.id(0)?,
                species: parsed.arg(1)?.parse().ok()?,
                page: parsed.arg(2)?.parse().ok()?,
            },
            "pk:vitp" => Self::Pick,
            "pk:vitm" => Self::Move {
                pokemon: parsed.id(0)?,
                place: parsed.arg(1)?.parse().ok().filter(|place| *place > 0)?,
            },
            "pk:vitr" => Self::Remove {
                pokemon: parsed.id(0)?,
            },
            SHARE => Self::Share,
            _ => return None,
        })
    }

    pub fn encode(self) -> String {
        match self {
            Self::View { user } => ids::encode("pk:vit", &[&user]),
            Self::Toggle {
                pokemon,
                species,
                page,
            } => ids::encode("pk:vitx", &[&pokemon, &species, &page]),
            Self::Pick => "pk:vitp".to_owned(),
            Self::Move { pokemon, place } => ids::encode("pk:vitm", &[&pokemon, &place]),
            Self::Remove { pokemon } => ids::encode("pk:vitr", &[&pokemon]),
            Self::Share => SHARE.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pokemon::species;

    #[test]
    fn moving_a_pokemon_shifts_the_others() {
        assert_eq!(moved(&[1, 2, 3, 4], 3, 1), Some(vec![3, 1, 2, 4]));
        assert_eq!(moved(&[1, 2, 3, 4], 1, 3), Some(vec![2, 3, 1, 4]));
        assert_eq!(moved(&[1, 2, 3], 2, 9), Some(vec![1, 3, 2]), "au bout");
        assert_eq!(moved(&[1, 2, 3], 2, 0), Some(vec![2, 1, 3]), "devant");
        assert_eq!(moved(&[1, 2, 3], 7, 1), None);
    }

    #[test]
    fn the_v1_texts() {
        assert_eq!(of_name("Sacha"), "de Sacha");
        assert_eq!(of_name("Ondine"), "d'Ondine");
        assert_eq!(of_name("Élise"), "d'Élise");
        assert_eq!(title_of("Pierre"), "Vitrine de Pierre");
        assert_eq!(own_title(3, 6), "Ta vitrine · 3/6");
        assert_eq!(
            full(7, 6),
            "❌ Ta vitrine est pleine (6/6) : retires-en un d'abord."
        );
        assert_eq!(
            share_cooldown(1_500),
            "⏳ Ta vitrine a déjà été montrée il y a peu : prochain envoi possible <t:2:R>."
        );
        let config = Pokemon::default();
        assert_eq!(share_retry_at(&config, 0), 3_600_000);
        assert_eq!(slots(&config), 6);
        let pikachu = species::get(25).expect("Pikachu");
        let shown = Shown {
            id: 12,
            species: pikachu,
            name: "Pikachu ♂",
            nickname: Some("Pika"),
            ball: Some("poke"),
            origin: "capture",
        };
        assert_eq!(
            line(&config, 0, &shown),
            "**1.** **Pika** · Pikachu ♂ · 🟢 Peu commun · <:pokeball:1551325915160514690> Poké Ball · `#12`"
        );
    }

    #[test]
    fn every_button_reads_back_as_written() {
        for button in [
            Button::View { user: 7 },
            Button::Toggle {
                pokemon: 12,
                species: 0,
                page: 2,
            },
            Button::Pick,
            Button::Move {
                pokemon: 12,
                place: 3,
            },
            Button::Remove { pokemon: 12 },
            Button::Share,
        ] {
            assert_eq!(Button::parse(&button.encode()), Some(button));
        }
        assert_eq!(Button::parse("poke_showcase_share"), Some(Button::Share));
        assert_eq!(Button::parse("pk:vitm|12|0"), None);
    }
}
