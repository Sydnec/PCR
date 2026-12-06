//! `POST /api/spawn/throw` : lancer une ball depuis le site, par le même cas d'usage que le bouton
//! du salon (même délai, même prix, même course). Une issue de jeu n'est jamais une erreur HTTP :
//! `status` la nomme et `message` est déjà rédigé, comme sur Discord.

use std::sync::Arc;

use axum::{Json, extract::State};
use pcr_app::{
    App,
    pokemon::{charms, starter, throw},
};
use pcr_core::pokemon::throw::{FAILED, Promise};
use serde_json::{Value, json};

use super::collection::form_json;
use crate::{Site, error::ApiError, guard::Write};

/// La valeur que `Number()` de JavaScript donne à un champ JSON (la v1 lisait `spawnId` ainsi :
/// `"12"` vaut 12). `None` : `NaN`.
pub fn js_number(value: Option<&Value>) -> Option<f64> {
    match value {
        Some(Value::Null) => Some(0.0),
        Some(Value::Bool(b)) => Some(f64::from(u8::from(*b))),
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::String(s)) => {
            let s = s.trim();
            if s.is_empty() {
                Some(0.0)
            } else {
                s.parse::<f64>().ok().filter(|n| n.is_finite())
            }
        }
        None | Some(_) => None,
    }
}

/// `parseInt(x, 10)` de JavaScript sur une chaîne : l'entier en tête, signe compris ; `None` : `NaN`.
pub fn parse_int(text: &str) -> Option<i64> {
    let text = text.trim_start();
    let end = text
        .char_indices()
        .take_while(|(i, c)| c.is_ascii_digit() || (*i == 0 && (*c == '-' || *c == '+')))
        .map(|(i, c)| i + c.len_utf8())
        .last()?;
    let digits = &text[..end];
    // Au-delà d'un i64, JavaScript garde un grand nombre fini : on sature, les bornes font le reste.
    digits.parse().ok().or_else(|| {
        digits.bytes().any(|b| b.is_ascii_digit()).then(|| {
            if digits.starts_with('-') {
                i64::MIN
            } else {
                i64::MAX
            }
        })
    })
}

/// Un identifiant strictement positif au sens de la v1 (`Number.isInteger(n) && n > 0`).
pub fn positive_id(value: Option<&Value>) -> Option<i64> {
    let n = js_number(value)?;
    // Au-delà de 2^53, l'entier n'est plus exact ; la v1 l'acceptait, aucune ligne n'y vit.
    #[allow(clippy::cast_possible_truncation)]
    (n.fract() == 0.0 && n > 0.0 && n < 9.007_199_254_740_992e15).then_some(n as i64)
}

pub async fn throw(State(site): State<Site>, write: Write<Value>) -> Result<Json<Value>, ApiError> {
    let body = &write.body;
    let spawn = positive_id(body.get("spawnId"))
        .ok_or_else(|| ApiError::bad_request("spawnId invalide."))?;
    let Some(ball) = body.get("ball").and_then(Value::as_str) else {
        return Err(ApiError::bad_request("ball manquante."));
    };
    let expected = match body.get("expectedPrice") {
        None | Some(Value::Null) => None,
        Some(price) => Some(
            // `Number.isInteger` de la v1 : `5.0` est un entier, `"5"` n'en est pas un.
            price
                .as_f64()
                .filter(|price| {
                    price.fract() == 0.0 && (0.0..9.007_199_254_740_992e15).contains(price)
                })
                .map(|price| {
                    #[allow(clippy::cast_possible_truncation)]
                    let price = price as i64;
                    price
                })
                .ok_or_else(|| ApiError::bad_request("expectedPrice invalide."))?,
        ),
    };
    let promise = if body.get("requireItem") == Some(&Value::Bool(true)) {
        Promise::Offered
    } else {
        expected.map_or(Promise::Unspecified, Promise::Price)
    };
    let user = write.member.id;
    let request = throw::Request {
        user,
        spawn,
        ball,
        promise,
    };
    let thrown = match throw::throw(&site.app, &request, &mut App::rng()).await {
        Ok(thrown) => thrown,
        // La v1 rendait une panne comme une issue (`error`), que le site affiche telle quelle.
        Err(error) => {
            tracing::error!(?error, "a web throw failed");
            return Ok(Json(json!({
                "status": "error",
                "message": FAILED,
                "final": false,
                "remaining": null,
                "pokemon": null,
            })));
        }
    };
    announce(&site, user, &thrown);
    let outcome = &thrown.outcome;
    let remaining = match outcome {
        pcr_core::pokemon::throw::Outcome::Cooldown { remaining } => json!(remaining),
        _ => Value::Null,
    };
    let pokemon = thrown.caught.as_ref().map_or(Value::Null, |caught| {
        json!({
            "id": caught.id,
            "sex": caught.sex,
            "shiny": caught.shiny,
            "form": form_json(caught.species, caught.form.as_deref(), caught.shiny),
        })
    });
    Ok(Json(json!({
        "status": outcome.status(),
        "message": outcome.message(),
        "final": outcome.is_final(),
        "remaining": remaining,
        "pokemon": pokemon,
    })))
}

/// Le Charme Chroma et les paliers de starter mérités s'annoncent au salon, comme après un lancer
/// depuis Discord ; sans attendre la réponse.
fn announce(site: &Site, user: i64, thrown: &throw::Thrown) {
    let Some(outbox) = site.discord.outbox() else {
        return;
    };
    if !thrown.charms.is_empty() {
        let (app, outbox, charms) = (site.app.clone(), Arc::clone(&outbox), thrown.charms.clone());
        tokio::spawn(async move { charms::announce(&app, &*outbox, user, &charms).await });
    }
    if !thrown.starters.is_empty() {
        let (app, rewards) = (site.app.clone(), thrown.starters.clone());
        tokio::spawn(async move { starter::announce(&app, &*outbox, user, &rewards).await });
    }
}

#[cfg(test)]
mod tests {
    use super::parse_int;

    #[test]
    fn integers_read_like_parse_int() {
        for (text, expected) in [
            ("12abc", Some(12)),
            (" -3", Some(-3)),
            ("+5", Some(5)),
            ("abc", None),
            ("-", None),
            ("", None),
            ("99999999999999999999", Some(i64::MAX)),
            ("-99999999999999999999", Some(i64::MIN)),
        ] {
            assert_eq!(parse_int(text), expected, "{text}");
        }
    }
}
