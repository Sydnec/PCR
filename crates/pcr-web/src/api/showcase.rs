//! La vitrine d'un dresseur et la page Dresseurs.

use std::collections::HashMap;

use axum::{
    Json,
    extract::{Path, State},
};
use pcr_app::pokemon::{dex, pc::Boxed, showcase};
use serde_json::{Value, json};

use super::collection::{individual_json, target};
use crate::{Site, auth::Member, error::ApiError, trainers};

/// La vitrine de `user` telle que le site la montre.
pub async fn showcase_json(site: &Site, viewer: i64, user: i64) -> Result<Value, ApiError> {
    let found = showcase::view(&site.app, user).await?;
    let cards = site.trainers.cards(site).await;
    Ok(json!({
        "trainer": trainers::json(cards.as_deref(), user),
        "mine": user == viewer,
        "slots": found.slots,
        // `last` à faux, comme la v1 : la vitrine ne lit pas le dernier de chaque espèce.
        "pokemon": found
            .pokemon
            .into_iter()
            .map(|individual| individual_json(&Boxed { individual, last: false, pc_pos: None }))
            .collect::<Vec<_>>(),
    }))
}

/// `GET /api/users/:userId/showcase`.
pub async fn view(
    State(site): State<Site>,
    member: Member,
    Path(user): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let user = target(&member, &user)?;
    Ok(Json(showcase_json(&site, member.id, user).await?))
}

/// `GET /api/trainers` : tous les dresseurs qui ont un Pokémon, dans l'ordre du classement. Un
/// membre parti du serveur n'y figure plus.
pub async fn trainers(State(site): State<Site>, _member: Member) -> Result<Json<Value>, ApiError> {
    let ranking = dex::trainers(&site.app).await?;
    let shown: HashMap<i64, i64> = showcase::counts(&site.app).await?.into_iter().collect();
    let cards = site.trainers.cards(&site).await;
    let trainers: Vec<Value> = ranking
        .rows
        .iter()
        .filter_map(|row| {
            let card = cards.as_deref()?.get(&row.user)?;
            Some(json!({
                "id": row.user.to_string(),
                "name": card.name,
                "avatar": card.avatar,
                "species": row.species,
                "shinies": row.shinies,
                "total": row.total,
                "showcase": shown.get(&row.user).copied().unwrap_or(0),
            }))
        })
        .collect();
    Ok(Json(
        json!({ "dexSize": ranking.total, "trainers": trainers }),
    ))
}
