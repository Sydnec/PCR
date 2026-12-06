//! Les doublons côté cas d'usage : ceux d'un dresseur, et les dresseurs qui ont une espèce en double,
//! avec ou sans la réserve d'évolution. Des lectures seules : la revente en lot passe par
//! `sell::group`, qui revérifie tout dans sa transaction.

use std::collections::BTreeMap;

use pcr_core::pokemon::{
    duplicates::{self as rules, Count, Duplicate, Edges, Holder, Lot, Owned},
    species::Species,
};
use pcr_db::{
    DbError,
    pokemon::duplicates::{self as store, Row},
};

use crate::App;

/// Les doublons d'un dresseur, et ce qu'il peut en revendre en lot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trainer {
    pub list: Vec<Duplicate>,
    pub lots: Vec<Lot>,
}

pub(crate) fn counts<'a>(rows: impl IntoIterator<Item = &'a Row>) -> BTreeMap<u16, Count> {
    rules::count_by_species(rows.into_iter().filter_map(|row| {
        Some((
            Owned {
                species: u16::try_from(row.species).ok()?,
                shiny: row.shiny,
                locked: row.locked,
            },
            row.count,
        ))
    }))
}

/// Les doublons de `user`, dans l'ordre du Pokédex ; `keep` : avec la réserve d'évolution.
pub async fn trainer(app: &App, user: i64, keep: bool) -> Result<Trainer, DbError> {
    let config = app.game_config();
    let generation = super::generation(app);
    let rows = {
        let mut conn = app.db.reader().acquire().await?;
        store::of_user(&mut conn, user).await?
    };
    let counts = counts(&rows);
    Ok(Trainer {
        list: rules::list(
            &config.pokemon,
            generation,
            &counts,
            keep,
            &mut Edges::default(),
        ),
        lots: rules::lots(&config.pokemon, &counts),
    })
}

/// Les dresseurs qui ont `species` en double, ceux qui peuvent en céder le plus d'abord. Avec la
/// réserve, ses descendants sont lus aussi : ce qu'il faut garder dépend des évolutions possédées.
pub async fn holders(
    app: &App,
    species: &'static Species,
    keep: bool,
) -> Result<Vec<Holder>, DbError> {
    let config = app.game_config();
    let generation = super::generation(app);
    let ids: Vec<i64> = if keep {
        rules::lineage_below(species, generation)
    } else {
        vec![species.id]
    }
    .into_iter()
    .map(i64::from)
    .collect();
    let rows = {
        let mut conn = app.db.reader().acquire().await?;
        store::of_species(&mut conn, &ids).await?
    };
    let mut by_user: BTreeMap<i64, Vec<Row>> = BTreeMap::new();
    for row in rows {
        by_user.entry(row.user).or_default().push(row);
    }
    // Les tarifs de la lignée, calculés une fois pour tous les dresseurs.
    let mut edges = Edges::default();
    let mut holders: Vec<Holder> = by_user
        .into_iter()
        .filter_map(|(user, rows)| {
            let counts = counts(&rows);
            rules::list(&config.pokemon, generation, &counts, keep, &mut edges)
                .into_iter()
                .find(|entry| entry.species == species.id)
                .map(|duplicate| Holder { user, duplicate })
        })
        .collect();
    rules::sort_holders(&mut holders);
    Ok(holders)
}

#[cfg(test)]
mod tests;
