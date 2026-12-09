//! L'évolution (`/pk evolution` en v1, fiche › Évoluer en v2) : ce que l'écran montre d'un individu,
//! puis l'évolution elle-même. L'individu change d'espèce, les sacrifices et les Métamorph partent,
//! l'objet est consommé, les points débités et le journal écrit dans **une** transaction : un refus
//! ou une panne en chemin rend tout à l'identique (la v1 compensait étape par étape).

use pcr_core::pokemon::{
    bag::DISABLED,
    evolution::{self as rules, Path, Stock},
    items, pc as pc_rules,
    species::{self, Sex, Species},
};
use pcr_db::{
    DbError,
    pokemon::{
        evolution::{self as evolutions, Evolution},
        items as inventory,
        pc::{self as boxes, Individual},
    },
    stats::{Counter, UserColumn},
};
use rand::Rng;

use super::{charms, fishing::Touch, starter};
use crate::{App, error::UseCaseError};

/// Ce que l'écran de l'évolution montre d'un individu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    pub individual: Individual,
    pub species: &'static Species,
    pub generation: u8,
    /// Reçu en échange : son évolution d'échange est gratuite.
    pub traded: bool,
    pub stock: Stock,
    /// Les objets d'évolution du sac en assez grand nombre pour servir ; `None` : sac illisible.
    pub usable: Option<Vec<&'static str>>,
}

fn count(value: i64) -> u32 {
    u32::try_from(value.max(0)).unwrap_or(u32::MAX)
}

fn refused(text: &str) -> UseCaseError {
    UseCaseError::refused(rules::refused(text))
}

/// Les objets d'évolution du sac assez nombreux pour servir (clé, nombre) : trois bonbons ou rien,
/// deux ne remplacent pas deux tiers d'un sacrifice. Le même tri pour l'écran et le site.
fn usable_in(
    config: &pcr_core::config::Pokemon,
    bag: &[(String, i64)],
) -> Vec<(&'static str, i64)> {
    bag.iter()
        .filter_map(|(key, held)| {
            let item = items::get(config, key)?;
            let quantity = item.item.evolution.as_ref()?.quantity;
            (*held >= i64::from(quantity)).then_some((item.key, *held))
        })
        .collect()
}

/// Les objets d'évolution dont `user` a assez pour s'en servir (clé, nombre).
pub async fn usable_helpers(app: &App, user: i64) -> Result<Vec<(&'static str, i64)>, DbError> {
    let mut conn = app.db.reader().acquire().await?;
    let bag = inventory::inventory(&mut conn, user).await?;
    Ok(usable_in(&app.game_config().pokemon, &bag))
}

/// L'individu `pokemon` de `user` et ce qu'il a pour payer son évolution.
pub async fn view(app: &App, user: i64, pokemon: i64) -> Result<View, UseCaseError> {
    let config = app.game_config();
    if !config.pokemon.enabled {
        return Err(UseCaseError::refused(DISABLED));
    }
    let generation = super::generation(app);
    let mut conn = app.db.reader().acquire().await.map_err(DbError::from)?;
    let individual = boxes::get(&mut conn, pokemon)
        .await?
        .filter(|found| found.user == user)
        .ok_or_else(|| UseCaseError::refused(pc_rules::not_in_box(pokemon)))?;
    let species = u16::try_from(individual.species)
        .ok()
        .and_then(species::get)
        .ok_or_else(|| UseCaseError::refused(pc_rules::not_in_box(pokemon)))?;
    let own = evolutions::stock(&mut conn, user, individual.species).await?;
    let ditto = match species::ditto(generation) {
        Some(ditto) => evolutions::stock(&mut conn, user, i64::from(ditto.id)).await?,
        None => evolutions::Stock::default(),
    };
    // Celui qui évolue ne se sacrifie pas : il sort des libres s'il en est un.
    let evolver_free = i64::from(!individual.locked);
    let evolver_free_normal = i64::from(!individual.locked && !individual.shiny);
    let stock = Stock {
        total: count(own.total),
        sacrificeable: count(own.free - evolver_free),
        sacrificeable_normal: count(own.free_normal - evolver_free_normal),
        dittos: count(ditto.total),
        ditto_free: count(ditto.free),
        ditto_free_normal: count(ditto.free_normal),
    };
    // Un sac illisible ne fait pas dire « tu n'en as pas » : l'écran omet ses objets.
    let usable = match inventory::inventory(&mut conn, user).await {
        Ok(bag) => Some(
            usable_in(&config.pokemon, &bag)
                .into_iter()
                .map(|(key, _)| key)
                .collect(),
        ),
        Err(error) => {
            tracing::warn!(?error, "reading the bag for an evolution failed");
            None
        }
    };
    Ok(View {
        traded: individual.origin == pc_rules::TRADED,
        individual,
        species,
        generation,
        stock,
        usable,
    })
}

/// L'évolution demandée depuis l'écran.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request<'a> {
    pub pokemon: i64,
    /// L'espèce que l'écran a montrée : un second clic sur un Pokémon qui vient d'évoluer est refusé.
    pub species: u16,
    /// La forme choisie (embranchement, Évolyte) ; `None` : celle du plan, ou le hasard.
    pub target: Option<u16>,
    pub path: Path<'a>,
    /// Un verrouillé a été confirmé.
    pub confirmed: bool,
}

/// Une évolution faite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evolved {
    pub id: i64,
    pub from: &'static Species,
    pub to: &'static Species,
    pub shiny: bool,
    pub sex: Option<Sex>,
    pub form: Option<&'static str>,
    pub sacrifices: u32,
    pub dittos: u32,
    /// Les shiny partis en sacrifice : ils ne se rattrapent pas, le message le dit.
    pub shinies: u32,
    /// L'objet consommé : quantité, clé.
    pub item: Option<(u32, &'static str)>,
    pub points: u32,
    pub starters: Vec<starter::Reward>,
    pub charms: Vec<u8>,
    /// La rencontre sortie de la mue (Munja), réservée à son dresseur.
    pub shed: Option<Box<Touch>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Evolved(Evolved),
    /// L'individu est verrouillé : la question à poser avant de recommencer, confirmé.
    Locked(String),
}

/// Fait évoluer l'individu de la demande. Il change d'espèce en restant lui-même : même numéro,
/// même ball, même fertilité, shiny s'il l'était, son sexe si la nouvelle espèce l'admet.
pub async fn evolve(
    app: &App,
    user: i64,
    request: Request<'_>,
    rng: &mut (impl Rng + Send),
) -> Result<Outcome, UseCaseError> {
    let config = app.game_config();
    if !config.pokemon.enabled {
        return Err(UseCaseError::refused(DISABLED));
    }
    let generation = super::generation(app);
    let now = app.clock.now();
    let now_ms = now.as_millisecond();
    let expected = species::get(request.species)
        .ok_or_else(|| UseCaseError::refused(pc_rules::not_in_box(request.pokemon)))?;
    let gone = || refused(&rules::gone(request.pokemon, expected.name));

    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    let individual = boxes::get(&mut tx, request.pokemon)
        .await?
        .filter(|found| found.user == user && found.species == i64::from(expected.id))
        .ok_or_else(gone)?;
    let ditto_path = request.path == Path::Ditto;
    let traded = individual.origin == pc_rules::TRADED;
    let plan = rules::plan(
        &config.pokemon,
        generation,
        expected,
        request.target,
        request.path.item(),
        traded,
    )
    .map_err(|blocked| refused(&blocked.text))?;
    if individual.locked && !request.confirmed {
        let name = expected.name;
        return Ok(Outcome::Locked(rules::locked(
            individual.id,
            name,
            individual.shiny,
        )));
    }
    // La place de la mue se vérifie avant de rien payer : un refus ne coûte rien.
    let shed = shed::check(&mut tx, &config.pokemon, generation, user, expected, now_ms).await?;
    let (fill, ditto) = pay::size(
        &mut tx,
        &config.pokemon,
        generation,
        user,
        &individual,
        &plan,
        ditto_path,
    )
    .await?;

    let (target, sex, form) =
        pay::change(&mut tx, generation, user, &individual, &plan, rng).await?;
    let (shinies, item) = pay::pay(
        &mut tx,
        &config.pokemon,
        user,
        &individual,
        &plan,
        fill,
        ditto,
        now_ms,
    )
    .await?;
    evolutions::record(
        &mut tx,
        Evolution {
            user,
            from: individual.species,
            to: i64::from(target.id),
            shiny: individual.shiny,
            duplicates: i64::from(fill.real),
            points: i64::from(plan.points),
            at: now_ms,
        },
    )
    .await?;
    let shed = shed::appear(&mut tx, &config.pokemon, shed, rng).await?;
    // Une espèce de plus au Pokédex : un palier de starter, puis un Charme Chroma, peuvent tomber.
    let starters = starter::check(&mut tx, &config, generation, user, now_ms, rng).await?;
    let charms = charms::check(&mut tx, &config, generation, user, now_ms).await?;
    tx.commit().await.map_err(DbError::from)?;

    record_stats(app, now, user, fill.real, plan.points);
    Ok(Outcome::Evolved(Evolved {
        id: individual.id,
        from: expected,
        to: target,
        shiny: individual.shiny,
        sex,
        form,
        sacrifices: fill.real,
        dittos: fill.dittos,
        shinies,
        item,
        points: plan.points,
        starters,
        charms,
        shed,
    }))
}

/// Les compteurs de l'année : une évolution, ses sacrifices, ses points.
fn record_stats(app: &App, now: jiff::Timestamp, user: i64, sacrifices: u32, points: u32) {
    for (column, delta) in [
        (UserColumn::Evolutions, 1),
        (UserColumn::DuplicatesSpent, sacrifices),
        (UserColumn::EvolutionPoints, points),
    ] {
        app.stats
            .add(now, Counter::PokemonUser { user, column }, i64::from(delta));
    }
}

pub mod command;
mod pay;
mod shed;
#[cfg(test)]
mod tests;
