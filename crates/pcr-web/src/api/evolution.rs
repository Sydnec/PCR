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
    /// L'individu de la fiche : dit si son évolution est gratuite (reçu en échange) et si Métamorph
    /// peut combler les sacrifices qui lui manquent.
    #[serde(rename = "pokemonId")]
    pokemon_id: Option<String>,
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
    let owned: Option<HashMap<&str, i64>> = match &member {
        Some(member) => evolve::usable_helpers(&site.app, member.id)
            .await
            .inspect_err(|error| tracing::warn!(?error, "reading evolution helpers failed"))
            .ok()
            .map(|rows| rows.into_iter().collect()),
        None => None,
    };
    let chosen = wanted
        .target_id
        // Illisible, comme `NaN` en v1 : aucun choix.
        .and_then(|raw| raw.parse::<u16>().ok());
    let helper = wanted.helper.filter(|key| !key.is_empty());
    // Une lecture ratée remonte : sans l'individu, on annoncerait un prix à une évolution gratuite.
    // Il a pu évoluer depuis Discord entre-temps : le coût affiché reste alors celui de l'espèce.
    let view = match member
        .as_ref()
        .zip(wanted.pokemon_id.and_then(|raw| raw.parse::<i64>().ok()))
    {
        Some((member, id)) => Some(evolve::view(&site.app, member.id, id).await?)
            .filter(|view| view.species.id == species.id),
        None => None,
    };
    let plan = evolution::plan(
        pokemon,
        generation,
        species,
        chosen,
        helper.as_deref(),
        view.as_ref().is_some_and(|view| view.traded),
    );
    let helpers: Vec<Value> = evolution::helpers(pokemon, generation, species)
        .iter()
        .filter_map(|item| {
            let helper = evolution::helper(pokemon, item.key, species).ok()?;
            if plan.as_ref().is_ok_and(|plan| !plan.admits(&helper)) {
                return None;
            }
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
    let plan = plan.map_err(|blocked| {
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
        "traded": plan.traded,
        "helper": plan.helper.map(|helper| json!({ "key": helper.key, "quantity": helper.quantity })),
        "helpers": helpers,
        "ditto": match (view, helper) {
            (Some(view), None) => ditto_way(pokemon, &view, &plan),
            _ => Value::Null,
        },
    })))
}

/// Métamorph en renfort pour l'individu de `view`, comme la fiche de Discord le propose : seulement
/// quand ses exemplaires ne suffisent pas.
fn ditto_way(
    config: &pcr_core::config::Pokemon,
    view: &evolve::View,
    plan: &evolution::Plan,
) -> Value {
    let (Some(ditto), Some(fill)) = (
        species::ditto(view.generation),
        evolution::ditto_fill(config, plan, &view.stock),
    ) else {
        return Value::Null;
    };
    let stock = view.stock;
    json!({
        "key": Helper::Ditto.code(),
        "speciesId": ditto.id,
        "dittos": fill.dittos,
        "held": stock.dittos,
        "text": evolution::ditto_line(
            view.species.name,
            fill.dittos,
            &evolution::shiny_note(fill.dittos, stock.ditto_free_normal),
            fill.missing,
            fill.real,
            &evolution::shiny_note(fill.real, stock.sacrificeable_normal),
            stock.dittos,
        ),
    })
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
        // La rencontre de la mue (Munja) : le site l'affiche en tête de la page Capture.
        "shed": evolved.shed.as_ref().map(|touch| json!({
            "spawnId": touch.spawn.id,
            "speciesId": touch.species.id,
        })),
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
