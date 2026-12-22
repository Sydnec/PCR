//! Le parc safari vu du site : l'offre du moment (reprendre sa visite, entrer dans un parc ouvert,
//! acheter une entrée), la visite et ses actions, par les mêmes cas d'usage que les boutons Discord.

use axum::{Json, extract::State};
use pcr_app::{
    App,
    error::UseCaseError,
    pokemon::{
        self as game, pc,
        safari::{self, Author, Entered, Visit, entry},
        spawn,
    },
};
use pcr_core::pokemon::{
    generation, items,
    rarity::rarity_of,
    safari::{self as rules, Action, text},
};
use serde_json::{Map, Value, json};

use super::{
    collection::{form_json, individual_json},
    spawn::{forms_json, lineage_json},
    throw::positive_id,
};
use crate::{Site, auth::Member, error::ApiError, guard::Write};

/// Ce que le dresseur peut faire du parc, pour le bouton de l'onglet Capture : le bouton d'achat
/// est grisé quand l'offre annonce un refus.
pub fn offer_json(site: &Site, offer: &entry::Offer) -> Value {
    let active = game::generation(&site.app);
    let config = site.app.game_config();
    json!({
        "enabled": offer.enabled,
        "session": offer.ongoing.as_ref().map(|visit| json!({
            "id": visit.session.id,
            "actionsLeft": visit.session.actions_left,
        })),
        "freePark": offer.free_park.as_ref().map(|park| json!({
            "id": park.id,
            "expiresAt": park.expires_at,
            "reserved": park.reserved_for.is_some(),
        })),
        "price": offer.price,
        "actions": config.pokemon.safari.actions_per_session,
        "tickets": offer.tickets,
        "retryAt": offer.retry_at,
        "canBuy": offer.blocked.is_none(),
        "blocked": offer.blocked.map(entry::Blocked::key),
        // Les générations qu'on peut viser, dès qu'il y en a plus d'une.
        "generations": if active > 1 {
            offer.choices.iter().map(|choice| json!({
                "generation": choice.generation,
                "ordinal": generation::ordinal(choice.generation),
                "species": choice.species,
            })).collect::<Vec<_>>()
        } else {
            Vec::new()
        },
    })
}

/// Une visite telle que le site l'affiche : la rencontre (chances, appât, risque de fuite, par les
/// mêmes fonctions que l'écran Discord) et les prises. `token` est le jeton anti-double-clic des
/// actions, le nombre d'actions restantes comme dans les boutons.
pub async fn visit_json(site: &Site, visit: &Visit) -> Value {
    let config = site.app.game_config();
    let safari = &config.pokemon.safari;
    let session = &visit.session;
    let finished = visit.finished(site.app.clock.now_ms());
    // Le bilan : chaque prise avec l'état actuel de son individu (verrou, dernier de son espèce),
    // pour le verrouiller ou le revendre d'ici. Collection illisible : l'état est omis.
    let individuals = if finished {
        match pc::all(&site.app, session.user_id).await {
            Ok(rows) => Some(rows),
            Err(error) => {
                tracing::error!(?error, "reading the safari recap individuals failed");
                None
            }
        }
    } else {
        None
    };
    let catches: Vec<Value> = visit
        .catches
        .iter()
        .map(|catch| {
            let mut json = Map::from_iter([
                ("pokemonId".to_owned(), json!(catch.pokemon_id)),
                ("speciesId".to_owned(), json!(catch.species_id)),
                ("shiny".to_owned(), json!(catch.shiny)),
                (
                    "form".to_owned(),
                    form_json(catch.species_id, catch.form.as_deref(), catch.shiny),
                ),
            ]);
            if let (Some(rows), Some(id)) = (&individuals, catch.pokemon_id) {
                let individual = rows
                    .iter()
                    .find(|row| row.individual.id == id)
                    .map_or(Value::Null, individual_json);
                json.insert("individual".to_owned(), individual);
            }
            Value::Object(json)
        })
        .collect();
    let encounter = visit.encounter.as_ref().map(|encounter| {
        let species = encounter.species;
        let rarity = rarity_of(species, &config.pokemon);
        let sheet = &encounter.sheet;
        let owned = sheet.owned.as_ref();
        json!({
            "speciesId": species.id,
            "shiny": encounter.shiny,
            "sex": encounter.sex.map(pcr_core::pokemon::species::Sex::code),
            "form": form_json(i64::from(species.id), encounter.form.as_deref(), encounter.shiny),
            "rarity": rarity.key(),
            "rarityLabel": rarity.label(),
            "probability": rules::catch_probability(&config.pokemon, encounter.catch_rate, encounter.bait),
            "bait": encounter.bait,
            "baitFactor": rules::bait_factor(safari, encounter.bait),
            "baitCapped": rules::bait_capped(safari, encounter.bait),
            "fleeRisk": rules::flee_chance(safari, encounter.bait),
            "owned": owned.map(|owned| {
                let here = owned.get(&species.id).copied().unwrap_or_default();
                json!({ "normal": here.normal, "shiny": here.shiny })
            }),
            // Sur une collection illisible, la page omet la lignée plutôt que d'annoncer zéro.
            "lineage": owned.map(|owned| lineage_json(sheet, owned)),
            "forms": forms_json(sheet),
        })
    });
    json!({
        "id": session.id,
        "token": session.actions_left,
        "actionsLeft": session.actions_left,
        "actionsTotal": safari.actions_per_session,
        "expiresAt": session.expires_at,
        "finished": finished,
        // Le verrou du partage, commun au bilan et au direct (et au bouton Discord).
        "shared": !visit.shareable,
        // Publiée pendant qu'elle courait : un direct (dont le message devient le bilan).
        "live": visit.published_in.is_some()
            && session.shared_at.is_some_and(|at| session.ended_at.is_none_or(|end| at < end)),
        "catches": catches,
        "ball": {
            "label": safari.ball.label,
            "emoji": safari.ball.emoji,
            "sprite": safari.ball.sprite,
            "multiplier": safari.ball.multiplier,
            "image": items::image_url(Some(&safari.ball.sprite)),
        },
        "encounter": encounter,
    })
}

/// `GET /api/safari` : la visite en cours du dresseur, s'il en a une, et ce qu'il peut faire du parc.
pub async fn view(State(site): State<Site>, member: Member) -> Result<Json<Value>, ApiError> {
    let offer = entry::offer(&site.app, member.id).await?;
    let visit = match &offer.ongoing {
        Some(visit) => visit_json(&site, visit).await,
        None => Value::Null,
    };
    Ok(Json(
        json!({ "offer": offer_json(&site, &offer), "visit": visit }),
    ))
}

/// `generations` du corps : une liste de générations, ou rien (toutes).
fn generations_of(body: &Value) -> Result<String, ApiError> {
    let invalid = || ApiError::bad_request("generations : une liste de générations.");
    match body.get("generations") {
        None | Some(Value::Null) => Ok(String::new()),
        Some(Value::Array(list)) if list.len() <= 20 => {
            let list: Option<Vec<i64>> = list.iter().map(Value::as_i64).collect();
            // Un entier qui n'est pas une génération est ignoré, comme les générations fermées.
            let list: Vec<u8> = list
                .ok_or_else(invalid)?
                .into_iter()
                .filter_map(|n| u8::try_from(n).ok())
                .collect();
            Ok(rules::encode_generations(&list))
        }
        Some(_) => Err(invalid()),
    }
}

/// L'entrée, offerte, achetée ou reprise : `{ resumed, ticket?, visit }`.
async fn entered(
    site: &Site,
    result: Result<Entered, UseCaseError>,
    with_ticket: bool,
) -> Result<Json<Value>, ApiError> {
    let (visit, resumed, ticket) = match result? {
        Entered::Resumed(visit) => (visit, true, None),
        Entered::Started { visit, payment } => match payment {
            entry::Payment::Ticket(label) => (visit, false, Some(label)),
            _ => (visit, false, None),
        },
    };
    let mut json = Map::from_iter([
        ("resumed".to_owned(), json!(resumed)),
        ("visit".to_owned(), visit_json(site, &visit).await),
    ]);
    if with_ticket {
        json.insert("ticket".to_owned(), json!(ticket));
    }
    Ok(Json(Value::Object(json)))
}

/// `POST /api/safari/enter` : entrer dans un parc ouvert, gratuitement (le bouton du message de parc).
pub async fn enter(State(site): State<Site>, write: Write<Value>) -> Result<Json<Value>, ApiError> {
    let park = positive_id(write.body.get("parkId"))
        .ok_or_else(|| ApiError::bad_request("parkId invalide."))?;
    let generations = generations_of(&write.body)?;
    let result = safari::enter_park(
        &site.app,
        write.member.id,
        park,
        &generations,
        &mut App::rng(),
    )
    .await;
    entered(&site, result, false).await
}

/// `POST /api/safari/buy` : acheter une entrée (`/pk safari`) ; un Ticket Safari passe avant les points.
pub async fn buy(State(site): State<Site>, write: Write<Value>) -> Result<Json<Value>, ApiError> {
    let generations = generations_of(&write.body)?;
    let result = safari::buy(&site.app, write.member.id, &generations, &mut App::rng()).await;
    entered(&site, result, true).await
}

/// Un entier au sens de `Number.isInteger(Number(x))` de la v1.
fn integer(value: Option<&Value>) -> Option<i64> {
    let n = super::throw::js_number(value)?;
    #[allow(clippy::cast_possible_truncation)]
    (n.fract() == 0.0 && n.abs() < 9.007_199_254_740_992e15).then_some(n as i64)
}

/// `POST /api/safari/action` : lancer, appâter ou fuir.
pub async fn action(
    State(site): State<Site>,
    write: Write<Value>,
) -> Result<Json<Value>, ApiError> {
    let body = &write.body;
    let action = match body.get("action").and_then(Value::as_str) {
        Some("BALL") => Some(Action::Ball),
        Some("BAIT") => Some(Action::Bait),
        Some("FLEE") => Some(Action::Flee),
        _ => None,
    };
    let (Some(session), Some(token), Some(action)) = (
        integer(body.get("sessionId")),
        integer(body.get("token")),
        action,
    ) else {
        return Err(ApiError::bad_request("Action invalide."));
    };
    let user = write.member.id;
    let played = safari::play(&site.app, user, session, token, action, &mut App::rng()).await?;
    if (!played.starters.is_empty() || !played.charms.is_empty())
        && let Some(outbox) = site.discord.outbox()
    {
        let (app, played) = (site.app.clone(), played.clone());
        tokio::spawn(async move { safari::announce(&app, &*outbox, user, &played).await });
    }
    let config = site.app.game_config();
    let message = text::outcome_line(
        played.outcome,
        &played.target.name(),
        &config.pokemon.safari,
        played.visit.finished(site.app.clock.now().as_millisecond()),
    );
    Ok(Json(json!({
        "outcome": played.outcome.key(),
        "message": message,
        "visit": visit_json(&site, &played.visit).await,
    })))
}

/// `POST /api/safari/share` : le bilan d'une visite finie dans le salon Pokémon.
pub async fn share(State(site): State<Site>, write: Write<Value>) -> Result<Json<Value>, ApiError> {
    publish(&site, write, false).await?;
    Ok(Json(json!({ "shared": true })))
}

/// `POST /api/safari/live` : la visite en cours en direct dans le salon Pokémon.
pub async fn live(State(site): State<Site>, write: Write<Value>) -> Result<Json<Value>, ApiError> {
    publish(&site, write, true).await?;
    Ok(Json(json!({ "live": true })))
}

/// Publie, signé du pseudo et de l'avatar du dresseur sur le serveur. Un refus dit dans `shared`
/// si le verrou est pris : le site ferme alors son bouton.
async fn publish(site: &Site, write: Write<Value>, streamed: bool) -> Result<(), ApiError> {
    let id = positive_id(write.body.get("sessionId"))
        .ok_or_else(|| ApiError::bad_request("sessionId invalide."))?;
    let member = write.member;
    let Some(channel) = spawn::channel(&site.app) else {
        return Err(ApiError::refused(text::NO_CHANNEL));
    };
    let cards = site.trainers.cards(site).await;
    let card = cards.as_ref().and_then(|cards| cards.get(&member.id));
    let author = Author {
        name: card.map_or_else(|| member.username.clone(), |card| card.name.clone()),
        avatar: card.map(|card| card.avatar.clone()),
    };
    let result = if streamed {
        safari::go_live(&site.app, member.id, id, channel, &author).await
    } else {
        safari::share(&site.app, member.id, id, channel, &author).await
    };
    match result {
        Ok(_) => Ok(()),
        Err(UseCaseError::Refused(refusal)) => {
            let text = refusal.text();
            let shared = text == rules::text::ALREADY_SHARED || text == rules::text::LIVE_ALREADY;
            let mut error = ApiError::refused(text);
            error.details = Map::from_iter([("shared".to_owned(), json!(shared))]);
            Err(error)
        }
        Err(error) => Err(error.into()),
    }
}
