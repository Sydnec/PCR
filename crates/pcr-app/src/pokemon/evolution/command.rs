//! `/evolution espece [individu]` : les espèces et les individus que proposent ses options, et celui
//! qui évolue, choisi ou désigné d'office. L'écran qui suit est celui de la fiche ([`super::view`]).

use pcr_core::pokemon::{
    evolution::{self as rules, command as text},
    pc as pc_rules,
    species::{self, Species},
    trades::Creature,
};
use pcr_db::{DbError, pokemon::pc as boxes};

use crate::{App, error::UseCaseError, pokemon::trades::accept::creature_of};

/// Une espèce que le dresseur possède et qui peut évoluer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owned {
    pub species: &'static Species,
    pub total: u32,
    pub shinies: u32,
}

/// Les espèces de `user` qui évoluent, par numéro de Pokédex.
pub async fn evolvable(app: &App, user: i64) -> Result<Vec<Owned>, DbError> {
    let generation = super::super::generation(app);
    let mut conn = app.db.reader().acquire().await?;
    let mut owned: Vec<Owned> = Vec::new();
    // `all` trie par espèce : une espèce est un lot contigu.
    for boxed in boxes::all(&mut conn, user).await? {
        let individual = &boxed.individual;
        match owned.last_mut() {
            Some(last) if i64::from(last.species.id) == individual.species => {
                last.total += 1;
                last.shinies += u32::from(individual.shiny);
            }
            _ => {
                let Some(species) = u16::try_from(individual.species)
                    .ok()
                    .and_then(species::get)
                    .filter(|species| rules::evolves(generation, species))
                else {
                    continue;
                };
                owned.push(Owned {
                    species,
                    total: 1,
                    shinies: u32::from(individual.shiny),
                });
            }
        }
    }
    Ok(owned)
}

/// Les individus de `species` que `user` peut faire évoluer : aucun s'il n'en a qu'un, qui reste.
/// Décrits comme dans les menus des échanges, avec leur identifiant.
pub async fn individuals(app: &App, user: i64, species: u16) -> Result<Vec<Creature>, DbError> {
    let mut conn = app.db.reader().acquire().await?;
    Ok(boxes::all(&mut conn, user)
        .await?
        .iter()
        .filter(|boxed| boxed.individual.species == i64::from(species) && !boxed.last)
        .filter_map(|boxed| creature_of(&boxed.individual))
        .collect())
}

/// Celui qui évolue : `chosen`, revalidé (tapé à la main ou périmé, il peut être parti ou d'une
/// autre espèce), ou à défaut celui que désigne [`text::auto_evolver`].
pub async fn evolver(
    app: &App,
    user: i64,
    species: &'static Species,
    chosen: Option<i64>,
) -> Result<i64, UseCaseError> {
    let config = app.game_config();
    let generation = super::super::generation(app);
    // Une espèce qui n'évolue qu'avec un objet (Onix et le Catalyseur) passe : l'écran le dira.
    if let Err(blocked) = rules::plan(&config.pokemon, generation, species, None, None, false)
        && blocked.needs.is_empty()
    {
        return Err(UseCaseError::refused(rules::refused(&blocked.text)));
    }
    let mut conn = app.db.reader().acquire().await.map_err(DbError::from)?;
    if let Some(id) = chosen {
        let found = boxes::get(&mut conn, id)
            .await?
            .filter(|found| found.user == user)
            .ok_or_else(|| UseCaseError::refused(pc_rules::not_in_box(id)))?;
        if found.species != i64::from(species.id) {
            return Err(UseCaseError::refused(rules::refused(&text::not_a(
                id,
                species.name,
            ))));
        }
        return Ok(id);
    }
    let candidates: Vec<text::Candidate> = boxes::all(&mut conn, user)
        .await?
        .iter()
        .map(|boxed| &boxed.individual)
        .filter(|individual| individual.species == i64::from(species.id))
        .map(|individual| text::Candidate {
            id: individual.id,
            locked: individual.locked,
            shiny: individual.shiny,
            traded: individual.origin == pc_rules::TRADED,
        })
        .collect();
    if let Some(id) = text::auto_evolver(&candidates) {
        return Ok(id);
    }
    // Aucun : le refus dit ce qu'il faudrait, avec le tarif de la fiche.
    Err(UseCaseError::refused(rules::refused(&match rules::plan(
        &config.pokemon,
        generation,
        species,
        None,
        None,
        false,
    ) {
        Ok(plan) => rules::shortage(species.name, plan.required, plan.sacrifices, Some((0, 0))),
        Err(blocked) => blocked.text,
    })))
}
