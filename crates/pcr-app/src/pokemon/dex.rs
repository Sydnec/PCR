//! Le Pokédex d'un dresseur, filtré et page par page, le classement des dresseurs et les lettres de
//! Zarbi : ce que lisent `/pokedex`, son panneau et le clic droit › Pokédex.
//!
//! Le Pokédex est celui des générations ouvertes : refermer une génération cache ses espèces sans
//! les retirer des collections, et elles ne comptent plus dans la progression ni au classement.

use pcr_core::pokemon::{
    dex::{Catalog, Filters, Key, Owned, Page, unown_closed},
    species::{self, Form, Species},
    weights::{Draw, Obtention},
};
use pcr_db::{DbError, pokemon::collection};

use crate::{App, error::UseCaseError};

/// La longueur du classement, celle de la v1.
pub const LEADERBOARD_SIZE: i64 = 10;

/// Une espèce de la page, et ce que le dresseur en possède.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    pub species: &'static Species,
    pub owned: Owned,
    /// 🔒, 🥚.
    pub obtention: Obtention,
}

/// Une page du Pokédex d'un dresseur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dex {
    pub user: i64,
    /// Ce que proposent les menus.
    pub catalog: Catalog,
    pub filters: Filters,
    /// Les espèces du Pokédex ouvert.
    pub total: usize,
    /// Celles que le dresseur possède, shiny ou non.
    pub species: usize,
    /// Celles dont il a un shiny.
    pub shinies: usize,
    /// Ses Pokémon, tous exemplaires comptés.
    pub captures: i64,
    /// Les espèces qui passent les filtres, et combien il en possède.
    pub matching: usize,
    pub owned_here: usize,
    pub page: Page,
    pub entries: Vec<Entry>,
    /// Zarbi est jouable : ses lettres se suivent.
    pub unown: bool,
}

/// Ce que le clic change aux filtres du `custom_id`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change<'a> {
    Keep,
    /// Une bascule passe à la valeur suivante.
    Toggle(Key),
    /// Un menu pose sa valeur ; `None` ou une valeur inconnue retire le filtre.
    Set(Key, Option<&'a str>),
}

/// La page demandée : le dresseur affiché, les filtres encodés, la page, et ce que change le clic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request<'a> {
    pub user: i64,
    pub filters: &'a str,
    pub page: usize,
    pub change: Change<'a>,
}

/// La page du Pokédex. Un filtre changé ramène à la première page ; une page trop loin revient
/// dans les bornes.
pub async fn view(app: &App, request: Request<'_>) -> Result<Dex, DbError> {
    let config = app.game_config();
    let generation = super::generation(app);
    let draw = Draw::new(&config.pokemon, generation);
    let catalog = Catalog::new(&draw);
    let filters = Filters::decode(request.filters, &catalog);
    let (filters, page) = match request.change {
        Change::Keep => (filters, request.page),
        Change::Toggle(key) => (filters.toggle(key, &catalog), 0),
        Change::Set(key, value) => (filters.set(key, value, &catalog), 0),
    };

    let open: Vec<&'static Species> = species::all(generation).collect();
    let ids: Vec<i64> = open.iter().map(|species| i64::from(species.id)).collect();
    let mut conn = app.db.reader().acquire().await?;
    let rows = collection::owned(&mut conn, request.user, &ids).await?;
    drop(conn);
    let owned_of = |id: u16| {
        rows.binary_search_by_key(&i64::from(id), |(species, _)| *species)
            .map(|index| {
                let owned = rows[index].1;
                Owned {
                    normal: owned.normal,
                    shiny: owned.shiny,
                }
            })
            .unwrap_or_default()
    };

    let matching: Vec<Entry> = open
        .iter()
        .map(|species| Entry {
            species,
            owned: owned_of(species.id),
            obtention: draw.obtention(species),
        })
        .filter(|entry| filters.matches(entry.species, &draw, entry.owned))
        .collect();
    let page = Page::of(matching.len(), page, config.pokemon.pokedex.page_size);
    Ok(Dex {
        user: request.user,
        total: open.len(),
        species: rows
            .iter()
            .filter(|(_, owned)| owned.normal + owned.shiny > 0)
            .count(),
        shinies: rows.iter().filter(|(_, owned)| owned.shiny > 0).count(),
        captures: rows
            .iter()
            .map(|(_, owned)| owned.normal + owned.shiny)
            .sum(),
        matching: matching.len(),
        owned_here: matching.iter().filter(|entry| entry.owned.any()).count(),
        entries: matching[page.start..page.end].to_vec(),
        page,
        unown: species::unown().is_some_and(|unown| unown.is_available(generation)),
        catalog,
        filters,
    })
}

/// Le classement des dresseurs, sur le Pokédex ouvert.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ranking {
    /// Les espèces du Pokédex ouvert.
    pub total: usize,
    pub rows: Vec<collection::Ranked>,
}

pub async fn leaderboard(app: &App) -> Result<Ranking, DbError> {
    ranking(app, LEADERBOARD_SIZE).await
}

/// Tous les dresseurs qui ont un Pokémon du Pokédex ouvert, dans l'ordre du classement : la page
/// Dresseurs du site.
pub async fn trainers(app: &App) -> Result<Ranking, DbError> {
    // -1 : aucune limite pour SQLite.
    ranking(app, -1).await
}

async fn ranking(app: &App, limit: i64) -> Result<Ranking, DbError> {
    let ids: Vec<i64> = species::all(super::generation(app))
        .map(|species| i64::from(species.id))
        .collect();
    let mut conn = app.db.reader().acquire().await?;
    let rows = collection::leaderboard(&mut conn, &ids, limit).await?;
    Ok(Ranking {
        total: ids.len(),
        rows,
    })
}

/// Une lettre de Zarbi, et combien le dresseur en a (shiny compris) ; zéro : elle lui manque.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Letter {
    pub form: &'static Form,
    pub total: i64,
    pub shiny: i64,
}

/// Les lettres de Zarbi d'un dresseur, sur les formes de la génération ouverte, dans l'ordre de
/// l'alphabet. Zarbi n'a qu'une entrée de Pokédex : c'est ici qu'on suit l'alphabet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Letters {
    pub species: &'static Species,
    pub letters: Vec<Letter>,
}

pub async fn letters(app: &App, user: i64) -> Result<Letters, UseCaseError> {
    let generation = super::generation(app);
    let unown = species::unown();
    let Some(species) = unown.filter(|species| species.is_available(generation)) else {
        return Err(UseCaseError::refused(unown_closed(unown)));
    };
    let mut conn = app.db.reader().acquire().await.map_err(DbError::from)?;
    let counts = collection::form_counts(&mut conn, user, i64::from(species.id)).await?;
    let letters = species
        .forms_in(generation)
        .map(|form| {
            let count = counts.iter().find(|count| count.form == form.key);
            Letter {
                form,
                total: count.map_or(0, |count| count.total),
                shiny: count.map_or(0, |count| count.shiny),
            }
        })
        .collect();
    Ok(Letters { species, letters })
}

pub use pcr_db::pokemon::collection::DexEntry;

/// Le Pokédex de `user` tel que le site le lit : chaque espèce possédée, normale et shiny à part.
pub async fn entries(app: &App, user: i64) -> Result<Vec<DexEntry>, DbError> {
    let mut conn = app.db.reader().acquire().await?;
    collection::entries(&mut conn, user).await
}

#[cfg(test)]
mod tests;
