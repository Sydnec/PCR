//! Les œufs (`/pk oeuf` en v1) : la seule porte vers les bébés, qui n'apparaissent jamais.
//!
//! Seules les familles qui ont un bébé pondent, et l'œuf donne toujours ce bébé : Pikachu et Raichu
//! donnent Pichu, un Bulbizarre ne pond rien. Un couple, c'est un mâle et une femelle de la famille,
//! ou un parent de la famille et un Métamorph, qui remplace l'un des deux, jamais les deux. Chaque
//! parent ne pond qu'une fois dans sa vie ; un œuf à la fois, `perDay` par jour ; l'éclosion vient au
//! premier des deux seuils, des heures ou des messages de son propriétaire.

use super::{
    lineage,
    species::{self, Sex, Species},
};
use crate::config::Pokemon;

mod button;
mod text;
pub use button::{Button, Choice};
pub use text::*;

/// Une famille qui pond : son bébé, et les espèces qui le donnent (toute la lignée sauf les bébés).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Family {
    pub baby: &'static Species,
    pub parents: Vec<u16>,
}

/// Les familles qui ont un bébé jouable : en génération 1, aucun bébé n'existe, donc aucune.
pub fn families(generation: u8) -> Vec<Family> {
    species::all(generation)
        .filter(|species| species.baby)
        .map(|baby| Family {
            baby,
            parents: lineage::chain(baby, generation)
                .into_iter()
                .filter(|link| !link.baby)
                .map(|link| link.id)
                .collect(),
        })
        .collect()
}

/// Le bébé que `species` peut donner. Métamorph n'en donne aucun seul : c'est l'autre parent qui
/// décide de la famille.
pub fn baby_of(families: &[Family], species: &Species) -> Option<&'static Species> {
    families
        .iter()
        .find(|family| family.parents.contains(&species.id))
        .map(|family| family.baby)
}

/// `species` peut être parent : de la famille d'un bébé, ou Métamorph.
pub fn can_breed(families: &[Family], species: &Species) -> bool {
    species.is_ditto() || baby_of(families, species).is_some()
}

/// Un parent : son espèce et son sexe (Métamorph n'en a pas).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parent {
    pub species: &'static Species,
    pub sex: Option<Sex>,
}

/// L'œuf qu'un couple pondrait : le bébé, et lequel des deux tient le rôle du père (le mâle, ou
/// Métamorph quand le partenaire est une femelle).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Egg {
    pub baby: &'static Species,
    pub first_is_father: bool,
}

/// Ce que pondrait le couple `first` et `second`, dans n'importe quel ordre, ou le refus qui dit
/// pourquoi il ne pondra pas.
pub fn describe(families: &[Family], first: Parent, second: Parent) -> Result<Egg, String> {
    let (first_ditto, second_ditto) = (first.species.is_ditto(), second.species.is_ditto());
    if first_ditto && second_ditto {
        return Err(TWO_DITTOS.to_owned());
    }
    for parent in [first, second] {
        if !parent.species.is_ditto() && baby_of(families, parent.species).is_none() {
            let babies: Vec<&str> = families.iter().map(|family| family.baby.name).collect();
            return Err(no_baby(parent.species.name, &babies));
        }
    }
    if first_ditto || second_ditto {
        let partner = if first_ditto { second } else { first };
        let partner_is_mother = partner.sex == Some(Sex::Female);
        return Ok(Egg {
            baby: baby_of(families, partner.species).unwrap_or(partner.species),
            // Métamorph prend le rôle qui reste.
            first_is_father: if first_ditto {
                partner_is_mother
            } else {
                !partner_is_mother
            },
        });
    }
    let first_is_father = match (first.sex, second.sex) {
        (Some(Sex::Male), Some(Sex::Female)) => true,
        (Some(Sex::Female), Some(Sex::Male)) => false,
        _ => return Err(MALE_AND_FEMALE.to_owned()),
    };
    let (father, mother) = if first_is_father {
        (first, second)
    } else {
        (second, first)
    };
    let baby = baby_of(families, father.species);
    if baby != baby_of(families, mother.species) {
        return Err(not_same_family(father.species.name, mother.species.name));
    }
    Ok(Egg {
        baby: baby.unwrap_or(father.species),
        first_is_father,
    })
}

/// Un individu d'espèce `species` et de sexe `sex` peut-il être parent avec `partner` ?
pub fn breeds_with(
    families: &[Family],
    species: &'static Species,
    sex: Option<Sex>,
    partner: Option<Parent>,
) -> bool {
    can_breed(families, species)
        && partner
            .is_none_or(|partner| describe(families, partner, Parent { species, sex }).is_ok())
}

/// Combien de fois les chances de shiny d'une apparition sont multipliées, selon le nombre de
/// parents shiny : ×2 pour un, ×4 pour deux. Un réglage absurde vaut 1. Le tirage et l'affichage
/// lisent ce même nombre.
pub fn shiny_factor(config: &Pokemon, shiny_parents: u8) -> f64 {
    let multiplier = config.eggs.shiny_parent_multiplier;
    let multiplier = if multiplier.is_finite() {
        multiplier.max(1.0)
    } else {
        1.0
    };
    multiplier.powi(i32::from(shiny_parents))
}

/// Le bébé brille-t-il ? Les chances d'une apparition sauvage (`roll` dans [0, 1)), multipliées par
/// `factor` (parents, Charme Chroma).
pub fn hatches_shiny(config: &Pokemon, factor: f64, roll: f64) -> bool {
    roll * f64::from(config.spawn.shiny_odds.max(1)) < factor
}

/// Combien d'œufs un dresseur pond par jour (au moins un).
pub fn per_day(config: &Pokemon) -> u32 {
    config.eggs.per_day.max(1)
}

/// L'échéance d'un œuf pondu à `now_ms`, figée à la ponte.
pub fn hatch_at(config: &Pokemon, now_ms: i64) -> i64 {
    now_ms + i64::from(config.eggs.hatch_hours) * 3_600_000
}

/// Les messages qui font éclore un œuf (au moins un), figés à la ponte.
pub fn hatch_messages(config: &Pokemon) -> u32 {
    config.eggs.hatch_messages.max(1)
}

/// Les œufs sont ouverts : activés, et au moins une famille pond dans la génération.
pub fn open(config: &Pokemon, generation: u8) -> bool {
    config.eggs.enabled && !families(generation).is_empty()
}

#[cfg(test)]
mod tests;
