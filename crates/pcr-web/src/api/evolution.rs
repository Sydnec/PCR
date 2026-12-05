//! `GET /api/species/:speciesId/evolution?targetId=&helper=` : ce qu'une évolution coûterait, sans
//! rien faire. `helpers` liste les objets qui peuvent y servir, joints aussi au refus d'une espèce
//! qui n'évolue qu'avec l'un d'eux, pour que l'écran le propose.

use std::collections::HashMap;

use axum::{
    Json,
    extract::{Path, Query, State},
};
use pcr_app::pokemon::{self as game, evolution as evolve};
use pcr_core::pokemon::{evolution, items, species};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::{Site, auth::Member, error::ApiError};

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
