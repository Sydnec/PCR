//! La comparaison côté cas d'usage : deux collections face à face, avec qui échanger, à qui manque
//! une espèce. Des lectures seules ; les boîtes se lisent groupées, une fois pour tous les dresseurs.

use std::collections::BTreeMap;

use pcr_core::pokemon::{
    compare::{self as rules, Match, Needer, Partner, Profile},
    duplicates::{Duplicate, Edges},
    species::Species,
};
use pcr_db::{
    DbError,
    pokemon::duplicates::{self as store, Row},
};

use super::duplicates::counts;
use crate::App;

/// Les profils de chaque dresseur lu.
fn profiles(app: &App, rows: Vec<Row>, keep: bool) -> BTreeMap<i64, Profile> {
    let config = app.game_config();
    let generation = super::generation(app);
    let mut by_user: BTreeMap<i64, Vec<Row>> = BTreeMap::new();
    for row in rows {
        by_user.entry(row.user).or_default().push(row);
    }
    // Les tarifs des lignées, calculés une fois pour tous.
    let mut edges = Edges::default();
    by_user
        .into_iter()
        .map(|(user, rows)| {
            let profile = rules::profile(
                &config.pokemon,
                generation,
                &counts(&rows),
                keep,
                &mut edges,
            );
            (user, profile)
        })
        .collect()
}

/// Ce que `user` et `partner` peuvent s'échanger.
pub async fn matches(app: &App, user: i64, partner: i64, keep: bool) -> Result<Match, DbError> {
    // Se comparer à soi n'a pas de sens, et lirait deux fois la même boîte.
    if user == partner {
        return Ok(Match::default());
    }
    let rows = {
        let mut conn = app.db.reader().acquire().await?;
        let mut rows = store::of_user(&mut conn, user).await?;
        rows.extend(store::of_user(&mut conn, partner).await?);
        rows
    };
    let profiles = profiles(app, rows, keep);
    let empty = Profile {
        owned: std::collections::BTreeSet::new(),
        offers: Vec::new(),
    };
    Ok(rules::compare(
        profiles.get(&user).unwrap_or(&empty),
        profiles.get(&partner).unwrap_or(&empty),
    ))
}

/// Avec qui `user` peut échanger ; `offers` dit combien d'espèces il peut offrir : à zéro, la liste
/// vide ne tient pas aux autres, c'est lui qui n'a rien à donner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Partners {
    pub list: Vec<Partner>,
    pub offers: usize,
}

pub async fn partners(app: &App, user: i64, keep: bool) -> Result<Partners, DbError> {
    let rows = {
        let mut conn = app.db.reader().acquire().await?;
        store::all(&mut conn).await?
    };
    let mut profiles = profiles(app, rows, keep);
    let Some(mine) = profiles.remove(&user) else {
        return Ok(Partners {
            list: Vec::new(),
            offers: 0,
        });
    };
    Ok(Partners {
        list: rules::partners(&mine, profiles.iter().map(|(user, p)| (*user, p))),
        offers: mine.offers.len(),
    })
}

/// À qui manque `species`, et ce que `user` peut en donner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Needers {
    pub offer: Option<Duplicate>,
    pub list: Vec<Needer>,
}

pub async fn needers(
    app: &App,
    user: i64,
    species: &'static Species,
    keep: bool,
) -> Result<Needers, DbError> {
    let rows = {
        let mut conn = app.db.reader().acquire().await?;
        store::all(&mut conn).await?
    };
    let mut profiles = profiles(app, rows, keep);
    let mine = profiles.remove(&user).unwrap_or(Profile {
        owned: std::collections::BTreeSet::new(),
        offers: Vec::new(),
    });
    let offer = mine
        .offers
        .iter()
        .find(|entry| entry.species == species.id)
        .copied();
    let list = rules::needers(
        &mine,
        offer.as_ref(),
        species.id,
        profiles.iter().map(|(user, p)| (*user, p)),
    );
    Ok(Needers { offer, list })
}

#[cfg(test)]
mod tests;
