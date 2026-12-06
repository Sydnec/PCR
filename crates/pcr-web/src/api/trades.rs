//! Les échanges depuis le site : lire les offres qui te regardent, en proposer une, et répondre
//! (accepter, refuser, annuler). Les mêmes cas d'usage que les boutons de Discord : l'offre naît
//! par le brouillon (`draft::compose`), se publie dans le salon Pokémon comme les autres, et
//! l'acceptation contrôle puis déplace tout dans **une** transaction : rien n'est débité si un
//! côté manque.

use axum::{
    Json,
    extract::{Path, State},
};
use pcr_app::{
    App,
    error::UseCaseError,
    pokemon::trades::{
        self as cases, Accepted, Close,
        draft::{Composed, Composition},
    },
};
use pcr_core::pokemon::{
    items,
    trades::{self as rules, Creature, Side, Status, Trade, draft::Choice},
};
use serde_json::{Value, json};

use super::{
    pc::integer,
    sell::species_id,
    throw::{parse_int, positive_id},
};
use crate::{
    Site,
    auth::Member,
    error::{ApiError, site_text},
    guard::Write,
    trainers,
};

/// `GET /api/me/trades` : les offres encore ouvertes qui te regardent, les plus récentes d'abord.
pub async fn list(State(site): State<Site>, member: Member) -> Result<Json<Value>, ApiError> {
    let views = cases::board(&site.app, member.id).await?;
    let cards = site.trainers.cards(&site).await;
    let config = site.app.game_config();
    let trades = views
        .iter()
        .map(|view| {
            let trade = &view.trade;
            let mut entry = trade_json(&site.app, trade, member.id);
            entry["from"] = trainers::json(cards.as_deref(), trade.from);
            entry["to"] = trade
                .to
                .map_or(Value::Null, |to| trainers::json(cards.as_deref(), to));
            entry["evolutions"] = view
                .evolutions
                .iter()
                .map(|evolution| {
                    json!({
                        "fromId": evolution.source.id,
                        "toId": evolution.target.id,
                        "shiny": evolution.shiny,
                    })
                })
                .collect();
            entry
        })
        .collect::<Vec<_>>();
    Ok(Json(json!({
        "trades": trades,
        // Sans salon Pokémon, une offre n'a nulle part où se publier : le site ne propose pas d'en
        // écrire, et le dit.
        "canPropose": site.app.instance.discord.pokemon_channel_id.is_some(),
        "expiryHours": config.pokemon.trade.expiry_hours,
    })))
}

/// Ce qu'une offre montre, côté par côté ; `mine` : c'est la tienne.
fn trade_json(app: &App, trade: &Trade, user: i64) -> Value {
    let config = app.game_config();
    json!({
        "id": trade.id,
        "openOffer": trade.open_offer,
        "offer": side_json(&config.pokemon, &trade.offer, false),
        "request": side_json(&config.pokemon, &trade.request, true),
        "status": trade.status.code(),
        "expiresAt": trade.expires_at,
        "counterOf": trade.counter_of,
        "needsChoice": trade.needs_choice(),
        "mine": trade.from == user,
        "forMe": trade.to == Some(user),
    })
}

fn side_json(config: &pcr_core::config::Pokemon, side: &Side, requested: bool) -> Value {
    let text = rules::side_text(config, side, requested);
    match side {
        Side::Points(points) => json!({ "kind": "points", "amount": points, "text": text }),
        Side::Item { key, quantity } => json!({
            "kind": "item",
            "key": key,
            "label": items::get(config, key).map(|item| item.label),
            "quantity": quantity,
            "text": text,
        }),
        Side::Pokemon(creature) => {
            let mut value = creature_json(creature);
            value["kind"] = json!("pokemon");
            value["text"] = json!(text);
            value
        }
        Side::Open => json!({ "kind": "open", "text": text }),
    }
}

fn creature_json(creature: &Creature) -> Value {
    json!({
        "speciesId": creature.species,
        "pokemonId": creature.pokemon,
        "shiny": creature.shiny,
        "sex": creature.sex.map(pcr_core::pokemon::species::Sex::code),
        "form": creature.form,
        "fertile": creature.fertile,
    })
}

/// Un côté du formulaire : `{ kind: "pokemon", pokemonId }` (un individu de ta boîte) ou
/// `{ kind: "pokemon", speciesId }` (une espèce à recevoir), `{ kind: "points", amount }`,
/// `{ kind: "item", key, quantity }`, `{ kind: "open" }` ; `own` : c'est ce que tu donnes. Les contrôles de jeu (stock, verrou,
/// dernier de l'espèce, génération ouverte) restent ceux du brouillon.
async fn choice_of(
    site: &Site,
    user: i64,
    value: Option<&Value>,
    label: &str,
    own: bool,
) -> Result<Choice, ApiError> {
    let invalid = || ApiError::bad_request(format!("{label} invalide."));
    let value = value.and_then(Value::as_object).ok_or_else(invalid)?;
    Ok(match value.get("kind").and_then(Value::as_str) {
        Some("points") => {
            let amount = integer(value.get("amount"))
                .filter(|n| *n >= 0)
                .ok_or_else(invalid)?;
            Choice::Points(amount)
        }
        Some("item") => {
            let key = value
                .get("key")
                .and_then(Value::as_str)
                .filter(|key| !key.is_empty())
                .ok_or_else(invalid)?;
            let quantity = integer(value.get("quantity"))
                .filter(|n| *n >= 1)
                .ok_or_else(invalid)?;
            Choice::Item {
                key: key.to_owned(),
                quantity,
            }
        }
        Some("pokemon") => match value.get("pokemonId") {
            // Un individu à recevoir (la contre-offre reprend celui qu'il offrait) : c'est le
            // brouillon qui vérifie qu'il est bien à lui.
            Some(id) if !id.is_null() && !own => Choice::Pokemon {
                species: species_id(value.get("speciesId")).ok_or_else(invalid)?,
                individual: Some(positive_id(Some(id)).ok_or_else(invalid)?),
            },
            // Ce qu'on donne est toujours un individu de sa boîte : le dire plutôt qu'un « invalide ».
            None | Some(Value::Null) if own => {
                return Err(ApiError::refused(rules::draft::GIVE_WHICH));
            }
            Some(id) if !id.is_null() => {
                let id = positive_id(Some(id)).ok_or_else(invalid)?;
                // L'espèce se relit dans ta boîte : le formulaire ne la dicte pas.
                let individual = match pcr_app::pokemon::pc::individual(&site.app, user, id).await {
                    Ok(individual) => individual,
                    Err(UseCaseError::Refused(refusal)) => {
                        return Err(ApiError::refused(refusal.text()));
                    }
                    Err(error) => return Err(error.into()),
                };
                Choice::Pokemon {
                    species: u16::try_from(individual.species).map_err(|_| invalid())?,
                    individual: Some(id),
                }
            }
            _ => Choice::Pokemon {
                species: species_id(value.get("speciesId")).ok_or_else(invalid)?,
                individual: None,
            },
        },
        Some("open") => Choice::Open,
        _ => return Err(invalid()),
    })
}

/// Un identifiant Discord, en chaîne ou en nombre ; `null` ou absent : personne.
fn user_id(value: Option<&Value>) -> Result<Option<i64>, ApiError> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => parse_int(text)
            .filter(|id| *id > 0)
            .map(Some)
            .ok_or_else(|| ApiError::bad_request("Dresseur invalide.")),
        Some(other) => positive_id(Some(other))
            .map(Some)
            .ok_or_else(|| ApiError::bad_request("Dresseur invalide.")),
    }
}

/// `POST /api/me/trades` : `{ to, give, get, counterOf? }`. L'offre se publie dans le salon
/// Pokémon, comme celles de Discord ; rien ne bouge avant qu'on l'accepte.
pub async fn propose(
    State(site): State<Site>,
    write: Write<Value>,
) -> Result<Json<Value>, ApiError> {
    let user = write.member.id;
    let body = &write.body;
    let to = user_id(body.get("to"))?;
    let counter_of = match body.get("counterOf") {
        None | Some(Value::Null) => None,
        Some(id) => {
            Some(positive_id(Some(id)).ok_or_else(|| ApiError::bad_request("Offre invalide."))?)
        }
    };
    // Le destinataire doit être sur le serveur : l'annuaire en décide (sans Discord, on laisse le
    // brouillon trancher plutôt que de bloquer).
    if let Some(to) = to
        && counter_of.is_none()
        && let Some(cards) = site.trainers.cards(&site).await
        && !cards.contains_key(&to)
    {
        return Err(ApiError::refused(
            "❌ Ce dresseur n'est pas sur le serveur.",
        ));
    }
    let give = choice_of(&site, user, body.get("give"), "Ce que tu donnes", true).await?;
    let get = choice_of(&site, user, body.get("get"), "Ce que tu demandes", false).await?;
    let channel = site
        .app
        .instance
        .discord
        .pokemon_channel_id
        .and_then(|id| i64::try_from(id).ok());
    let composition = Composition {
        to,
        give,
        get,
        counter_of,
        channel,
    };
    match cases::draft::compose(&site.app, user, composition).await? {
        Composed::Sent { to, counter } => {
            tracing::info!(user, ?to, counter, "web trade proposed");
            // Le message de Discord, mention comprise, que le site rend en pseudo.
            let message = match to {
                Some(to) => rules::draft::sent(to, counter),
                None => rules::draft::PUBLISHED_ANYONE.to_owned(),
            };
            Ok(Json(json!({
                "sent": true,
                "to": to.map(|id| id.to_string()),
                "counter": counter,
                "message": site_text(&named(&site, &message).await),
            })))
        }
        Composed::Refused(note) => Err(ApiError::refused(named(&site, &note).await)),
    }
}

/// Les refus du brouillon et de l'acceptation sont écrits pour Discord, qui rend les mentions
/// `<@id>` en pseudo : le site les remplace lui-même, par le nom sur le serveur.
async fn named(site: &Site, text: &str) -> String {
    if !text.contains("<@") {
        return text.to_owned();
    }
    let cards = site.trainers.cards(site).await;
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("<@") {
        out.push_str(&rest[..start]);
        let tail = &rest[start + 2..];
        let end = tail.find('>');
        let id = end.and_then(|end| tail[..end].trim_start_matches('!').parse::<i64>().ok());
        if let (Some(id), Some(end)) = (id, end) {
            let name = cards
                .as_deref()
                .and_then(|cards| cards.get(&id))
                .map_or("ce dresseur", |card| card.name.as_str());
            out.push_str(name);
            rest = &tail[end + 1..];
        } else {
            out.push_str("<@");
            rest = tail;
        }
    }
    out.push_str(rest);
    out
}

fn trade_path(raw: &str) -> Result<i64, ApiError> {
    parse_int(raw)
        .filter(|id| *id > 0)
        .ok_or_else(|| ApiError::not_found_with(site_text(rules::NOT_FOUND)))
}

/// `POST /api/me/trades/:id/accept` : `{ pokemonId? }`, l'individu que tu donnes quand l'offre te
/// laisse le choisir. Sans lui, la réponse liste ceux qui peuvent partir.
pub async fn accept(
    State(site): State<Site>,
    Path(raw): Path<String>,
    write: Write<Value>,
) -> Result<Json<Value>, ApiError> {
    let id = trade_path(&raw)?;
    let user = write.member.id;
    let pick = match write.body.get("pokemonId") {
        None | Some(Value::Null) => None,
        Some(value) => Some(
            positive_id(Some(value)).ok_or_else(|| ApiError::bad_request("pokemonId invalide."))?,
        ),
    };
    match cases::accept(&site.app, user, id, pick, &mut App::rng()).await? {
        Accepted::Done(done) => {
            tracing::info!(trade = id, user, "web trade accepted");
            // Les paliers de starter et les Charmes Chroma tombés avec l'échange s'annoncent sur
            // Discord, comme après le bouton.
            if let Some(outbox) = site.discord.outbox() {
                let app = site.app.clone();
                tokio::spawn(async move { cases::announce(&app, &*outbox, &done).await });
            }
            // Le solde et les balls ont pu changer : la page relit /api/me.
            Ok(Json(
                json!({ "done": true, "message": site_text(rules::DONE) }),
            ))
        }
        Accepted::Choose { species, choices } => Ok(Json(json!({
            "choose": {
                "speciesId": species,
                "choices": choices.iter().map(creature_json).collect::<Vec<_>>(),
            }
        }))),
        // Un côté de l'auteur manquait : l'offre a échoué, et rien n'a bougé.
        Accepted::Failed(reason) => Err(ApiError::refused(named(&site, &reason).await)),
    }
}

/// `POST /api/me/trades/:id/decline` : le destinataire refuse.
pub async fn decline(
    State(site): State<Site>,
    Path(raw): Path<String>,
    write: Write<Value>,
) -> Result<Json<Value>, ApiError> {
    close(&site, &raw, write.member.id, Close::Decline).await
}

/// `POST /api/me/trades/:id/cancel` : l'auteur retire son offre.
pub async fn cancel(
    State(site): State<Site>,
    Path(raw): Path<String>,
    write: Write<Value>,
) -> Result<Json<Value>, ApiError> {
    close(&site, &raw, write.member.id, Close::Cancel).await
}

async fn close(site: &Site, raw: &str, user: i64, close: Close) -> Result<Json<Value>, ApiError> {
    let id = trade_path(raw)?;
    let status: Status = cases::close(&site.app, user, id, close).await?;
    // Le titre que prend le message de l'offre sur Discord, sans son emoji.
    let title = rules::title(status).0;
    let message = title.split_once(' ').map_or(title, |(_, rest)| rest);
    Ok(Json(
        json!({ "status": status.code(), "message": format!("{message}.") }),
    ))
}
