//! La revente depuis le site : un Pokémon de sa boîte, un lot d'individus (le récapitulatif du
//! parc) ou des objets du sac. Les mêmes cas d'usage que `/pk revendre`, aux formes de la v1.

use axum::{Json, extract::State};
use pcr_app::pokemon::{pc, sell};
use pcr_core::pokemon::species;
use serde_json::{Value, json};

use super::{
    pc::pokemon_ids,
    throw::{js_number, positive_id},
};
use crate::{
    Site,
    error::{ApiError, site_text},
    guard::Write,
};

/// Un Pokémon désigné dans un corps de requête, comme le `selectorValue` de la v1 : `pokemonId`
/// pour un individu, ou `speciesId` (et `isShiny`, `sex`) pour un groupe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selector {
    Individual(i64),
    Group {
        species: u16,
        shiny: bool,
        sex: Option<species::Sex>,
    },
}

/// Lit le Pokémon désigné par `body`, nommé `label` dans les refus ; un individu doit être à `user`
/// (404 sinon, comme `resolveOwn` en v1).
pub async fn resolve_own(
    site: &Site,
    user: i64,
    body: Option<&Value>,
    label: &str,
) -> Result<Selector, ApiError> {
    let Some(body) = body.and_then(Value::as_object) else {
        return Err(ApiError::bad_request(format!("{label} manquant.")));
    };
    if let Some(id) = body.get("pokemonId") {
        let id = positive_id(Some(id))
            .ok_or_else(|| ApiError::bad_request(format!("{label} : pokemonId invalide.")))?;
        return match pc::individual(&site.app, user, id).await {
            Ok(_) => Ok(Selector::Individual(id)),
            Err(pcr_app::error::UseCaseError::Refused(refusal)) => {
                Err(ApiError::not_found_with(site_text(refusal.text())))
            }
            Err(error) => Err(error.into()),
        };
    }
    let species = species_id(body.get("speciesId"))
        .ok_or_else(|| ApiError::bad_request(format!("{label} : espèce inconnue.")))?;
    Ok(Selector::Group {
        species,
        shiny: truthy(body.get("isShiny")),
        sex: body
            .get("sex")
            .and_then(Value::as_str)
            .and_then(species::Sex::from_code),
    })
}

/// Une espèce désignée par `Number(x)` en v1 ; `None` si elle n'existe pas.
pub fn species_id(value: Option<&Value>) -> Option<u16> {
    let n = js_number(value)?;
    if n.fract() != 0.0 || !(0.0..=f64::from(u16::MAX)).contains(&n) {
        return None;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    species::get(n as u16).map(|species| species.id)
}

/// La vérité d'une valeur au sens de JavaScript (`body.isShiny ? 1 : 0` en v1).
pub fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

/// `intParam(value, 1, { min: 1 })` de la v1 : `parseInt`, ramené à 1 au moins, 1 s'il est illisible.
fn quantity(value: Option<&Value>) -> i64 {
    let parsed = match value {
        Some(Value::Number(n)) => n.as_i64().or_else(|| {
            #[allow(clippy::cast_possible_truncation)]
            n.as_f64()
                .filter(|n| n.is_finite())
                .map(|n| n.trunc() as i64)
        }),
        Some(Value::String(s)) => {
            let s = s.trim_start();
            let digits = s
                .char_indices()
                .take_while(|(i, c)| c.is_ascii_digit() || (*i == 0 && (*c == '-' || *c == '+')))
                .map(|(i, c)| i + c.len_utf8())
                .last()
                .unwrap_or(0);
            s[..digits].parse::<i64>().ok()
        }
        _ => None,
    };
    parsed.map_or(1, |n| n.max(1))
}

fn sold_json(sold: &sell::Sold) -> Value {
    json!({ "sold": sold.quantity, "unit": sold.unit, "points": sold.points })
}

/// `POST /api/me/sell` : un individu se vend seul ; un groupe vend les normaux de l'espèce, les
/// moins précieux d'abord, comme `/pk revendre pokemon` sans individu.
pub async fn pokemon(
    State(site): State<Site>,
    write: Write<Value>,
) -> Result<Json<Value>, ApiError> {
    let user = write.member.id;
    let sold = match resolve_own(&site, user, Some(&write.body), "Pokémon").await? {
        Selector::Individual(id) => sell::individual(&site.app, user, id).await?,
        Selector::Group {
            species,
            shiny: false,
            sex: None,
        } => {
            sell::group(
                &site.app,
                user,
                species,
                quantity(write.body.get("quantity")),
            )
            .await?
        }
        Selector::Group { .. } => {
            return Err(ApiError::bad_request(
                "Pokémon : un shiny ou un sexe précis se revend à l'unité (pokemonId).",
            ));
        }
    };
    Ok(Json(sold_json(&sold)))
}

/// `POST /api/me/sell-many` : chaque individu par le chemin de `/pk revendre` ; un refus n'arrête
/// pas les autres, d'où une réponse qui dit les deux.
pub async fn many(State(site): State<Site>, write: Write<Value>) -> Result<Json<Value>, ApiError> {
    let ids = pokemon_ids(&site, write.body.get("pokemonIds"), true)?;
    let report = sell::many(&site.app, write.member.id, &ids).await;
    Ok(Json(json!({
        "sold": report.sold,
        "points": report.points,
        "refused": report
            .refused
            .iter()
            .map(|(id, reason)| json!({ "id": id, "reason": site_text(reason) }))
            .collect::<Vec<_>>(),
        "failed": report.failed,
    })))
}

/// `POST /api/me/sell-item` : des objets du sac, au prix du catalogue.
pub async fn item(State(site): State<Site>, write: Write<Value>) -> Result<Json<Value>, ApiError> {
    let key = write
        .body
        .get("key")
        .and_then(Value::as_str)
        .filter(|key| !key.is_empty())
        .ok_or_else(|| ApiError::bad_request("Objet manquant."))?;
    let sold = sell::item(
        &site.app,
        write.member.id,
        key,
        quantity(write.body.get("quantity")),
    )
    .await?;
    Ok(Json(sold_json(&sold)))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{quantity, truthy};

    #[test]
    fn quantities_read_like_parse_int() {
        for (value, expected) in [
            (json!(3), 3),
            (json!(2.7), 2),
            (json!("4 balls"), 4),
            (json!(" -2"), 1),
            (json!("x"), 1),
            (json!(null), 1),
            (json!(0), 1),
        ] {
            assert_eq!(quantity(Some(&value)), expected, "{value}");
        }
        assert_eq!(quantity(None), 1);
    }

    #[test]
    fn truthiness_follows_javascript() {
        assert!(truthy(Some(&json!(1))));
        assert!(truthy(Some(&json!("non"))));
        assert!(!truthy(Some(&json!(0))));
        assert!(!truthy(Some(&json!(""))));
        assert!(!truthy(None));
    }
}
