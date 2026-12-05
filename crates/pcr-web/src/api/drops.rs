//! `POST /api/drops/:dropId/claim` : ramasser un objet au sol, la même course que le bouton du
//! salon (dont le message se met à jour après le commit).

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use pcr_app::{error::UseCaseError, pokemon::drops};
use pcr_core::pokemon::{drop as rules, items};
use serde_json::{Value, json};

use super::throw::positive_id;
use crate::{
    Site,
    error::{ApiError, site_text},
    guard::Write,
};

pub async fn claim(
    State(site): State<Site>,
    Path(drop): Path<String>,
    write: Write<Value>,
) -> Result<Json<Value>, ApiError> {
    let drop = positive_id(Some(&Value::String(drop)))
        .ok_or_else(|| ApiError::bad_request("Objet invalide."))?;
    match drops::claim(&site.app, write.member.id, drop).await {
        Ok(picked) => Ok(Json(json!({
            "item": {
                "key": picked.key,
                "label": picked.label,
                "emoji": picked.emoji,
                "image": items::image_url(picked.sprite.as_deref()),
            },
            "sold": picked.notice,
        }))),
        // Le capteur est refusé pour de bon (403) ; la course perdue est un conflit (409).
        Err(UseCaseError::Refused(refusal)) if refusal.text() == rules::CAPTOR => Err(
            ApiError::new(StatusCode::FORBIDDEN, site_text(rules::CAPTOR)),
        ),
        Err(error) => Err(error.into()),
    }
}
