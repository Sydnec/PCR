//! La revente (`/pk revendre` en v1) : convertir en points ce qu'on a en trop. Un doublon de Pokémon
//! se revend selon sa rareté (`pokemon.sell.byRarity`), un objet selon la valeur que lui donne le
//! catalogue (`sellValue`). La seule règle qui ne se règle pas : on ne vend que des doublons, l'entrée
//! de Pokédex est toujours conservée (`pcr_db::pokemon::pc::take`). Textes de la v1, et les boutons
//! des panneaux qui revendent.

use std::fmt::Write as _;

use super::{
    rarity::{Rarity, rarity_of},
    species::Species,
};
use crate::{config::Pokemon, format, ids};

/// Ce que vaut un exemplaire. Un tarif absent vaut zéro, donc invendable : mieux vaut une espèce
/// qu'on ne peut pas revendre qu'un prix inventé. C'est ce qui met les shiny hors commerce, par un
/// multiplicateur nul.
pub fn pokemon_price(config: &Pokemon, species: &'static Species, shiny: bool) -> u32 {
    let table = &config.sell.by_rarity;
    let base = match rarity_of(species, config) {
        Rarity::Common => table.commun,
        Rarity::Uncommon => table.peu_commun,
        Rarity::Rare => table.rare,
        Rarity::VeryRare => table.tres_rare,
        Rarity::Legendary => table.legendaire,
    };
    if !shiny {
        return base;
    }
    // Un multiplicateur absurde (négatif, infini) vaut « ne se revend pas » plutôt qu'un prix fou.
    let multiplier = config.sell.shiny_multiplier;
    if !multiplier.is_finite() || multiplier <= 0.0 {
        return 0;
    }
    let price = (f64::from(base) * multiplier).round();
    if price >= f64::from(u32::MAX) {
        u32::MAX
    } else {
        // Borné ci-dessus et positif : la conversion ne perd rien.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let price = price as u32;
        price
    }
}

/// La quantité saisie n'est pas un entier positif.
pub const BAD_QUANTITY: &str = "❌ Il faut revendre au moins un exemplaire.";
pub const BAD_ITEM_QUANTITY: &str = "❌ Il faut revendre au moins un objet.";
pub const UNKNOWN_ITEM: &str = "❌ Objet inconnu.";
pub const UNKNOWN_SPECIES: &str = "❌ Espèce inconnue.";
/// Une panne : la transaction a été annulée, rien n'est parti.
pub const FAILED: &str = "❌ Erreur base de données, rien n'a été vendu.";
/// `/revendre` : une ligne d'aide de l'autocomplétion a été choisie.
pub const PICK_FROM_LIST: &str = "❌ Choisis une proposition dans la liste d'autocomplétion.";
/// `/revendre` : l'autocomplétion n'a rien à proposer.
pub const NOTHING_TO_SELL: &str = "Tu n'as rien à revendre pour le moment";
pub const PICK_SPECIES_FIRST: &str = "⚠️ Choisis d'abord l'espèce dans l'option « espece »";

/// Une espèce de `/revendre pokemon` : ses doublons et leur prix, les deux chiffres qui décident de
/// la quantité.
pub fn species_choice(name: &str, spare: i64, unit: i64) -> String {
    format!(
        "{name} — {spare} en trop, {} pts pièce",
        crate::format::number(unit)
    )
}

/// Un objet de `/revendre objet`.
pub fn item_choice(label: &str, count: i64, unit: i64) -> String {
    format!(
        "{label} ×{count} — {} pts pièce",
        crate::format::number(unit)
    )
}

/// Une panne au milieu d'une revente par lot (le récapitulatif du parc) : ce qui est déjà vendu
/// l'est pour de bon, ce Pokémon-ci et les suivants restent.
pub fn not_sold(id: i64) -> String {
    format!("Erreur base de données : #{id} n'a pas été revendu.")
}

/// Une espèce ou un objet qui n'a pas de prix.
pub fn not_for_sale(name: &str) -> String {
    format!("❌ **{name}** ne se revend pas.")
}

/// Un individu désigné qui est verrouillé : le verrou se lève depuis sa fiche.
pub fn locked(id: i64) -> String {
    format!(
        "❌ Le Pokémon #{id} est verrouillé 🛡️ : déverrouille-le depuis sa fiche pour le revendre."
    )
}

/// Un individu désigné qui ne peut pas partir : le dernier de son espèce, ou plus à lui.
pub fn kept(id: i64) -> String {
    format!(
        "❌ Le Pokémon #{id} ne peut pas être revendu : c'est ton dernier de son espèce, ou il \
         n'est plus à toi."
    )
}

/// Un lot qui ne passe pas, avec les vrais chiffres : ce qu'on a, ce qui se revend, ce qui est
/// verrouillé.
pub fn not_enough(name: &str, owned: i64, spare: i64, locked: i64, quantity: i64) -> String {
    let plural = |n: i64| if n > 1 { "s" } else { "" };
    let mut text = format!(
        "❌ Tu as **{}** {name}, dont **{}** revendable{}",
        format::number(owned),
        format::number(spare),
        plural(spare)
    );
    if locked > 0 {
        let _ = write!(
            text,
            " et **{}** verrouillé{} 🛡️",
            format::number(locked),
            plural(locked)
        );
    }
    let _ = write!(
        text,
        " : impossible d'en revendre **{}**. Il reste toujours au moins un exemplaire de chaque \
         Pokémon.",
        format::number(quantity)
    );
    text
}

/// Un objet qu'on n'a pas en assez grand nombre.
pub fn missing_items(quantity: i64, emoji: &str, label: &str) -> String {
    format!(
        "❌ Tu n'as pas **{}** {emoji} {label} à revendre.",
        format::number(quantity)
    )
}

/// La vente conclue. `what` porte déjà son gras : la quantité et le nom d'un seul tenant (deux paires
/// de `**` imbriquées se refermeraient l'une l'autre).
pub fn sold(what: &str, points: i64) -> String {
    format!(
        "✅ Tu revends {what} pour **{}** points.",
        format::number(points)
    )
}

/// Des Pokémon vendus : « **2× Roucool ♂** ».
pub fn pokemon_lot(quantity: i64, name: &str) -> String {
    format!("**{}× {name}**", format::number(quantity))
}

/// Des objets vendus : « 🍬 **2× Super Bonbon** ».
pub fn item_lot(quantity: i64, emoji: &str, label: &str) -> String {
    format!("{emoji} **{}× {label}**", format::number(quantity))
}

/// Les boutons et menus qui revendent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button<'a> {
    /// `pk:sell|<pokémon>|<espèce>|<page>` : la confirmation, depuis la fiche (l'espèce et la page
    /// sont celles de la boîte d'où elle vient).
    Ask {
        pokemon: i64,
        species: u16,
        page: usize,
    },
    /// `pk:sellok|<pokémon>|<espèce>|<page>` : la vente confirmée.
    Confirm {
        pokemon: i64,
        species: u16,
        page: usize,
    },
    /// `pk:selli|<dresseur>` : le menu des objets du sac qui se revendent.
    Item { user: i64 },
    /// `pk:sellim|<objet>` : la modale de la quantité, envoyée.
    ItemForm { key: &'a str },
}

impl<'a> Button<'a> {
    pub fn parse(custom_id: &'a str) -> Option<Self> {
        let parsed = ids::Parsed::new(custom_id);
        let target = || -> Option<(i64, u16, usize)> {
            Some((
                parsed.id(0)?,
                parsed.arg(1)?.parse().ok()?,
                parsed.arg(2)?.parse().ok()?,
            ))
        };
        Some(match parsed.action {
            "pk:sell" => {
                let (pokemon, species, page) = target()?;
                Self::Ask {
                    pokemon,
                    species,
                    page,
                }
            }
            "pk:sellok" => {
                let (pokemon, species, page) = target()?;
                Self::Confirm {
                    pokemon,
                    species,
                    page,
                }
            }
            "pk:selli" => Self::Item {
                user: parsed.id(0)?,
            },
            "pk:sellim" => Self::ItemForm {
                key: parsed.arg(0).filter(|key| !key.is_empty())?,
            },
            _ => return None,
        })
    }

    pub fn encode(self) -> String {
        match self {
            Self::Ask {
                pokemon,
                species,
                page,
            } => ids::encode("pk:sell", &[&pokemon, &species, &page]),
            Self::Confirm {
                pokemon,
                species,
                page,
            } => ids::encode("pk:sellok", &[&pokemon, &species, &page]),
            Self::Item { user } => ids::encode("pk:selli", &[&user]),
            Self::ItemForm { key } => ids::encode("pk:sellim", &[&key]),
        }
    }
}

#[cfg(test)]
mod tests;
