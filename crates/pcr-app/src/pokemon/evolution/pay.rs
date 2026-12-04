//! Qui paie une évolution, dans sa transaction : combien de sacrifices et de Métamorph, puis les
//! retraits, l'objet et les points. Un refus ici défait la transaction : rien n'a bougé.

use pcr_core::{
    config::Pokemon,
    pokemon::{
        evolution::{self as rules, Fill, Plan},
        items,
        species::{self, Sex, Species},
    },
};
use pcr_db::{
    Conn, DbError,
    points::{self, Overdraft, Source},
    pokemon::{
        evolution as evolutions, items as inventory,
        pc::{self as boxes, Group, Individual},
    },
};

use rand::{Rng, RngExt as _};

use super::{count, refused};
use crate::error::UseCaseError;

/// Combien d'exemplaires et de Métamorph sacrifier (`ditto_path` : Métamorph a été demandé), et
/// Métamorph s'il en faut.
pub(super) async fn size(
    tx: &mut Conn,
    config: &Pokemon,
    generation: u8,
    user: i64,
    individual: &Individual,
    plan: &Plan,
    ditto_path: bool,
) -> Result<(Fill, Option<&'static Species>), UseCaseError> {
    let expected = plan.species;
    let own = evolutions::stock(tx, user, individual.species).await?;
    if own.total < 2 {
        return Err(refused(&rules::gone(individual.id, expected.name)));
    }
    let sacrificeable = own.free - i64::from(!individual.locked);
    let fill = rules::fill(
        config,
        plan.sacrifices,
        count(own.total),
        count(sacrificeable),
    );
    if fill.missing > 0 && !ditto_path {
        return Err(refused(&rules::shortage(
            expected.name,
            plan.required,
            plan.sacrifices,
            Some((count(own.total), count(own.free))),
        )));
    }
    let ditto = if fill.dittos > 0 {
        Some(species::ditto(generation).ok_or_else(|| refused(rules::NO_DITTO))?)
    } else {
        None
    };
    Ok((fill, ditto))
}

/// La forme d'arrivée (tirée sur un embranchement), puis l'individu qui change d'espèce, sexe et
/// forme compris.
pub(super) async fn change(
    tx: &mut Conn,
    generation: u8,
    user: i64,
    individual: &Individual,
    plan: &Plan,
    rng: &mut (impl Rng + Send),
) -> Result<(&'static Species, Option<Sex>, Option<&'static str>), UseCaseError> {
    let target = match plan.target {
        Some(target) => target,
        None => plan.targets[rng.random_range(0..plan.targets.len())],
    };
    let old_sex = individual.sex.as_deref().and_then(Sex::from_code);
    let sex = target.sex_after_evolution(old_sex, rng);
    let form = target.form_after_evolution(individual.form.as_deref(), generation, rng);
    // L'individu change d'espèce avant les sacrifices : retirés ensuite de l'espèce de départ, ils
    // laissent toujours un exemplaire derrière lui (la règle de `take`).
    if !evolutions::transform(
        tx,
        user,
        individual.id,
        individual.species,
        i64::from(target.id),
        sex.map(Sex::code),
        form,
    )
    .await?
    {
        return Err(refused(&rules::gone(individual.id, plan.species.name)));
    }
    Ok((target, sex, form))
}

/// Les retraits, l'objet et les points. Rend les shiny sacrifiés et l'objet consommé.
#[allow(clippy::too_many_arguments)] // Les étapes d'une même transaction, déjà décidées.
pub(super) async fn pay(
    tx: &mut Conn,
    config: &Pokemon,
    user: i64,
    individual: &Individual,
    plan: &Plan,
    fill: Fill,
    ditto: Option<&'static Species>,
    now_ms: i64,
) -> Result<(u32, Option<(u32, &'static str)>), UseCaseError> {
    let expected = plan.species;
    let mut shinies = 0;
    if fill.real > 0 {
        let taken = sacrifice(tx, user, individual.species, fill.real).await?;
        let Some(taken) = taken else {
            let own = evolutions::stock(tx, user, individual.species).await?;
            return Err(refused(&rules::shortage(
                expected.name,
                plan.required,
                plan.sacrifices,
                Some((count(own.total + 1), count(own.free + 1))),
            )));
        };
        shinies += taken;
    }
    if let Some(ditto) = ditto {
        let ditto_id = i64::from(ditto.id);
        let Some(taken) = sacrifice(tx, user, ditto_id, fill.dittos).await? else {
            let owned = evolutions::stock(tx, user, ditto_id).await?;
            return Err(refused(&rules::ditto_shortage(
                fill.dittos,
                ditto.name,
                Some((count(owned.total), count(owned.free))),
            )));
        };
        shinies += taken;
    }
    let item = pay_item(tx, config, user, plan, now_ms).await?;
    if plan.points > 0
        && points::move_balance(
            tx,
            user,
            -i64::from(plan.points),
            Overdraft::Refused,
            Source::Evolution,
            now_ms,
        )
        .await?
        .is_none()
    {
        return Err(refused(&rules::too_poor(plan.points)));
    }
    Ok((shinies, item))
}

/// Retire `quantity` sacrifices de l'espèce, jamais un verrouillé ni le dernier, les moins précieux
/// d'abord (les normaux avant les shiny). Rend le nombre de shiny partis ; `None` : il n'y en a pas
/// assez.
async fn sacrifice(
    tx: &mut Conn,
    user: i64,
    species: i64,
    quantity: u32,
) -> Result<Option<u32>, DbError> {
    let group = Group {
        species,
        shiny: None,
        id: None,
        sex: None,
        fertile: None,
        with_locked: false,
    };
    let taken = boxes::take(tx, user, group, i64::from(quantity)).await?;
    if taken.is_empty() {
        return Ok(None);
    }
    Ok(Some(count(
        i64::try_from(taken.iter().filter(|taken| taken.shiny).count()).unwrap_or(0),
    )))
}

/// Consomme l'objet du plan, s'il y en a un. Il passe après les exemplaires : plus rare, mieux vaut
/// refuser avant d'y toucher (la transaction le rendrait de toute façon).
async fn pay_item(
    tx: &mut Conn,
    config: &pcr_core::config::Pokemon,
    user: i64,
    plan: &Plan,
    now_ms: i64,
) -> Result<Option<(u32, &'static str)>, UseCaseError> {
    let Some(helper) = plan.helper else {
        return Ok(None);
    };
    if !inventory::consume(
        tx,
        user,
        helper.key,
        i64::from(helper.quantity),
        "evolution",
        now_ms,
    )
    .await?
    {
        let item = items::get(config, helper.key);
        let (emoji, label) = item.map_or(("", helper.key), |item| (item.emoji, item.label));
        return Err(refused(&rules::missing_item(helper.quantity, emoji, label)));
    }
    Ok(Some((helper.quantity, helper.key)))
}
