//! La pêche côté cas d'usage : les cannes d'un dresseur et sa touche en cours (une lecture, pour
//! Discord et le site), et le lancer de ligne. Le lancer tient dans une transaction : la Canne de base
//! donnée si elle manque, la touche enfuie rangée, le débit et la touche, ou rien (la v1 débitait
//! puis remboursait). La capture d'une touche passe par `throw`, comme une apparition du salon.

use pcr_core::pokemon::{
    capture, fishing as rules, items,
    rarity::rarity_of,
    species::{self, Sex, Species},
};
use pcr_db::{
    DbError,
    points::{self, Overdraft, Source},
    pokemon::{
        items as inventory,
        spawn::{self as spawns, NewTouch, Spawn},
    },
};
use rand::{Rng, RngExt as _};

use crate::{App, error::UseCaseError};

/// Une canne, et si le dresseur l'a.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rod {
    pub key: &'static str,
    pub label: String,
    pub emoji: String,
    pub price: u32,
    pub owned: bool,
}

/// Un Pokémon au bout de la ligne, tel que l'annonce d'une apparition le montrerait.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Touch {
    pub spawn: Spawn,
    pub species: &'static Species,
}

impl Touch {
    pub(crate) fn read(spawn: Spawn) -> Option<Self> {
        let species = u16::try_from(spawn.species_id)
            .ok()
            .and_then(species::get)?;
        Some(Self { spawn, species })
    }

    pub fn sex(&self) -> Option<Sex> {
        self.spawn.sex.as_deref().and_then(Sex::from_code)
    }
}

/// Le panneau de pêche : vide tant que la pêche est fermée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    pub open: bool,
    pub rods: Vec<Rod>,
    pub touch: Option<Touch>,
}

/// Les cannes de `user` et sa touche en cours. Lecture seule : la Canne de base, qui lui revient de
/// droit, compte comme possédée et ne s'écrit qu'au premier lancer (la v1 l'écrivait à la première
/// lecture, que le site rejouait toutes les quelques secondes).
pub async fn view(app: &App, user: i64) -> Result<View, DbError> {
    let config = app.game_config();
    let config = &config.pokemon;
    if !rules::is_open(config, super::generation(app)) {
        return Ok(View {
            open: false,
            rods: Vec::new(),
            touch: None,
        });
    }
    let now_ms = app.clock.now().as_millisecond();
    let mut conn = app.db.reader().acquire().await?;
    let held = inventory::inventory(&mut conn, user).await?;
    let touch = spawns::touch(&mut conn, user, now_ms)
        .await?
        .and_then(Touch::read);
    let rods = rules::rods(config)
        .iter()
        .map(|rod| Rod {
            key: rod.key,
            label: rod.label.to_owned(),
            emoji: rod.emoji.to_owned(),
            price: rules::price(rod),
            owned: rules::is_base(rod)
                || held.iter().any(|(key, count)| key == rod.key && *count > 0),
        })
        .collect();
    Ok(View {
        open: true,
        rods,
        touch,
    })
}

impl View {
    /// La meilleure canne qu'on a : la plus chère, puisque les cannes vont de la moins chère à la
    /// plus chère et que c'est la table qui change de l'une à l'autre (`/pk pecher` sans canne).
    pub fn best_rod(&self) -> Option<&Rod> {
        self.rods.iter().rev().find(|rod| rod.owned)
    }
}

/// La touche en cours de `user`, s'il en a une.
pub async fn touch(app: &App, user: i64) -> Result<Option<Touch>, DbError> {
    let now_ms = app.clock.now().as_millisecond();
    let mut conn = app.db.reader().acquire().await?;
    Ok(spawns::touch(&mut conn, user, now_ms)
        .await?
        .and_then(Touch::read))
}

/// Ce qu'a donné un lancer de ligne.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cast {
    /// Ça mord : `price` points débités avec la canne `label`.
    Bitten {
        touch: Touch,
        price: u32,
        label: String,
    },
    /// Une touche attendait déjà : rien n'est débité, on la remet sous les yeux.
    Waiting(Touch),
}

/// Lance la ligne de `user` avec la canne `rod`. Un refus ne coûte rien et donne ses chiffres.
pub async fn cast(
    app: &App,
    user: i64,
    rod: &str,
    rng: &mut (impl Rng + Send),
) -> Result<Cast, UseCaseError> {
    let config = app.game_config();
    let config = &config.pokemon;
    let generation = super::generation(app);
    if !rules::is_open(config, generation) {
        return Err(UseCaseError::refused(rules::cast_closed(config)));
    }
    let rod = rules::rod(config, rod).ok_or_else(|| UseCaseError::refused(rules::UNKNOWN_ROD))?;
    let Some(pool) = rod.item.rod.as_ref().map(|rod| rod.pool.as_str()) else {
        return Err(UseCaseError::refused(rules::UNKNOWN_ROD));
    };
    let price = rules::price(&rod);
    let now_ms = app.clock.now().as_millisecond();

    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    // La Canne de base se donne une fois pour toutes : elle ne s'échange ni ne se revend, donc
    // personne ne la reçoit deux fois.
    if rules::is_base(&rod) {
        inventory::grant_once(&mut tx, user, rod.key, "peche", now_ms).await?;
    }
    if inventory::count(&mut tx, user, rod.key).await? < 1 {
        return Err(UseCaseError::refused(rules::not_owned(rod.label)));
    }
    spawns::close_fled_touch(&mut tx, user, now_ms).await?;
    if let Some(waiting) = spawns::touch(&mut tx, user, now_ms).await? {
        // Rien n'a changé que la Canne donnée : on la garde, elle était due.
        tx.commit().await.map_err(DbError::from)?;
        return Touch::read(waiting)
            .map(Cast::Waiting)
            .ok_or_else(|| UseCaseError::refused(rules::ALREADY));
    }
    let Some(species) = rules::pick_at(&rules::pool(pool, generation), rng.random()) else {
        return Err(UseCaseError::refused(rules::NOTHING_BITES));
    };
    if points::move_balance(
        &mut tx,
        user,
        -i64::from(price),
        Overdraft::Refused,
        Source::Fishing,
        now_ms,
    )
    .await?
    .is_none()
    {
        let balance = points::balance_in(&mut tx, user).await?;
        return Err(UseCaseError::refused(rules::too_expensive(
            rod.label, price, balance,
        )));
    }
    // Tout ce qui fait la rencontre se tire ici, une fois, comme pour une apparition du salon.
    let shiny = capture::roll_shiny(config, config.spawn.shiny_odds, rng.random());
    let held = items::roll_held_item(config, generation, rng).map(|item| item.key);
    let sex = species.roll_sex(rng).map(Sex::code);
    let form = species.roll_form(generation, rng);
    let id = spawns::insert_touch(
        &mut tx,
        &NewTouch {
            species_id: i64::from(species.id),
            is_shiny: shiny.shiny,
            charm_shiny: shiny.charm,
            // Le taux brut de l'espèce, figé : le plancher s'applique à la lecture.
            catch_rate: i64::from(species.catch_rate),
            rarity: rarity_of(species, config).key(),
            held_item: held,
            sex,
            form,
            fisher: user,
            fished: true,
            cast_cost: Some(i64::from(price)),
            spawned_at: now_ms,
            flees_at: rules::flees_at(config, now_ms),
        },
    )
    .await?;
    // Relue avant le commit : une touche illisible annule le lancer, plutôt que de débiter un
    // dresseur qui ne verrait jamais ce qui a mordu.
    let Some(touch) = spawns::get(&mut tx, id).await?.and_then(Touch::read) else {
        return Err(UseCaseError::refused(rules::FAILED));
    };
    tx.commit().await.map_err(DbError::from)?;
    tracing::info!(
        user,
        spawn = id,
        species = species.name,
        rod = rod.key,
        "fishing bite"
    );
    Ok(Cast::Bitten {
        touch,
        price,
        label: rod.label.to_owned(),
    })
}

#[cfg(test)]
mod tests;
