//! `GET /api/spawn` : l'onglet Capture. L'apparition du salon, ou à défaut la dernière partie, la
//! touche de pêche du dresseur, les objets au sol, son porte-monnaie et l'offre du parc. Le site la
//! relit toutes les `refreshSeconds` (secours des mises à jour en direct).

use std::collections::{BTreeMap, HashMap};

use axum::{Json, extract::State};
use pcr_app::{
    members::Card,
    pokemon::{
        fishing, items as bag,
        safari::entry,
        sheet::{Owned, Sheet},
        spawn::site,
    },
};
use pcr_core::pokemon::{capture, items, rarity::Rarity};
use serde_json::{Value, json};

use super::{collection::form_json, me::ball_of, safari::offer_json};
use crate::{Site, auth::Member, error::ApiError, trainers};

/// Le solde et les balls en poche, tels que l'en-tête du site les affiche.
pub async fn wallet_json(site: &Site, user: i64) -> Result<(i64, Value), ApiError> {
    let balance = pcr_app::points::summary(&site.app, user).await?.balance;
    let balls = bag::ball_stock(&site.app, user).await?;
    let json = json!({
        "balance": balance,
        "balls": balls.iter().map(ball_of).collect::<Vec<_>>(),
    });
    Ok((balance, json))
}

/// La lignée de la fiche et ce que le dresseur possède de chaque maillon.
pub fn lineage_json(sheet: &Sheet, owned: &BTreeMap<u16, Owned>) -> Vec<Value> {
    sheet
        .chain
        .iter()
        .map(|link| {
            let owned = owned.get(&link.species.id).copied().unwrap_or_default();
            json!({
                "speciesId": link.species.id,
                "stage": link.species.stage,
                "owned": { "normal": owned.normal, "shiny": owned.shiny },
            })
        })
        .collect()
}

/// Les formes de l'espèce (les lettres de Zarbi) et celles que le dresseur a ; `None` pour une
/// espèce sans formes ou une lecture ratée.
pub fn forms_json(sheet: &Sheet) -> Option<Vec<Value>> {
    let owned = sheet.forms.as_ref()?;
    Some(
        sheet
            .species
            .forms_in(sheet.generation)
            .map(|form| {
                json!({
                    "key": form.key,
                    "name": form.name,
                    "icon": sheet.species.icon_url(false, Some(form.key)),
                    "owned": owned.iter().any(|key| key == form.key),
                })
            })
            .collect(),
    )
}

/// Une apparition telle que la voit `user` : chances de chaque ball, prix, fiche. L'objet tenu
/// reste secret jusqu'à la fin, comme sur Discord.
pub fn seen_json(
    site: &Site,
    seen: &site::Seen,
    balance: i64,
    cards: Option<&HashMap<i64, Card>>,
) -> Result<Value, ApiError> {
    let config = site.app.game_config();
    let spawn = &seen.spawn;
    let sheet = &seen.sheet;
    let owned = sheet.owned.as_ref().ok_or_else(ApiError::internal)?;
    let mine = seen.charm.as_ref().is_some_and(|charm| charm.mine);
    let shiny = spawn.is_shiny || mine;
    let lineage = lineage_json(sheet, owned);
    let here = owned.get(&seen.species.id).copied().unwrap_or_default();
    let forms = forms_json(sheet);
    let difficulty = capture::difficulty_of(
        &config.pokemon.capture,
        u32::try_from(spawn.catch_rate).unwrap_or_default(),
    );
    Ok(json!({
        "id": spawn.id,
        "speciesId": spawn.species_id,
        "shiny": shiny,
        "charm": seen.charm.as_ref().map(|charm| json!({
            "label": charm.label,
            "emoji": charm.emoji,
            "image": items::image_url(charm.sprite.as_deref()),
            "mine": charm.mine,
        })),
        "sex": spawn.sex,
        "form": form_json(spawn.species_id, spawn.form.as_deref(), shiny),
        "rarity": spawn.rarity,
        "rarityLabel": Rarity::from_key(&spawn.rarity).map(Rarity::label),
        // Figée à l'apparition, comme le taux de capture qui la fonde.
        "difficulty": { "level": difficulty.level, "label": difficulty.label },
        "throwCount": spawn.throw_count,
        "spawnedAt": spawn.spawned_at,
        "owned": { "normal": here.normal, "shiny": here.shiny },
        "lineage": lineage,
        "forms": forms,
        "balls": seen.balls.iter().map(|ball| json!({
            "key": ball.key,
            "label": ball.label,
            "emoji": ball.emoji,
            "image": items::image_url(Some(&ball.sprite)),
            "price": ball.price,
            "probability": ball.probability,
            "guaranteed": ball.guaranteed,
            "free": ball.free,
            // Les balls en poche partent avant les points : elles se lancent quel que soit le solde.
            "usable": ball.free > 0 || balance >= ball.price,
        })).collect::<Vec<_>>(),
        "specialBalls": seen.specials.iter().map(|ball| json!({
            "key": ball.key,
            "label": ball.label,
            "emoji": ball.emoji,
            "image": items::image_url(Some(&ball.sprite)),
            "probability": ball.probability,
            "held": ball.held,
            "eligible": ball.eligible,
        })).collect::<Vec<_>>(),
        "throws": seen.throws.iter().map(|row| json!({
            "trainer": trainers::json(cards, row.user_id),
            "ball": row.ball,
            "result": row.result,
        })).collect::<Vec<_>>(),
    }))
}

/// La pêche du dresseur : ses cannes, et sa touche présentée comme une apparition.
async fn fishing_json(
    site: &Site,
    user: i64,
    balance: i64,
    cards: Option<&HashMap<i64, Card>>,
) -> Result<Value, ApiError> {
    let view = fishing::view(&site.app, user).await?;
    if !view.open {
        return Ok(json!({ "open": false, "rods": [], "spawn": null }));
    }
    let config = site.app.game_config();
    let rods: Vec<Value> = view
        .rods
        .iter()
        .map(|rod| {
            let item = items::get(&config.pokemon, rod.key);
            json!({
                "key": rod.key,
                "label": rod.label,
                "emoji": rod.emoji,
                "image": items::image_url(item.and_then(|item| item.sprite)),
                "description": item.and_then(|item| item.item.description.as_deref()),
                "price": rod.price,
                "owned": rod.owned,
            })
        })
        .collect();
    let spawn = match view.touch {
        Some(touch) => match site::seen(&site.app, user, touch.spawn).await? {
            Some(seen) => {
                let mut json = seen_json(site, &seen, balance, cards)?;
                json["fleesAt"] = json!(seen.spawn.flees_at);
                // `fished` dit au site une rencontre réservée (la carte en tête) ; `shed`, qu'elle
                // sort d'une mue et non d'une ligne.
                json["fished"] = json!(true);
                json["shed"] = json!(!seen.spawn.fished);
                json
            }
            None => Value::Null,
        },
        None => Value::Null,
    };
    Ok(json!({ "open": true, "rods": rods, "spawn": spawn }))
}

/// `GET /api/spawn`.
pub async fn spawn(State(site): State<Site>, member: Member) -> Result<Json<Value>, ApiError> {
    let config = site.app.game_config();
    let board = site::board(&site.app, member.id).await?;
    let (balance, wallet) = wallet_json(&site, member.id).await?;
    let cards = site.trainers.cards(&site).await;
    let active = match board.active {
        Some(spawn) => match site::seen(&site.app, member.id, spawn).await? {
            Some(seen) => seen_json(&site, &seen, balance, cards.as_deref())?,
            None => Value::Null,
        },
        None => Value::Null,
    };
    let last = board.last.map(|last| {
        json!({
            "id": last.id,
            "speciesId": last.species_id,
            "shiny": last.is_shiny,
            "sex": last.sex,
            "form": form_json(last.species_id, last.form.as_deref(), last.is_shiny),
            "status": last.status.as_str(),
            "caughtBy": last.caught_by.map(|user| trainers::json(cards.as_deref(), user)),
            "ball": last.caught_ball,
            "endedAt": last.ended_at,
        })
    });
    let drops: Vec<Value> = board
        .drops
        .iter()
        .map(|drop| {
            let item = items::get(&config.pokemon, &drop.item_key);
            json!({
                "id": drop.id,
                "itemKey": drop.item_key,
                "label": item.map_or(drop.item_key.as_str(), |item| item.label),
                "emoji": item.map(|item| item.emoji),
                "image": items::image_url(item.and_then(|item| item.sprite)),
                "droppedAt": drop.dropped_at,
                // Ce qu'un Pokémon capturé lâche n'est pas pour son capteur.
                "claimable": !drop.captor,
            })
        })
        .collect();
    Ok(Json(json!({
        "refreshSeconds": config.web.spawn_refresh_seconds.max(1),
        "cooldownSeconds": config.pokemon.capture.throw_cooldown_seconds,
        "pausedUntil": board.paused_until,
        "wallet": wallet,
        "safari": offer_json(&site, &entry::offer(&site.app, member.id).await?),
        "spawn": active,
        "fishing": fishing_json(&site, member.id, balance, cards.as_deref()).await?,
        "last": last,
        "drops": drops,
    })))
}
