//! `GET /api/species/:speciesId/evolution?targetId=&helper=` : ce qu'une évolution coûterait, sans
//! rien faire. `helpers` liste les objets qui peuvent y servir, joints aussi au refus d'une espèce
//! qui n'évolue qu'avec l'un d'eux, pour que l'écran le propose. `POST /api/me/evolve` la fait.

use std::collections::HashMap;

use axum::{
    Json,
    extract::{Path, Query, State},
};
use pcr_app::{
    App,
    pokemon::{self as game, charms, evolution as evolve, starter},
};
use pcr_core::pokemon::{
    evolution::{self, Path as Helper},
    items, species,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::{
    collection::form_json,
    sell::{Selector, resolve_own, species_id, truthy},
    throw::js_number,
};
use crate::{Site, auth::Member, error::ApiError, guard::Write};

#[derive(Debug, Deserialize)]
pub struct Wanted {
    #[serde(rename = "targetId")]
    target_id: Option<String>,
    helper: Option<String>,
}

pub async fn plan(
    State(site): State<Site>,
    member: Option<Member>,
    Path(id): Path<String>,
    Query(wanted): Query<Wanted>,
) -> Result<Json<Value>, ApiError> {
    let config = site.app.game_config();
    let pokemon = &config.pokemon;
    let generation = game::generation(&site.app);
    let species = id
        .parse::<u16>()
        .ok()
        .and_then(|id| species::available(id, generation))
        .ok_or_else(|| ApiError::refused("Espèce inconnue."))?;
    // Connecté, les objets dont le dresseur a assez pour s'en servir. Une lecture ratée omet
    // l'information plutôt que de dire « tu n'en as aucun ».
    let owned: Option<HashMap<&str, i64>> = match member {
        Some(member) => evolve::usable_helpers(&site.app, member.id)
            .await
            .inspect_err(|error| tracing::warn!(?error, "reading evolution helpers failed"))
            .ok()
            .map(|rows| rows.into_iter().collect()),
        None => None,
    };
    let helpers: Vec<Value> = evolution::helpers(pokemon, generation, species)
        .iter()
        .filter_map(|item| {
            let helper = evolution::helper(pokemon, item.key, species).ok()?;
            Some(json!({
                "key": item.key,
                "label": item.label,
                "image": items::image_url(item.sprite),
                "quantity": helper.quantity,
                "target": helper.target,
                "choose": helper.choose,
                "held": owned.as_ref().and_then(|owned| owned.get(item.key)),
                "usable": owned.as_ref().map(|owned| owned.contains_key(item.key)),
            }))
        })
        .collect();
    let chosen = wanted
        .target_id
        // Illisible, comme `NaN` en v1 : aucun choix.
        .and_then(|raw| raw.parse::<u16>().ok());
    let helper = wanted.helper.filter(|key| !key.is_empty());
    let plan = evolution::plan(
        pokemon,
        generation,
        species,
        chosen,
        helper.as_deref(),
        false,
    )
    .map_err(|blocked| {
        let mut error = ApiError::refused(blocked.text);
        if !blocked.needs.is_empty() {
            error.details = Map::from_iter([
                ("needs".to_owned(), json!(blocked.needs)),
                ("helpers".to_owned(), json!(helpers)),
            ]);
        }
        error
    })?;
    Ok(Json(json!({
        "targets": plan.targets.iter().map(|target| target.id).collect::<Vec<_>>(),
        "target": plan.target.map(|target| target.id),
        "branching": plan.branching,
        "sacrifices": plan.sacrifices,
        "required": plan.required,
        "points": plan.points,
        "helper": plan.helper.map(|helper| json!({ "key": helper.key, "quantity": helper.quantity })),
        "helpers": helpers,
    })))
}

/// `POST /api/me/evolve` : l'individu désigné évolue, comme le bouton de sa fiche. `speciesId` est
/// l'espèce attendue : un second envoi sur un Pokémon qui vient d'évoluer est refusé. Un verrouillé
/// demande `confirmLocked`, sinon 409 avec `locked`.
pub async fn run(State(site): State<Site>, write: Write<Value>) -> Result<Json<Value>, ApiError> {
    let user = write.member.id;
    let body = &write.body;
    let Selector::Individual(id) = resolve_own(&site, user, Some(body), "Pokémon").await? else {
        return Err(ApiError::bad_request(
            "Pokémon : seul un individu (pokemonId) évolue depuis le site.",
        ));
    };
    // Sans espèce attendue lisible, celle de l'individu tel qu'il est (le sélecteur de la v1).
    let expected = if let Some(expected) = species_id(body.get("speciesId")) {
        expected
    } else {
        let found = game::pc::individual(&site.app, user, id).await?;
        u16::try_from(found.species).unwrap_or_default()
    };
    let target = target_of(body.get("targetId"));
    let helper = match body.get("helper").and_then(Value::as_str) {
        Some(code) if !code.is_empty() => Helper::from_code(code),
        _ => Helper::Plain,
    };
    let request = evolve::Request {
        pokemon: id,
        species: expected,
        target,
        path: helper,
        confirmed: body.get("confirmLocked") == Some(&Value::Bool(true)),
    };
    let evolved = match evolve::evolve(&site.app, user, request, &mut App::rng()).await? {
        evolve::Outcome::Evolved(evolved) => evolved,
        evolve::Outcome::Locked(question) => {
            let mut error = ApiError::refused(question);
            error.details = Map::from_iter([("locked".to_owned(), json!(true))]);
            return Err(error);
        }
    };
    tracing::info!(
        user,
        pokemon = evolved.id,
        to = evolved.to.name,
        "web evolution"
    );
    // Les paliers de starter et les Charmes Chroma s'annoncent sur Discord, comme après le bouton.
    if let Some(outbox) = site.discord.outbox() {
        let app = site.app.clone();
        let (rewards, generations) = (evolved.starters.clone(), evolved.charms.clone());
        tokio::spawn(async move {
            starter::announce(&app, &*outbox, user, &rewards).await;
            charms::announce(&app, &*outbox, user, &generations).await;
        });
    }
    let helper = match evolved.item {
        Some((_, key)) => Some(key),
        None if evolved.dittos > 0 => Some(Helper::Ditto.code()),
        None => None,
    };
    Ok(Json(json!({
        "pokemon": {
            "id": evolved.id,
            "speciesId": evolved.to.id,
            "sex": evolved.sex.map(species::Sex::code),
            "shiny": evolved.shiny,
            "form": form_json(i64::from(evolved.to.id), evolved.form, evolved.shiny),
        },
        "sacrificesSpent": evolved.sacrifices,
        "dittosSpent": evolved.dittos,
        "shiniesSacrificed": evolved.shinies,
        "pointsSpent": evolved.points,
        "helper": helper,
    })))
}

/// `targetId` comme la v1 : faux ou illisible (`NaN`), aucun choix ; tout autre nombre est cherché
/// parmi les formes possibles, et refusé s'il n'en est pas une (rien n'est payé).
fn target_of(value: Option<&Value>) -> Option<u16> {
    if !truthy(value) {
        return None;
    }
    let n = js_number(value)?;
    if n.fract() == 0.0 && (0.0..=f64::from(u16::MAX)).contains(&n) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        return Some(n as u16);
    }
    // Aucune espèce ne porte le numéro 0 : la cible est refusée comme une forme impossible.
    Some(0)
}
