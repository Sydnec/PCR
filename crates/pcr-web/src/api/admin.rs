//! L'administration du site, pour l'administrateur seul : la configuration en arbre et sa
//! modification (le même chemin que `/admin config`), et la courbe des soldes.

use axum::{
    Json,
    extract::{Query, State},
};
use pcr_app::{config, points::history};
use pcr_core::config::{bounds::bounds, edit, render};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::throw::parse_int;
use crate::{Site, auth::Admin, error::ApiError, guard::Write};

const DAY_MS: i64 = 24 * 3600 * 1000;

/// Une branche (`children`) ou un réglage, comme le `configTree` de la v1.
fn tree(defaults: &Value, current: Option<&Value>, prefix: &str) -> Vec<Value> {
    let Some(defaults) = defaults.as_object() else {
        return Vec::new();
    };
    defaults
        .iter()
        .map(|(key, fallback)| {
            let path = if prefix.is_empty() {
                key.clone()
            } else {
                format!("{prefix}.{key}")
            };
            let value = current.and_then(Value::as_object).and_then(|c| c.get(key));
            if fallback.is_object() {
                return json!({ "key": key, "path": path, "children": tree(fallback, value, &path) });
            }
            let mut leaf = Map::from_iter([
                ("key".to_owned(), json!(key)),
                ("path".to_owned(), json!(path)),
                ("type".to_owned(), json!(render::type_name(fallback))),
                ("current".to_owned(), value.cloned().unwrap_or(Value::Null)),
                ("fallback".to_owned(), fallback.clone()),
                ("modified".to_owned(), json!(value != Some(fallback))),
            ]);
            if let Some(default) = fallback.as_f64() {
                let (min, max) = bounds(&path, default);
                for (name, bound) in [("min", min), ("max", max)] {
                    if let Some(bound) = bound {
                        leaf.insert(name.to_owned(), json!(bound));
                    }
                }
            }
            Value::Object(leaf)
        })
        .collect()
}

/// `{ ok, reason? }` : une surcharge écartée se dit en tête de page, comme `/admin config-voir`.
fn status(rejected: &[String]) -> Value {
    match render::rejected_alert(rejected) {
        Some(reason) => json!({ "ok": false, "reason": reason }),
        None => json!({ "ok": true }),
    }
}

/// `GET /api/admin/config`.
pub async fn view(State(site): State<Site>, _admin: Admin) -> Json<Value> {
    let snapshot = site.app.config.load();
    Json(json!({
        "status": status(&snapshot.rejected),
        "tree": tree(edit::defaults(), Some(&snapshot.tree), ""),
    }))
}

/// `POST /api/admin/config` : `value` est la saisie brute (une liste : séparée par des virgules),
/// avec les mêmes refus que `/admin config`.
/// La garde de l'administrateur passe avant le corps, comme en v1 : un autre membre reçoit 403 sans
/// entamer sa limite d'écritures.
pub async fn set(
    State(site): State<Site>,
    _admin: Admin,
    write: Write<Value>,
) -> Result<Json<Value>, ApiError> {
    let path = write.body.get("path").and_then(Value::as_str);
    let raw = match write.body.get("value") {
        Some(Value::String(text)) => Some(text.clone()),
        Some(Value::Number(n)) => Some(js_string(n)),
        Some(Value::Bool(b)) => Some(b.to_string()),
        _ => None,
    };
    let (Some(path), Some(raw)) = (path, raw) else {
        return Err(ApiError::bad_request("Réglage invalide."));
    };
    // `/admin config` exige une valeur ; vide, un nombre deviendrait 0.
    if raw.trim().is_empty() {
        return Err(ApiError::bad_request("Valeur vide."));
    }
    let by = u64::try_from(write.member.id).unwrap_or_default();
    match config::set(&site.app, path, &raw, by).await {
        Ok(change) => Ok(Json(json!({
            "path": change.path,
            "before": change.before,
            "after": change.after,
        }))),
        Err(config::SetError::Refused(refusal)) => Err(ApiError::refused(refusal.text())),
        Err(config::SetError::Db(error)) => Err(error.into()),
    }
}

#[derive(Debug, Deserialize)]
pub struct Period {
    days: Option<String>,
}

/// `GET /api/admin/points?days=` : la courbe des soldes de tous les dresseurs d'un coup, pour que
/// cocher et décocher sur la page se fasse sans nouvelle requête.
pub async fn points(
    State(site): State<Site>,
    _admin: Admin,
    Query(period): Query<Period>,
) -> Result<Json<Value>, ApiError> {
    // `intParam(days, null, { min: 1, max: 3650 })` de la v1.
    let days = period
        .days
        .as_deref()
        .and_then(parse_int)
        .map(|days| days.clamp(1, 3650));
    let since = days.map(|days| site.app.clock.now_ms() - days * DAY_MS);
    let found = history::read(&site.app, since).await?;
    let cards = site.trainers.cards(&site).await;
    Ok(Json(json!({
        "from": found.from,
        "to": found.to,
        "times": found.times,
        "trainers": found
            .series
            .iter()
            .map(|series| {
                // Un dresseur parti du serveur, ou Discord muet : son identifiant, comme en v1.
                let name = cards
                    .as_deref()
                    .and_then(|cards| cards.get(&series.user))
                    .map_or_else(|| series.user.to_string(), |card| card.name.clone());
                json!({
                    "id": series.user.to_string(),
                    "name": name,
                    "balance": series.balance,
                    "values": series.values,
                })
            })
            .collect::<Vec<_>>(),
    })))
}

/// `String(n)` de JavaScript : `3.0` s'écrit `3`.
fn js_string(n: &serde_json::Number) -> String {
    match n.as_f64() {
        Some(f) if n.is_f64() && f.fract() == 0.0 && f.abs() < 9.007_199_254_740_992e15 =>
        {
            #[allow(clippy::cast_possible_truncation)]
            (f as i64).to_string()
        }
        _ => n.to_string(),
    }
}
