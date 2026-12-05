//! Les œufs côté cas d'usage : l'œuf en cours, les partenaires possibles d'un parent, la ponte (une
//! transaction : les deux parents deviennent stériles et l'œuf naît, ou rien), l'éclosion (une
//! transaction : l'œuf éclôt, le bébé entre en boîte, paliers de starter et Charme Chroma), le
//! compteur de messages, le balayage chaque minute et l'annonce dans le salon des apparitions.

use std::{sync::Arc, time::Duration};

use pcr_core::{
    clock,
    pokemon::{
        bag::DISABLED as POKEMON_DISABLED,
        capture,
        display::display_name,
        eggs::{self as rules, Choice, Family, Parent},
        locked_by_default,
        species::{self, Sex, Species},
    },
};
use pcr_db::{
    Conn, DbError,
    pokemon::{
        collection::{self, NewOwned},
        eggs::{self as store, Breeder, Egg, NewEgg},
        pc::{self as boxes, Individual},
    },
};
use rand::{Rng, RngExt as _};
use tokio::sync::watch;

use super::{charms, starter};
use crate::{App, error::UseCaseError, outbox::Outbox};

/// Le balayage des œufs dont l'échéance est passée.
const TICK: Duration = Duration::from_mins(1);

/// Les œufs se pondent : activés, et une famille pond dans la génération jouable.
pub fn open(app: &App) -> bool {
    let config = app.game_config();
    config.pokemon.enabled && rules::open(&config.pokemon, super::generation(app))
}

fn species_of(id: i64) -> Option<&'static Species> {
    u16::try_from(id).ok().and_then(species::get)
}

/// Un œuf en couvaison, prêt à afficher.
#[derive(Debug, Clone, PartialEq)]
pub struct EggView {
    pub egg: Egg,
    pub baby: &'static Species,
    pub father: &'static Species,
    pub mother: &'static Species,
    /// Le facteur du Charme Chroma de son dresseur pour le bébé (1 sans).
    pub charm: f64,
}

async fn egg_view(conn: &mut Conn, app: &App, egg: Egg) -> Result<Option<EggView>, DbError> {
    let config = app.game_config();
    let (Some(baby), Some(father), Some(mother)) = (
        species_of(egg.species),
        species_of(egg.father_species),
        species_of(egg.mother_species),
    ) else {
        return Ok(None);
    };
    let held = charms::held(conn, &config, egg.user).await?;
    Ok(Some(EggView {
        charm: capture::charm_factor(&config.pokemon, baby, &held),
        egg,
        baby,
        father,
        mother,
    }))
}

/// L'œuf que `user` couve.
pub async fn view(app: &App, user: i64) -> Result<Option<EggView>, DbError> {
    let mut conn = app.db.reader().acquire().await?;
    match store::incubating(&mut conn, user).await? {
        Some(egg) => egg_view(&mut conn, app, egg).await,
        None => Ok(None),
    }
}

/// Un groupe de partenaires possibles : le plus récent des fertiles pondra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Partner {
    pub choice: Choice,
    pub species: &'static Species,
    pub count: i64,
    /// Le bébé que donne le groupe ; `None` : Métamorph.
    pub baby: Option<&'static Species>,
}

/// Un parent et ses partenaires possibles dans sa boîte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Partners {
    pub first: Individual,
    pub species: &'static Species,
    pub partners: Vec<Partner>,
}

fn parent_of(individual: &Individual, species: &'static Species) -> Parent {
    Parent {
        species,
        sex: individual.sex.as_deref().and_then(Sex::from_code),
    }
}

/// Le parent `pokemon` de `user` : à lui, fertile, et d'une famille qui pond (ou Métamorph).
async fn first_parent(
    conn: &mut Conn,
    families: &[Family],
    user: i64,
    pokemon: i64,
) -> Result<(Individual, &'static Species), UseCaseError> {
    let individual = boxes::get(conn, pokemon)
        .await?
        .filter(|found| found.user == user)
        .ok_or_else(|| UseCaseError::refused(pcr_core::pokemon::pc::not_in_box(pokemon)))?;
    if individual.sterile {
        return Err(UseCaseError::refused(rules::sterile(pokemon)));
    }
    let species = species_of(individual.species)
        .ok_or_else(|| UseCaseError::refused(pcr_core::pokemon::pc::not_in_box(pokemon)))?;
    if !rules::can_breed(families, species) {
        let babies: Vec<&str> = families.iter().map(|family| family.baby.name).collect();
        return Err(UseCaseError::refused(rules::no_baby(species.name, &babies)));
    }
    Ok((individual, species))
}

fn guard(app: &App) -> Result<(), UseCaseError> {
    let config = app.game_config();
    if !config.pokemon.enabled {
        return Err(UseCaseError::refused(POKEMON_DISABLED));
    }
    if !config.pokemon.eggs.enabled {
        return Err(UseCaseError::refused(rules::DISABLED));
    }
    Ok(())
}

/// Les partenaires possibles du parent `pokemon` : les fertiles compatibles de sa boîte, groupés.
pub async fn partners(app: &App, user: i64, pokemon: i64) -> Result<Partners, UseCaseError> {
    guard(app)?;
    let generation = super::generation(app);
    let families = rules::families(generation);
    let mut conn = app.db.reader().acquire().await.map_err(DbError::from)?;
    let (first, species) = first_parent(&mut conn, &families, user, pokemon).await?;
    let partner = parent_of(&first, species);
    let partners = groups(&mut conn, &families, generation, user, Some(partner)).await?;
    Ok(Partners {
        first,
        species,
        partners,
    })
}

/// Les parents possibles de `user`, groupés comme le choix d'un parent sur le site : les fertiles
/// d'une famille qui pond (ou Métamorph), par espèce, shiny et sexe.
pub async fn parents(app: &App, user: i64) -> Result<Vec<Partner>, DbError> {
    let generation = super::generation(app);
    let families = rules::families(generation);
    let mut conn = app.db.reader().acquire().await?;
    groups(&mut conn, &families, generation, user, None).await
}

/// Les groupes de fertiles de `user` qui peuvent pondre (avec `partner`, s'il est donné).
async fn groups(
    conn: &mut Conn,
    families: &[Family],
    generation: u8,
    user: i64,
    partner: Option<Parent>,
) -> Result<Vec<Partner>, DbError> {
    Ok(store::fertile_groups(conn, user)
        .await?
        .into_iter()
        .filter_map(|group| {
            let species = u16::try_from(group.species)
                .ok()
                .and_then(|id| species::available(id, generation))?;
            let sex = group.sex.as_deref().and_then(Sex::from_code);
            rules::breeds_with(families, species, sex, partner).then(|| Partner {
                choice: Choice {
                    species: species.id,
                    shiny: group.shiny,
                    sex,
                },
                species,
                count: group.count,
                baby: rules::baby_of(families, species),
            })
        })
        .collect())
}

/// Un parent d'une ponte : un individu (la fiche, sur Discord) ou le plus récent des fertiles d'un
/// groupe (le choix du partenaire, et le site qui choisit deux groupes comme la v1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Breeding {
    Individual(i64),
    Group(Choice),
}

/// Un parent résolu : ce que lit la règle, comment le revendiquer, et le refus s'il ne peut plus.
struct Claim {
    parent: Parent,
    shiny: Option<bool>,
    id: Option<i64>,
    gone: String,
}

async fn resolve(
    conn: &mut Conn,
    families: &[Family],
    generation: u8,
    user: i64,
    who: Breeding,
) -> Result<Claim, UseCaseError> {
    Ok(match who {
        Breeding::Individual(pokemon) => {
            let (found, species) = first_parent(conn, families, user, pokemon).await?;
            Claim {
                parent: parent_of(&found, species),
                shiny: None,
                id: Some(found.id),
                gone: rules::sterile(pokemon),
            }
        }
        Breeding::Group(group) => {
            let species = species::available(group.species, generation)
                .ok_or_else(|| UseCaseError::refused(rules::NO_PARTNER))?;
            Claim {
                parent: Parent {
                    species,
                    sex: group.sex,
                },
                shiny: Some(group.shiny),
                id: None,
                gone: rules::no_fertile(&display_name(species, false, group.sex, None)),
            }
        }
    })
}

/// Revendique `claim` (il devient stérile) : `(id, shiny)`, ou son refus.
async fn claim(conn: &mut Conn, user: i64, claim: &Claim) -> Result<(i64, bool), UseCaseError> {
    store::claim_parent(
        conn,
        user,
        Breeder {
            species: i64::from(claim.parent.species.id),
            shiny: claim.shiny,
            // Un individu se désigne par son numéro, quel que soit son sexe.
            sex: if claim.id.is_some() {
                None
            } else {
                claim.parent.sex.map(Sex::code)
            },
            id: claim.id,
        },
    )
    .await?
    .ok_or_else(|| UseCaseError::refused(claim.gone.clone()))
}

/// Fait pondre le parent `pokemon` de `user` avec le plus récent des fertiles du groupe `choice`.
pub async fn lay(
    app: &App,
    user: i64,
    pokemon: i64,
    choice: Choice,
) -> Result<EggView, UseCaseError> {
    lay_pair(
        app,
        user,
        Breeding::Individual(pokemon),
        Breeding::Group(choice),
    )
    .await
}

/// Fait pondre `first` avec `second`. Les refus d'abord (famille, sexes, œuf en cours, quota du
/// jour), puis les deux parents deviennent stériles et l'œuf naît, dans une transaction.
pub async fn lay_pair(
    app: &App,
    user: i64,
    first: Breeding,
    second: Breeding,
) -> Result<EggView, UseCaseError> {
    guard(app)?;
    let config = app.game_config();
    let generation = super::generation(app);
    let families = rules::families(generation);
    let now = app.clock.now();
    let now_ms = now.as_millisecond();

    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    let first = resolve(&mut tx, &families, generation, user, first).await?;
    let second = resolve(&mut tx, &families, generation, user, second).await?;
    let (species, other) = (first.parent.species, second.parent.species);
    let egg =
        rules::describe(&families, first.parent, second.parent).map_err(UseCaseError::refused)?;
    if store::incubating(&mut tx, user).await?.is_some() {
        return Err(UseCaseError::refused(rules::ALREADY));
    }
    let laid =
        store::laid_since(&mut tx, user, clock::paris_midnight(now).as_millisecond()).await?;
    let per_day = rules::per_day(&config.pokemon);
    if laid >= i64::from(per_day) {
        return Err(UseCaseError::refused(rules::per_day_reached(
            u32::try_from(laid).unwrap_or(u32::MAX),
            per_day,
            clock::next_paris_midnight(now).as_second(),
        )));
    }
    let (first_id, first_shiny) = claim(&mut tx, user, &first).await?;
    let (second_id, second_shiny) = claim(&mut tx, user, &second).await?;
    let (father, mother) = if egg.first_is_father {
        ((first_id, species), (second_id, other))
    } else {
        ((second_id, other), (first_id, species))
    };
    let id = store::insert(
        &mut tx,
        NewEgg {
            user,
            species: i64::from(egg.baby.id),
            father: father.0,
            mother: mother.0,
            father_species: i64::from(father.1.id),
            mother_species: i64::from(mother.1.id),
            shiny_parents: i64::from(first_shiny) + i64::from(second_shiny),
            hatch_messages: i64::from(rules::hatch_messages(&config.pokemon)),
            laid_at: now_ms,
            hatch_at: rules::hatch_at(&config.pokemon, now_ms),
        },
    )
    .await?;
    let view = match store::incubating(&mut tx, user).await? {
        Some(egg) => egg_view(&mut tx, app, egg).await?,
        None => None,
    };
    // Relu avant le commit : un œuf illisible annule la ponte plutôt que de stériliser les parents
    // d'un œuf qu'on ne verrait pas.
    let Some(view) = view else {
        return Err(UseCaseError::refused(rules::FAILED));
    };
    tx.commit().await.map_err(DbError::from)?;
    tracing::info!(
        user,
        egg = id,
        baby = egg.baby.name,
        father = father.1.name,
        mother = mother.1.name,
        "egg laid"
    );
    Ok(view)
}

mod hatch;
pub use hatch::{Hatched, announce, hatch, hatch_due, on_message, run};

#[cfg(test)]
mod tests;
