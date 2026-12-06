//! La garde des écritures : un formulaire d'un autre site ne peut produire ni un corps JSON ni la
//! bonne origine, et une boucle ou un script bute sur la limite par minute.
//!
//! `Write<T>` vérifie, dans l'ordre de la v1 : la session et l'accès (`Member`), l'en-tête `Origin`
//! s'il est présent, le type `application/json`, la limite d'écritures du dresseur, puis le corps
//! (16 Ko au plus, un objet JSON).

use std::{
    collections::{HashMap, VecDeque},
    sync::Mutex,
};

use axum::{
    body::{Body, to_bytes},
    extract::{FromRequest, FromRequestParts, Request},
    http::{StatusCode, header},
};
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::{Site, auth::Member, error::ApiError};

const MAX_BODY_BYTES: usize = 16 * 1024;
const MINUTE_MS: i64 = 60_000;

/// Les écritures récentes de chaque dresseur, en mémoire : un garde-fou, pas un état de jeu, et le
/// perdre au redémarrage ne coûte rien.
#[derive(Debug, Default)]
pub struct Writes {
    recent: Mutex<HashMap<i64, VecDeque<i64>>>,
}

impl Writes {
    /// Compte une écriture de `user`, si la limite le permet.
    pub fn allow(&self, user: i64, limit: u32, now_ms: i64) -> bool {
        let mut recent = self
            .recent
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        recent.retain(|_, times| {
            times.retain(|at| now_ms - at < MINUTE_MS);
            !times.is_empty()
        });
        let times = recent.entry(user).or_default();
        if times.len() >= usize::try_from(limit.max(1)).unwrap_or(usize::MAX) {
            return false;
        }
        times.push_back(now_ms);
        true
    }
}

/// Une écriture admise : le dresseur et son corps.
#[derive(Debug)]
pub struct Write<T> {
    pub member: Member,
    pub body: T,
}

impl<T: DeserializeOwned> FromRequest<Site> for Write<T> {
    type Rejection = ApiError;

    async fn from_request(request: Request, site: &Site) -> Result<Self, ApiError> {
        let (mut parts, body) = request.into_parts();
        let member =
            <Member as FromRequestParts<Site>>::from_request_parts(&mut parts, site).await?;
        if let Some(origin) = parts.headers.get(header::ORIGIN)
            && origin.to_str().ok() != Some(site.origin())
        {
            return Err(ApiError::new(StatusCode::FORBIDDEN, "Origine refusée."));
        }
        let json = parts
            .headers
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.starts_with("application/json"));
        if !json {
            return Err(ApiError::new(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "Le corps doit être en JSON.",
            ));
        }
        let limit = site.app.game_config().web.writes_per_minute;
        if !site.writes.allow(member.id, limit, site.app.clock.now_ms()) {
            return Err(ApiError::new(
                StatusCode::TOO_MANY_REQUESTS,
                "Trop d'actions, réessaie dans une minute.",
            ));
        }
        let body = read(body).await?;
        let body =
            serde_json::from_value(body).map_err(|_| ApiError::bad_request("Requête invalide."))?;
        Ok(Self { member, body })
    }
}

async fn read(body: Body) -> Result<Value, ApiError> {
    let bytes = to_bytes(body, MAX_BODY_BYTES)
        .await
        .map_err(|_| ApiError::new(StatusCode::PAYLOAD_TOO_LARGE, "Requête trop volumineuse."))?;
    if bytes.is_empty() {
        return Ok(Value::Object(serde_json::Map::new()));
    }
    let value: Value =
        serde_json::from_slice(&bytes).map_err(|_| ApiError::bad_request("JSON invalide."))?;
    if value.is_object() {
        Ok(value)
    } else {
        Err(ApiError::bad_request("Le corps doit être un objet JSON."))
    }
}
