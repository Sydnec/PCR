//! La vitrine d'un dresseur, la ranger depuis le site, et la page Dresseurs.

use std::collections::HashMap;

use axum::{
    Json,
    extract::{Path, State},
};
use pcr_app::pokemon::{dex, pc::Boxed, showcase};
use serde_json::{Value, json};

use super::{
    collection::{individual_json, target},
    pc::{integer, strict_integer},
    throw::positive_id,
};
use crate::{Site, auth::Member, error::ApiError, guard::Write, trainers};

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

/// `POST /api/me/showcase` : exposer un Pokémon (`shown`, à la place `place` s'il y en a une) ou le
/// retirer, comme `/pk vitrine`. Rend la vitrine telle que la base la voit ensuite.
pub async fn change(
    State(site): State<Site>,
    write: Write<Value>,
) -> Result<Json<Value>, ApiError> {
    let body = &write.body;
    let id = positive_id(body.get("pokemonId"))
        .ok_or_else(|| ApiError::bad_request("pokemonId invalide."))?;
    let shown = body
        .get("shown")
        .and_then(Value::as_bool)
        .ok_or_else(|| ApiError::bad_request("shown : true ou false."))?;
    let place = match body.get("place") {
        None => None,
        value => Some(
            integer(value)
                .and_then(|place| usize::try_from(place).ok())
                .filter(|place| *place >= 1)
                .ok_or_else(|| ApiError::bad_request("place : un entier à partir de 1."))?,
        ),
    };
    let user = write.member.id;
    if shown {
        showcase::expose(&site.app, user, id, place).await?;
    } else {
        showcase::withdraw(&site.app, user, id).await?;
    }
    Ok(Json(showcase_json(&site, user, user).await?))
}

/// `POST /api/me/showcase/order` : les identifiants dans l'ordre voulu ; seuls les Pokémon encore
/// exposés bougent.
pub async fn order(State(site): State<Site>, write: Write<Value>) -> Result<Json<Value>, ApiError> {
    let invalid = || ApiError::bad_request("order : la liste des Pokémon exposés, dans l'ordre.");
    let slots = pcr_core::pokemon::showcase::slots(&site.app.game_config().pokemon);
    let list = write
        .body
        .get("order")
        .and_then(Value::as_array)
        .filter(|list| !list.is_empty() && list.len() <= slots)
        .ok_or_else(invalid)?;
    let ids = list
        .iter()
        .map(|id| strict_integer(Some(id)).filter(|id| *id > 0))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(invalid)?;
    let user = write.member.id;
    showcase::order(&site.app, user, &ids).await?;
    Ok(Json(showcase_json(&site, user, user).await?))
}
