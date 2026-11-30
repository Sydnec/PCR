//! La loterie quotidienne (`/pk loterie` en v1) : un tirage par dresseur et par jour, un lot ou rien.
//!
//! Deux tirages enchaînés : l'objet, pondéré par la table de la loterie (`items::Table::Lottery`),
//! puis la quantité, où chaque exemplaire de plus est `lotDecay` fois moins probable que le précédent.
//! Le jour est celui de Paris, comme partout en v2 (la v1 comptait en UTC). Textes de la v1.

use jiff::Timestamp;
use rand::{Rng, RngExt as _};

use super::items::{self, CatalogueItem, Table};
use crate::{clock, config::Pokemon};

/// Le jour d'un tirage, celui de Paris : « 2026-11-30 ».
pub fn day(at: Timestamp) -> String {
    clock::paris_date(at).to_string()
}

/// L'instant où le tirage revient : le prochain minuit de Paris. On l'affiche plutôt qu'un « reviens
/// demain » : personne n'a à deviner le fuseau du bot.
pub fn next_draw(at: Timestamp) -> Timestamp {
    clock::next_paris_midnight(at)
}

/// Combien d'exemplaires sortent d'un lot (`CatalogueItem::lot`), à la position `roll` (dans [0, 1)). Le tirage était
/// uniforme à l'origine, et c'était son défaut : cinq Poké Balls tombaient aussi souvent qu'une seule.
/// À `lotDecay` 1 (ou un réglage absurde), on retrouve l'uniforme.
pub fn lot_at(config: &Pokemon, (min, max): (u32, u32), roll: f64) -> u32 {
    if max <= min {
        return min;
    }
    let raw = config.lottery.lot_decay;
    let decay = if raw.is_finite() && raw > 0.0 {
        raw
    } else {
        1.0
    };
    let weights: Vec<f64> = (0..=max - min)
        .map(|extra| decay.powi(i32::try_from(extra).unwrap_or(i32::MAX)))
        .collect();
    let target = roll * weights.iter().sum::<f64>();
    let mut cumulative = 0.0;
    for (extra, weight) in (0_u32..).zip(&weights) {
        cumulative += weight;
        if target < cumulative {
            return min + extra;
        }
    }
    max
}

/// Les objets reliés par `upgradesTo`, dans les deux sens : la Super Canne et la Méga Canne. Un objet
/// que rien ne relie n'a pas de chaîne (liste vide).
pub fn upgrade_chain<'a>(config: &'a Pokemon, key: &str) -> Vec<CatalogueItem<'a>> {
    let mut chain: Vec<CatalogueItem<'a>> = items::get(config, key).into_iter().collect();
    let target_of = |item: &CatalogueItem<'_>| {
        item.item
            .upgrades_to
            .as_deref()
            .filter(|target| *target != item.key)
            .map(str::to_owned)
    };
    loop {
        let linked: Vec<CatalogueItem<'a>> = items::all(config)
            .filter(|other| chain.iter().all(|member| member.key != other.key))
            .filter(|other| {
                chain.iter().any(|member| {
                    target_of(other).as_deref() == Some(member.key)
                        || target_of(member).as_deref() == Some(other.key)
                })
            })
            .collect();
        if linked.is_empty() {
            break;
        }
        chain.extend(linked);
    }
    if chain.len() > 1 { chain } else { Vec::new() }
}

/// Le dresseur garde-t-il le maximum de chaque objet de la chaîne de `key` ? Un gain de plus ne
/// pourrait que se vendre : avec les deux cannes, la loterie n'en donne plus. Un objet seul (la
/// Master Ball) n'est jamais concerné : sa limite se règle par la vente.
pub fn chain_full(config: &Pokemon, held: &[(String, i64)], key: &str) -> bool {
    let chain = upgrade_chain(config, key);
    !chain.is_empty()
        && chain.iter().all(|member| {
            member.cap().is_some_and(|cap| {
                held.iter()
                    .find(|(key, _)| key == member.key)
                    .is_some_and(|(_, count)| *count >= i64::from(cap))
            })
        })
}

/// Un lot gagné.
#[derive(Debug, Clone, Copy)]
pub struct Prize<'a> {
    pub item: CatalogueItem<'a>,
    pub quantity: u32,
}

/// Le tirage aux positions données (dans [0, 1)) : la porte, l'objet, la quantité. `held` (le sac du
/// dresseur) écarte ce qu'il a déjà au complet ; la porte, elle, ne bouge pas : la chance de gagner
/// reste celle de tous, et le lot se tire parmi le reste.
pub fn draw_at<'a>(
    config: &'a Pokemon,
    generation: u8,
    held: &[(String, i64)],
    rolls: [f64; 3],
) -> Option<Prize<'a>> {
    let chance = Table::Lottery.chance(config, generation);
    if chance <= 0.0 || rolls[0] >= chance {
        return None;
    }
    let pool: Vec<(CatalogueItem<'a>, f64)> = items::all(config)
        .map(|item| {
            let weight = if chain_full(config, held, item.key) {
                0.0
            } else {
                Table::Lottery.weight(&item, config, generation)
            };
            (item, weight)
        })
        .filter(|(_, weight)| *weight > 0.0)
        .collect();
    let target = rolls[1] * pool.iter().map(|(_, weight)| weight).sum::<f64>();
    let mut cumulative = 0.0;
    let item = pool
        .iter()
        .find(|(_, weight)| {
            cumulative += weight;
            target < cumulative
        })
        .or_else(|| pool.last())
        .map(|(item, _)| *item)?;
    Some(Prize {
        item,
        quantity: lot_at(config, item.lot(), rolls[2]),
    })
}

/// Le tirage, avec le hasard du cas d'usage.
pub fn draw<'a>(
    config: &'a Pokemon,
    generation: u8,
    held: &[(String, i64)],
    rng: &mut (impl Rng + ?Sized),
) -> Option<Prize<'a>> {
    draw_at(
        config,
        generation,
        held,
        [rng.random(), rng.random(), rng.random()],
    )
}

pub const TITLE: &str = "🎰 Loterie du jour";
/// « Tu as déjà joué » n'est pas une erreur : c'est la règle, dite dans le même panneau.
pub const PLAYED: &str = "Tu as déjà tenté ta chance aujourd'hui.";
pub const NOTHING: &str = "Rien cette fois.";
pub const CLOSED: &str = "❌ La loterie est fermée.";
/// Une panne : la transaction a été annulée, le tirage du jour reste à faire.
pub const FAILED: &str = "❌ Erreur base de données, ton tirage est intact.";
/// Le rappel de `/solde`, à soi seulement : le tirage d'un autre ne se joue pas d'ici.
pub const REMINDER: &str = "🎰 Ta loterie du jour t'attend : `/pokemon` › Loterie";

/// Le lot gagné, en une phrase : « 🍬 Tu gagnes **2× Super Bonbon** ! ».
pub fn won(emoji: &str, quantity: u32, label: &str) -> String {
    format!("{emoji} Tu gagnes **{quantity}× {label}** !")
}

/// L'heure du prochain tirage, relative.
pub fn next_line(at: Timestamp) -> String {
    format!("Prochain tirage <t:{}:R>.", at.as_second())
}

#[cfg(test)]
mod tests;
