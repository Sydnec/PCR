//! `GET /api/me/lottery` : le tirage du jour reste-t-il à faire ; `POST` le joue, comme le bouton
//! Loterie du Centre. Le site reçoit l'issue rédigée comme sur Discord et l'heure du prochain tirage,
//! qu'il affiche lui-même (la mention `<t:…:R>` n'a de sens que sur Discord).

use axum::{Json, extract::State};
use pcr_app::{App, pokemon::lottery};
use pcr_core::pokemon::lottery as rules;
use serde_json::{Value, json};

use crate::{Site, auth::Member, error::ApiError, guard::Write};

pub async fn status(State(site): State<Site>, member: Member) -> Result<Json<Value>, ApiError> {
    let pending = lottery::pending(&site.app, member.id).await?;
    let config = site.app.game_config();
    Ok(Json(json!({
        "open": config.pokemon.enabled && config.pokemon.lottery.enabled,
        "pending": pending,
        "nextAt": rules::next_draw(site.app.clock.now()).as_millisecond(),
    })))
}

pub async fn play(State(site): State<Site>, write: Write<Value>) -> Result<Json<Value>, ApiError> {
    let drawn = lottery::play(&site.app, write.member.id, &mut App::rng()).await?;
    Ok(Json(json!({
        "status": drawn.outcome.status(),
        "message": drawn.outcome.text(),
        "nextAt": drawn.next_at.as_millisecond(),
    })))
}
