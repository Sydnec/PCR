//! La mue d'une évolution (Ningale → Ninjask, et Munja qui sort de la carapace) : la place se vérifie
//! avant de rien payer, la rencontre s'écrit dans la transaction de l'évolution. Tout ce qui fait la
//! rencontre se tire ici, une fois, comme pour une touche de pêche.

use pcr_core::{
    config::Pokemon,
    pokemon::{
        capture, items,
        rarity::rarity_of,
        shed as rules,
        species::{Sex, Species},
    },
};
use pcr_db::{
    Conn, DbError,
    pokemon::spawn::{self as spawns, NewTouch},
};
use rand::{Rng, RngExt as _};

use crate::{error::UseCaseError, pokemon::fishing::Touch};

/// La mue promise par `check`, à faire apparaître une fois l'évolution payée.
pub(super) struct Pending {
    species: &'static Species,
    user: i64,
    generation: u8,
    now_ms: i64,
}

/// L'espèce qui sortira de la mue de `from`, une fois vérifié que son dresseur n'a pas déjà une
/// rencontre réservée en cours (l'index unique n'en tient qu'une). Une touche échue est rangée.
pub(super) async fn check(
    conn: &mut Conn,
    config: &Pokemon,
    generation: u8,
    user: i64,
    from: &Species,
    now_ms: i64,
) -> Result<Option<Pending>, UseCaseError> {
    let Some(shed) = rules::of(config, from, generation) else {
        return Ok(None);
    };
    spawns::close_fled_touch(conn, user, now_ms).await?;
    if spawns::touch(conn, user, now_ms).await?.is_some() {
        return Err(UseCaseError::refused(rules::pending(from.name, shed.name)));
    }
    Ok(Some(Pending {
        species: shed,
        user,
        generation,
        now_ms,
    }))
}

/// La rencontre de la mue promise par `check`, réservée à son dresseur, gratuite et jamais pêchée
/// (pas de bonus d'Appât Ball). Rien sans mue.
pub(super) async fn appear(
    conn: &mut Conn,
    config: &Pokemon,
    pending: Option<Pending>,
    rng: &mut (impl Rng + ?Sized),
) -> Result<Option<Box<Touch>>, DbError> {
    let Some(Pending {
        species: shed,
        user,
        generation,
        now_ms,
    }) = pending
    else {
        return Ok(None);
    };
    let shiny = capture::roll_shiny(config, config.spawn.shiny_odds, rng.random());
    let held = items::roll_held_item(config, generation, rng).map(|item| item.key);
    let sex = shed.roll_sex(rng).map(Sex::code);
    let form = shed.roll_form(generation, rng);
    let id = spawns::insert_touch(
        conn,
        &NewTouch {
            species_id: i64::from(shed.id),
            is_shiny: shiny.shiny,
            charm_shiny: shiny.charm,
            catch_rate: i64::from(shed.catch_rate),
            rarity: rarity_of(shed, config).key(),
            held_item: held,
            sex,
            form,
            fisher: user,
            fished: false,
            cast_cost: None,
            spawned_at: now_ms,
            flees_at: rules::flees_at(config, now_ms),
        },
    )
    .await?;
    Ok(spawns::get(conn, id)
        .await?
        .and_then(Touch::read)
        .map(Box::new))
}

#[cfg(test)]
mod tests;
