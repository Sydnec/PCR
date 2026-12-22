//! `GET /api/me/quests` : les quêtes du jour et de la semaine, comme le bouton Quêtes du Centre ;
//! `POST` réclame toutes les récompenses qui attendent et rend le panneau relu.

use axum::{Json, extract::State};
use pcr_app::{
    App,
    error::UseCaseError,
    pokemon::quests::{self, Board, View},
};
use pcr_core::{config::Pokemon, pokemon::quests as rules};
use serde_json::{Value, json};

use crate::{Site, auth::Member, error::ApiError, guard::Write};

pub async fn view(State(site): State<Site>, member: Member) -> Result<Json<Value>, ApiError> {
    Ok(Json(read(&site, member.id).await?))
}

pub async fn claim(State(site): State<Site>, write: Write<Value>) -> Result<Json<Value>, ApiError> {
    let user = write.member.id;
    let claimed = quests::claim(&site.app, user).await?;
    let mut body = read(&site, user).await?;
    body["message"] = json!(claimed.text());
    Ok(Json(body))
}

/// Quêtes coupées : `open: false`, le site n'a rien à montrer.
async fn read(site: &Site, user: i64) -> Result<Value, ApiError> {
    match quests::view(&site.app, user, &mut App::rng()).await {
        Ok(view) => Ok(body(&site.app.game_config().pokemon, &view)),
        Err(UseCaseError::Refused(_)) => {
            Ok(json!({ "open": false, "claimable": 0, "boards": [], "late": [] }))
        }
        Err(UseCaseError::Db(error)) => Err(error.into()),
    }
}

fn body(config: &Pokemon, view: &View) -> Value {
    let boards = |boards: &[Board]| -> Vec<Value> {
        boards
            .iter()
            .map(|board| board_json(config, board))
            .collect()
    };
    json!({
        "open": true,
        "claimable": view.claimable(),
        "boards": boards(&view.current),
        "late": boards(&view.late),
    })
}

fn board_json(config: &Pokemon, board: &Board) -> Value {
    let quests: Vec<Value> = board
        .entries
        .iter()
        .map(|entry| {
            json!({
                "text": rules::text(&entry.quest),
                "progress": entry.progress,
                "target": entry.quest.target,
                "reward": rules::reward_text(config, &entry.quest.reward),
                "done": entry.done(),
                "claimed": entry.claimed,
            })
        })
        .collect();
    json!({
        "scope": board.scope().key(),
        "title": board.scope().title(),
        "endsAt": board.ends_at().as_millisecond(),
        "quests": quests,
    })
}
