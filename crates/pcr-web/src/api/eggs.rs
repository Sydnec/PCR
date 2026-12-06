//! `POST /api/me/eggs` : pondre depuis le site, avec deux parents désignés comme dans la v1 (un
//! individu, ou le plus récent des fertiles d'un groupe). Le même cas d'usage que la fiche.

use axum::{Json, extract::State};
use pcr_app::pokemon::eggs::{self, Breeding};
use pcr_core::pokemon::eggs::Choice;
use serde_json::{Value, json};

use super::{
    me::egg_json,
    sell::{Selector, resolve_own},
};
use crate::{Site, error::ApiError, guard::Write};

pub async fn lay(State(site): State<Site>, write: Write<Value>) -> Result<Json<Value>, ApiError> {
    let user = write.member.id;
    let (first, second) = tokio::try_join!(
        resolve_own(&site, user, write.body.get("parent1"), "parent1"),
        resolve_own(&site, user, write.body.get("parent2"), "parent2"),
    )?;
    let egg = eggs::lay_pair(&site.app, user, breeding(first), breeding(second)).await?;
    let config = site.app.game_config();
    Ok(Json(json!({ "egg": egg_json(&config.pokemon, &egg) })))
}

fn breeding(selector: Selector) -> Breeding {
    match selector {
        Selector::Individual(id) => Breeding::Individual(id),
        Selector::Group {
            species,
            shiny,
            sex,
        } => Breeding::Group(Choice {
            species,
            shiny,
            sex,
        }),
    }
}
