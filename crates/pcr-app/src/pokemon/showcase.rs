//! La vitrine d'un dresseur (`/pk vitrine` en v1) : la lire, y exposer un Pokémon, le changer de
//! place, l'en retirer, et la montrer dans un salon (un envoi par dresseur toutes les
//! `shareCooldownMinutes`). Chaque changement tient dans une transaction, relue avant le commit :
//! la réponse montre la vitrine telle que la base la voit. Discord et le site partagent tout cela.

use pcr_core::pokemon::{pc as boxes_rules, showcase as rules, species};
use pcr_db::{
    DbError,
    pokemon::{pc as boxes, showcase as db},
};

use super::images;
use crate::{App, error::UseCaseError, outbox::Web};

pub use pcr_db::pokemon::pc::Individual;

/// La vitrine d'un dresseur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Showcase {
    pub user: i64,
    pub slots: usize,
    /// Ses Pokémon exposés, dans l'ordre.
    pub pokemon: Vec<Individual>,
}

fn slots(app: &App) -> usize {
    rules::slots(&app.game_config().pokemon)
}

fn limit(slots: usize) -> i64 {
    i64::try_from(slots).unwrap_or(i64::MAX)
}

async fn read(conn: &mut pcr_db::Conn, user: i64, slots: usize) -> Result<Showcase, DbError> {
    Ok(Showcase {
        user,
        slots,
        pokemon: db::list(conn, user, limit(slots)).await?,
    })
}

/// La vitrine de `user`.
pub async fn view(app: &App, user: i64) -> Result<Showcase, DbError> {
    let mut conn = app.db.reader().acquire().await?;
    read(&mut conn, user, slots(app)).await
}

/// Combien chaque dresseur expose (au plus les places de la vitrine).
pub async fn counts(app: &App) -> Result<Vec<(i64, i64)>, DbError> {
    let mut conn = app.db.reader().acquire().await?;
    db::counts(&mut conn, limit(slots(app))).await
}

/// Ce qu'un changement a fait, avec la vitrine d'après.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changed {
    pub individual: Individual,
    pub showcase: Showcase,
}

/// Expose un Pokémon de `user` au bout de sa vitrine, ou à la place `place` (1 = la première).
pub async fn expose(
    app: &App,
    user: i64,
    id: i64,
    place: Option<usize>,
) -> Result<Changed, UseCaseError> {
    let slots = slots(app);
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    if !db::add(&mut tx, user, id, limit(slots)).await? {
        return Err(UseCaseError::refused(
            match db::refused(&mut tx, user, id).await? {
                db::Refused::NotMine => rules::not_in_box(id),
                db::Refused::Already => rules::already(id),
                db::Refused::Full(shown) => {
                    rules::full(usize::try_from(shown).unwrap_or(usize::MAX), slots)
                }
            },
        ));
    }
    if let Some(place) = place {
        reorder(&mut tx, user, id, place, slots).await?;
    }
    finish(tx, user, id, slots).await
}

/// Change de place un Pokémon exposé (1 = la première), les autres se décalant.
pub async fn place(app: &App, user: i64, id: i64, place: usize) -> Result<Changed, UseCaseError> {
    let slots = slots(app);
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    if !reorder(&mut tx, user, id, place, slots).await? {
        return Err(UseCaseError::refused(rules::not_shown(id)));
    }
    finish(tx, user, id, slots).await
}

/// Retire un Pokémon de la vitrine.
pub async fn withdraw(app: &App, user: i64, id: i64) -> Result<Changed, UseCaseError> {
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    if !db::remove(&mut tx, user, id).await? {
        return Err(UseCaseError::refused(rules::not_shown(id)));
    }
    finish(tx, user, id, slots(app)).await
}

/// Range la vitrine dans l'ordre `ids` (le glisser-déposer du site) : seuls les Pokémon encore
/// exposés bougent, un ordre venu d'une page périmée n'expose rien. Rend la vitrine d'après.
pub async fn order(app: &App, user: i64, ids: &[i64]) -> Result<Showcase, DbError> {
    let slots = slots(app);
    // Dédoublonné d'abord, comme en v1 : un doublon décalerait les places des suivants.
    let mut seen = std::collections::HashSet::new();
    let ids: Vec<i64> = ids.iter().copied().filter(|id| seen.insert(*id)).collect();
    let mut tx = app.db.writer().begin().await?;
    db::order(&mut tx, user, &ids).await?;
    let showcase = read(&mut tx, user, slots).await?;
    tx.commit().await?;
    Ok(showcase)
}

/// Le bouton de la fiche : expose un Pokémon qui ne l'est pas, retire celui qui l'est.
pub async fn toggle(app: &App, user: i64, id: i64) -> Result<Changed, UseCaseError> {
    let shown = super::pc::individual(app, user, id).await?.showcase;
    if shown {
        withdraw(app, user, id).await
    } else {
        expose(app, user, id, None).await
    }
}

/// Range la vitrine pour mettre `id` à la place `place` ; `false` : il n'y est pas.
async fn reorder(
    tx: &mut pcr_db::Conn,
    user: i64,
    id: i64,
    place: usize,
    slots: usize,
) -> Result<bool, DbError> {
    let shown: Vec<i64> = db::list(tx, user, limit(slots))
        .await?
        .iter()
        .map(|found| found.id)
        .collect();
    let Some(order) = rules::moved(&shown, id, place) else {
        return Ok(false);
    };
    db::order(tx, user, &order).await?;
    Ok(true)
}

async fn finish(
    mut tx: pcr_db::Transaction,
    user: i64,
    id: i64,
    slots: usize,
) -> Result<Changed, UseCaseError> {
    let individual = boxes::get(&mut tx, id)
        .await?
        .filter(|found| found.user == user)
        .ok_or_else(|| UseCaseError::refused(boxes_rules::not_in_box(id)))?;
    let showcase = read(&mut tx, user, slots).await?;
    tx.commit().await.map_err(DbError::from)?;
    Ok(Changed {
        individual,
        showcase,
    })
}

/// Un envoi revendiqué : la vitrine relue au moment d'envoyer (celle d'aujourd'hui, pas celle de
/// l'écran) et l'heure revendiquée, pour la rendre si l'envoi échoue à coup sûr.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Share {
    pub showcase: Showcase,
    pub shared_at: i64,
}

/// Revendique l'envoi de sa vitrine dans un salon.
pub async fn claim_share(app: &App, user: i64) -> Result<Share, UseCaseError> {
    let config = app.game_config();
    let slots = rules::slots(&config.pokemon);
    let now_ms = app.clock.now().as_millisecond();
    let cooldown = rules::share_cooldown_ms(&config.pokemon);
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    let showcase = read(&mut tx, user, slots).await?;
    if showcase.pokemon.is_empty() {
        return Err(UseCaseError::refused(rules::SHARE_EMPTY));
    }
    if let Err(last) = db::claim_share(&mut tx, user, now_ms, cooldown).await? {
        return Err(UseCaseError::refused(rules::share_cooldown(
            rules::share_retry_at(&config.pokemon, last),
        )));
    }
    tx.commit().await.map_err(DbError::from)?;
    Ok(Share {
        showcase,
        shared_at: now_ms,
    })
}

/// Rend un envoi qui n'a pas pu partir : le dresseur peut réessayer tout de suite.
pub async fn release_share(app: &App, user: i64, shared_at: i64) -> Result<(), DbError> {
    let mut conn = app.db.writer().acquire().await?;
    db::release_share(&mut conn, user, shared_at).await
}

/// Les Pokémon d'une vitrine dont l'espèce se connaît, dans l'ordre : la liste et l'image gardent
/// ainsi le même ordre.
pub fn known(showcase: &Showcase) -> Vec<(&Individual, &'static species::Species)> {
    showcase
        .pokemon
        .iter()
        .filter_map(|found| {
            let species = u16::try_from(found.species).ok().and_then(species::get)?;
            Some((found, species))
        })
        .collect()
}

/// L'image de la vitrine, ou `None` (vide, ou aucune illustration lisible).
pub async fn image(app: &App, web: &dyn Web, showcase: &Showcase) -> Option<Vec<u8>> {
    let urls: Vec<String> = known(showcase)
        .into_iter()
        .map(|(found, species)| species.sprite_url(found.shiny, found.form.as_deref()))
        .collect();
    images::showcase(app, web, &urls).await
}

#[cfg(test)]
mod tests;
