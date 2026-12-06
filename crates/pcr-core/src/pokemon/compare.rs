//! La comparaison (`/pk comparer` en v1, clic droit › Comparer en v2) : les échanges d'une espèce
//! contre une espèce qui complètent le Pokédex des deux dresseurs. Trois questions : ce que deux
//! dresseurs peuvent s'échanger, avec qui échanger, à qui manque une espèce. Tout se calcule sur les
//! doublons (`duplicates::list`), réserve d'évolution comprise ; rien n'est gardé en mémoire.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    duplicates::{self, Count, Duplicate, Edges},
    species,
};
use crate::config::Pokemon;

mod button;
mod text;
pub use button::Button;
pub use text::*;

#[cfg(test)]
mod tests;

/// Le refus d'une comparaison avec `target` : soi-même ou un bot.
pub fn refusal(viewer: i64, target: i64, bot: bool) -> Option<&'static str> {
    if viewer == target {
        Some(SELF)
    } else if bot {
        Some(BOT)
    } else {
        None
    }
}

/// Ce que la comparaison lit d'un dresseur : les espèces de son Pokédex et ce qu'il peut offrir,
/// dans l'ordre du Pokédex. Seules les espèces jouables s'offrent : on ne propose pas ce que le
/// Pokédex ne montre pas encore.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub owned: BTreeSet<u16>,
    pub offers: Vec<Duplicate>,
}

pub fn profile(
    config: &Pokemon,
    generation: u8,
    counts: &BTreeMap<u16, Count>,
    keep: bool,
    edges: &mut Edges,
) -> Profile {
    Profile {
        owned: counts.keys().copied().collect(),
        offers: duplicates::list(config, generation, counts, keep, edges)
            .into_iter()
            .filter(|entry| species::available(entry.species, generation).is_some())
            .collect(),
    }
}

/// Ce qu'on peut offrir à qui n'a pas encore l'espèce.
fn lacking(offers: &[Duplicate], receiver: &BTreeSet<u16>) -> Vec<Duplicate> {
    offers
        .iter()
        .filter(|offer| !receiver.contains(&offer.species))
        .copied()
        .collect()
}

/// `give` : ce que je peux donner, `get` : ce que je peux recevoir ; `swaps` : une espèce contre une
/// espèce, le plus petit des deux côtés (un second exemplaire donné ne comble rien de plus).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Match {
    pub give: Vec<Duplicate>,
    pub get: Vec<Duplicate>,
    pub swaps: usize,
}

pub fn compare(mine: &Profile, theirs: &Profile) -> Match {
    let give = lacking(&mine.offers, &theirs.owned);
    let get = lacking(&theirs.offers, &mine.owned);
    let swaps = give.len().min(get.len());
    Match { give, get, swaps }
}

/// Un dresseur avec qui échanger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Partner {
    pub user: i64,
    pub give: usize,
    pub get: usize,
    pub swaps: usize,
}

/// Les partenaires qui permettent au moins un échange, le plus d'échanges d'abord, puis le volume,
/// puis l'identifiant : la liste est relue à chaque page, un ordre qui bougerait montrerait un
/// dresseur deux fois et en cacherait un autre.
pub fn partners<'a>(
    mine: &Profile,
    others: impl IntoIterator<Item = (i64, &'a Profile)>,
) -> Vec<Partner> {
    // Sans rien à offrir, aucun échange n'est possible, avec personne.
    if mine.offers.is_empty() {
        return Vec::new();
    }
    let mut list: Vec<Partner> = others
        .into_iter()
        .filter_map(|(user, theirs)| {
            let found = compare(mine, theirs);
            (found.swaps > 0).then_some(Partner {
                user,
                give: found.give.len(),
                get: found.get.len(),
                swaps: found.swaps,
            })
        })
        .collect();
    list.sort_by(|a, b| {
        b.swaps
            .cmp(&a.swaps)
            .then((b.give + b.get).cmp(&(a.give + a.get)))
            .then(a.user.to_string().cmp(&b.user.to_string()))
    });
    list
}

/// Un dresseur à qui l'espèce manque ; `back` : ce qu'il pourrait offrir en retour (le nombre
/// d'espèces qui me manquent), `None` quand je n'ai rien à lui donner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Needer {
    pub user: i64,
    pub back: Option<usize>,
}

/// Ceux à qui `species` manque ; quand je peux la donner (`offer`), ceux qui peuvent offrir quelque
/// chose en retour d'abord : un échange vaut mieux qu'un cadeau.
pub fn needers<'a>(
    mine: &Profile,
    offer: Option<&Duplicate>,
    species: u16,
    others: impl IntoIterator<Item = (i64, &'a Profile)>,
) -> Vec<Needer> {
    let mut list: Vec<Needer> = others
        .into_iter()
        .filter(|(_, theirs)| !theirs.owned.contains(&species))
        .map(|(user, theirs)| Needer {
            user,
            back: offer.map(|_| lacking(&theirs.offers, &mine.owned).len()),
        })
        .collect();
    list.sort_by(|a, b| {
        b.back
            .unwrap_or(0)
            .cmp(&a.back.unwrap_or(0))
            .then(a.user.to_string().cmp(&b.user.to_string()))
    });
    list
}

/// Les deux listes d'une comparaison partagent la même page : c'est une comparaison, pas deux
/// listes. La plus courte s'arrête, l'autre continue.
pub fn page(found: &Match, requested: usize, size: u32) -> super::dex::Page {
    let longest = found.give.len().max(found.get.len());
    super::dex::Page::of(longest, requested, size)
}
