//! Ce qu'un côté du brouillon peut contenir, pour ses menus : les espèces et les objets que le
//! dresseur a de trop (tout le Pokédex et le catalogue ouverts quand personne n'est désigné), et les
//! individus qu'il peut donner.

use pcr_core::pokemon::{
    items, lineage,
    species::{self, search_key},
    trades::{
        Creature,
        draft::{self as rules, Choice, Which},
    },
};
use pcr_db::{
    DbError,
    pokemon::{duplicates as owned, items as inventory, trades as offers},
};

use super::{creature_of, load};
use crate::{App, error::UseCaseError, pokemon::duplicates::counts};

/// Un résultat de recherche : son libellé et sa valeur (numéro d'espèce, clé d'objet).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub label: String,
    pub value: String,
}

/// Les espèces qu'un côté peut contenir : ce que le dresseur a en trop (jamais le dernier ni un
/// verrouillé), ou tout le Pokédex ouvert quand personne n'est désigné.
pub async fn find_species(
    app: &App,
    user: i64,
    id: i64,
    which: Which,
    needle: &str,
) -> Result<Vec<Found>, UseCaseError> {
    let now_ms = app.clock.now().as_millisecond();
    let owner = {
        let mut conn = app.db.reader().acquire().await.map_err(DbError::from)?;
        load(&mut conn, user, id, now_ms)
            .await?
            .parties(which)
            .owner
    };
    Ok(species_of(app, owner, needle).await?)
}

/// Les espèces que `owner` peut céder (personne : tout le Pokédex ouvert), sans brouillon : les
/// options de `/echange` se remplissent avant qu'il existe.
pub async fn species_of(
    app: &App,
    owner: Option<i64>,
    needle: &str,
) -> Result<Vec<Found>, DbError> {
    let config = app.game_config();
    let generation = super::super::super::generation(app);
    let needle = search_key(needle);
    let Some(owner) = owner else {
        return Ok(species::search(&needle, generation)
            .map(|species| Found {
                label: species.name.to_owned(),
                value: species.id.to_string(),
            })
            .collect());
    };
    let mut conn = app.db.reader().acquire().await?;
    let rows = owned::of_user(&mut conn, owner).await?;
    Ok(counts(&rows)
        .into_iter()
        .filter_map(|(id, count)| {
            let species = species::available(id, generation)?;
            let evolved = lineage::trade_evolution_target(species, generation, &config.pokemon);
            // Le filtre porte sur le libellé : taper « mackogneur » remonte le Machopeur qui y mène.
            let label = rules::species_choice(species, count.spare, evolved);
            (count.spare >= 1 && search_key(&label).contains(&needle)).then(|| Found {
                label,
                value: species.id.to_string(),
            })
        })
        .collect())
}

/// Les objets qu'un côté peut contenir, à `quantity` chacun : ceux du dresseur qui s'échangent, ou
/// tout le catalogue ouvert quand personne n'est désigné.
pub async fn find_items(
    app: &App,
    user: i64,
    id: i64,
    which: Which,
    needle: &str,
    quantity: i64,
) -> Result<Vec<Found>, UseCaseError> {
    let now_ms = app.clock.now().as_millisecond();
    let owner = {
        let mut conn = app.db.reader().acquire().await.map_err(DbError::from)?;
        load(&mut conn, user, id, now_ms)
            .await?
            .parties(which)
            .owner
    };
    Ok(items_of(app, owner, needle, quantity).await?)
}

/// Les objets que `owner` peut céder, à `quantity` chacun (personne : tout le catalogue ouvert),
/// sans brouillon.
pub async fn items_of(
    app: &App,
    owner: Option<i64>,
    needle: &str,
    quantity: i64,
) -> Result<Vec<Found>, DbError> {
    let config = app.game_config();
    let generation = super::super::super::generation(app);
    let needle = search_key(needle);
    let matches = |label: &str| search_key(label).contains(&needle);
    let Some(owner) = owner else {
        return Ok(items::all(&config.pokemon)
            .filter(|item| {
                item.is_tradable()
                    && item.open_in(&config.pokemon, generation)
                    && matches(item.label)
            })
            .map(|item| Found {
                label: rules::item_choice(item.label, quantity, None),
                value: item.key.to_owned(),
            })
            .collect());
    };
    let mut conn = app.db.reader().acquire().await?;
    Ok(inventory::inventory(&mut conn, owner)
        .await?
        .into_iter()
        .filter_map(|(key, held)| {
            let item = items::get(&config.pokemon, &key)?;
            (item.is_tradable() && matches(item.label)).then(|| Found {
                label: rules::item_choice(item.label, quantity, Some(held)),
                value: item.key.to_owned(),
            })
        })
        .collect())
}

/// Les individus de l'espèce qu'on donne, libres de partir, les plus récents d'abord.
pub async fn individuals(app: &App, user: i64, id: i64) -> Result<Vec<Creature>, UseCaseError> {
    const MENU: i64 = 24;
    let now_ms = app.clock.now().as_millisecond();
    let mut conn = app.db.reader().acquire().await.map_err(DbError::from)?;
    let draft = load(&mut conn, user, id, now_ms).await?;
    let Some(Choice::Pokemon { species, .. }) = draft.give else {
        return Ok(Vec::new());
    };
    let rows = offers::candidates(&mut conn, user, i64::from(species), MENU).await?;
    Ok(rows.iter().filter_map(creature_of).collect())
}

/// Les Pokémon de `species` que `user` peut céder ou revendre (ni verrouillés ni le dernier), les plus
/// récents d'abord, avec leur identifiant : les options `mon_individu` et `individu` des commandes.
pub async fn free_individuals(
    app: &App,
    user: i64,
    species: u16,
    limit: i64,
) -> Result<Vec<Creature>, DbError> {
    let mut conn = app.db.reader().acquire().await?;
    let rows = offers::candidates(&mut conn, user, i64::from(species), limit).await?;
    Ok(rows.iter().filter_map(creature_of).collect())
}
