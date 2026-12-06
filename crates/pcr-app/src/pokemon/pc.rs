//! La boîte d'un dresseur, page par page, la fiche d'un de ses Pokémon, son verrou et son surnom :
//! ce que lit et change Mon aventure (`/pokemon`). Une boîte se regarde chez n'importe qui ; seul son
//! propriétaire verrouille ou renomme, et le verrou comme le surnom ne visent que sa boîte à lui.

use pcr_core::pokemon::{
    dex::Page,
    pc as rules,
    species::{self, Species},
};
use pcr_db::{DbError, pokemon::pc as boxes};

use crate::{App, error::UseCaseError};

pub mod layout;

pub use pcr_db::pokemon::pc::Individual;

/// Une page de la boîte d'un dresseur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoxPage {
    pub user: i64,
    /// L'espèce qui filtre la boîte.
    pub species: Option<&'static Species>,
    /// Les Pokémon de la boîte (de l'espèce, si elle filtre).
    pub total: i64,
    pub page: Page,
    pub individuals: Vec<Individual>,
}

/// La page `page` de la boîte de `user`, les plus récents d'abord ; une page trop loin revient dans
/// les bornes (la boîte a pu se vider entre deux clics).
pub async fn view(
    app: &App,
    user: i64,
    species: Option<&'static Species>,
    page: usize,
) -> Result<BoxPage, DbError> {
    let size = app.game_config().pokemon.box_.page_size;
    let filter = species.map(|species| i64::from(species.id));
    let mut conn = app.db.reader().acquire().await?;
    let total = boxes::count(&mut conn, user, filter).await?;
    let page = Page::of(usize::try_from(total).unwrap_or(0), page, size);
    let offset = i64::try_from(page.start).unwrap_or(i64::MAX);
    let limit = i64::try_from(page.end - page.start).unwrap_or(0);
    let individuals = boxes::page(&mut conn, user, filter, offset, limit).await?;
    Ok(BoxPage {
        user,
        species,
        total,
        page,
        individuals,
    })
}

/// L'espèce saisie pour filtrer une boîte (son numéro ou son nom entier) ; vide : toutes.
pub fn filter(app: &App, query: &str) -> Result<Option<&'static Species>, UseCaseError> {
    if query.trim().is_empty() {
        return Ok(None);
    }
    species::find(query, super::generation(app))
        .map(Some)
        .ok_or_else(|| UseCaseError::refused(pcr_core::pokemon::dex::UNKNOWN_SPECIES))
}

/// Le Pokémon `id` de la boîte de `user`.
pub async fn individual(app: &App, user: i64, id: i64) -> Result<Individual, UseCaseError> {
    let mut conn = app.db.reader().acquire().await.map_err(DbError::from)?;
    boxes::get(&mut conn, id)
        .await?
        .filter(|found| found.user == user)
        .ok_or_else(|| UseCaseError::refused(rules::not_in_box(id)))
}

/// `/pk verrou` : le Pokémon verrouillé ou déverrouillé, tel qu'il est maintenant.
pub async fn toggle_lock(app: &App, user: i64, id: i64) -> Result<Individual, UseCaseError> {
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    if boxes::toggle_lock(&mut tx, user, id).await?.is_none() {
        return Err(UseCaseError::refused(rules::lock_gone(id)));
    }
    let found = boxes::get(&mut tx, id).await?;
    tx.commit().await.map_err(DbError::from)?;
    found.ok_or_else(|| UseCaseError::refused(rules::lock_gone(id)))
}

/// Ce que le surnom a changé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Renamed {
    pub individual: Individual,
    /// Le surnom d'avant, pour pouvoir le remettre.
    pub before: Option<String>,
    /// La limite qui a rogné la saisie.
    pub cut_at: Option<u32>,
}

/// `/pk renommer` : donne à un Pokémon de `user` le surnom saisi (nettoyé comme sur le site), ou le
/// lui retire si la saisie est vide.
pub async fn rename(app: &App, user: i64, id: i64, input: &str) -> Result<Renamed, UseCaseError> {
    let max = app.game_config().pokemon.pc.nickname_length;
    let nickname = rules::clean_nickname(input, max);
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    let before = boxes::get(&mut tx, id)
        .await?
        .filter(|found| found.user == user)
        .ok_or_else(|| UseCaseError::refused(rules::rename_refused(id)))?;
    if !boxes::set_nickname(&mut tx, user, id, nickname.value.as_deref()).await? {
        return Err(UseCaseError::refused(rules::rename_refused(id)));
    }
    tx.commit().await.map_err(DbError::from)?;
    Ok(Renamed {
        before: before.nickname.clone(),
        individual: Individual {
            nickname: nickname.value,
            ..before
        },
        cut_at: nickname.cut.then_some(max),
    })
}

pub use pcr_db::pokemon::pc::Boxed;

/// Tous les Pokémon de `user`, pour le site : il filtre et pagine lui-même, comme la v1.
pub async fn all(app: &App, user: i64) -> Result<Vec<Boxed>, DbError> {
    let mut conn = app.db.reader().acquire().await?;
    boxes::all(&mut conn, user).await
}

#[cfg(test)]
mod tests;
