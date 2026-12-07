//! `POST /api/fishing/cast` : lancer sa ligne, par le même cas d'usage que le bouton de Discord. Un
//! refus (points, canne, touche déjà là) est une issue du jeu : `ok` le dit, `message` est rédigé.

use axum::{Json, extract::State};
use pcr_app::{App, error::UseCaseError, pokemon::fishing};
use pcr_core::pokemon::fishing as rules;
use serde_json::{Value, json};

use crate::{
    Site,
    error::{ApiError, site_text},
    guard::Write,
};

pub async fn cast(State(site): State<Site>, write: Write<Value>) -> Result<Json<Value>, ApiError> {
    let Some(rod) = write.body.get("rod").and_then(Value::as_str) else {
        return Err(ApiError::bad_request("rod manquante."));
    };
    let refused =
        |message: &str| json!({ "ok": false, "message": site_text(message), "price": null });
    Ok(Json(
        match fishing::cast(&site.app, write.member.id, rod, &mut App::rng()).await {
            Ok(fishing::Cast::Bitten { price, .. }) => {
                json!({ "ok": true, "message": null, "price": price })
            }
            // Une touche attendait déjà : la v1 le disait comme un refus.
            Ok(fishing::Cast::Waiting(touch)) if !touch.spawn.fished => {
                refused(&pcr_core::pokemon::shed::waiting(touch.species.name))
            }
            Ok(fishing::Cast::Waiting(_)) => refused(rules::ALREADY),
            Err(UseCaseError::Refused(refusal)) => refused(refusal.text()),
            Err(UseCaseError::Db(error)) => return Err(error.into()),
        },
    ))
}
