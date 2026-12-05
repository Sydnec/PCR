//! La boutique de balls spéciales : `GET /api/shop`, la même lecture que sur Discord, et
//! `POST /api/shop/buy`, le même achat.

use axum::{Json, extract::State};
use pcr_app::{error::UseCaseError, pokemon::shop};
use pcr_core::pokemon::items;
use serde_json::{Map, Value, json};

use super::pc::strict_integer;
use crate::{
    Site,
    auth::Member,
    error::{ApiError, site_text},
    guard::Write,
};

pub async fn view(State(site): State<Site>, member: Member) -> Result<Json<Value>, ApiError> {
    Ok(Json(Value::Object(view_json(&site, member.id).await?)))
}

/// `POST /api/shop/buy` : un refus n'est pas une erreur, il revient avec la boutique relue
/// (`ok: false` et son `message`), comme en v1. L'achat tient dans une transaction : il n'est
/// jamais partiel, d'où `partial` toujours faux.
pub async fn buy(State(site): State<Site>, write: Write<Value>) -> Result<Json<Value>, ApiError> {
    let Some(ball) = write.body.get("ball").and_then(Value::as_str) else {
        return Err(ApiError::bad_request("ball manquante."));
    };
    let quantity = match write.body.get("quantity") {
        None | Some(Value::Null) => Some(1),
        value => strict_integer(value).filter(|quantity| *quantity >= 1),
    }
    .ok_or_else(|| ApiError::bad_request("quantity invalide."))?;
    let user = write.member.id;
    let (ok, bought, cost, message) = match shop::buy(&site.app, user, ball, quantity).await {
        Ok(bought) => (true, bought.quantity, bought.cost, None),
        Err(UseCaseError::Refused(refusal)) => {
            (false, 0, 0, Some(site_text(refusal.text()).to_owned()))
        }
        Err(UseCaseError::Db(error)) => return Err(error.into()),
    };
    let mut body = Map::from_iter([
        ("ok".to_owned(), json!(ok)),
        ("partial".to_owned(), json!(false)),
        ("bought".to_owned(), json!(bought)),
        ("cost".to_owned(), json!(cost)),
        ("message".to_owned(), json!(message)),
    ]);
    body.extend(view_json(&site, user).await?);
    Ok(Json(Value::Object(body)))
}

async fn view_json(site: &Site, user: i64) -> Result<Map<String, Value>, ApiError> {
    let view = shop::view(&site.app, user).await?;
    let balls: Vec<Value> = view
        .balls
        .iter()
        .map(|ball| {
            json!({
                "key": ball.key,
                "label": ball.label,
                "emoji": ball.emoji,
                "sprite": ball.sprite,
                "price": ball.price,
                "effect": ball.effect,
                "held": ball.held,
                "boughtToday": ball.bought_today,
                "image": items::image_url(Some(&ball.sprite)),
            })
        })
        .collect();
    Ok(Map::from_iter([
        ("balance".to_owned(), json!(view.balance)),
        ("limit".to_owned(), json!(view.limit)),
        ("dailyLimit".to_owned(), json!(view.daily_limit)),
        (
            "resetsAt".to_owned(),
            json!(view.resets_at.as_millisecond()),
        ),
        ("balls".to_owned(), Value::Array(balls)),
    ]))
}
