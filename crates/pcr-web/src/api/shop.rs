//! `GET /api/shop` : la boutique de balls spéciales, la même lecture que sur Discord.

use axum::{Json, extract::State};
use pcr_app::pokemon::shop;
use pcr_core::pokemon::items;
use serde_json::{Value, json};

use crate::{Site, auth::Member, error::ApiError};

pub async fn view(State(site): State<Site>, member: Member) -> Result<Json<Value>, ApiError> {
    let view = shop::view(&site.app, member.id).await?;
    Ok(Json(json!({
        "balance": view.balance,
        "limit": view.limit,
        "dailyLimit": view.daily_limit,
        "resetsAt": view.resets_at.as_millisecond(),
        "balls": view
            .balls
            .iter()
            .map(|ball| json!({
                "key": ball.key,
                "label": ball.label,
                "emoji": ball.emoji,
                "sprite": ball.sprite,
                "price": ball.price,
                "effect": ball.effect,
                "held": ball.held,
                "boughtToday": ball.bought_today,
                "image": items::image_url(Some(&ball.sprite)),
            }))
            .collect::<Vec<_>>(),
    })))
}
