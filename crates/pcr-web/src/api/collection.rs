//! Ce que possède un dresseur : Pokédex, boîte, sac, œuf et parents possibles, et quelques Pokémon
//! désignés. Lire la collection d'un autre est permis, comme sur Discord, mais seulement connecté.

use std::collections::HashMap;

use axum::{
    Json,
    extract::{Path, Query, State},
};
use pcr_app::pokemon::{self as game, dex, eggs, items as bag, pc};
use pcr_core::pokemon::{items, species};
use serde_json::{Value, json};

use super::{me::egg_json, types};
use crate::{Site, auth::Member, error::ApiError};

/// `me`, ou un identifiant Discord : rien d'autre ne passe.
pub fn target(member: &Member, raw: &str) -> Result<i64, ApiError> {
    if raw == "me" {
        return Ok(member.id);
    }
    let digits = (5..=25).contains(&raw.len()) && raw.bytes().all(|b| b.is_ascii_digit());
    digits
        .then(|| raw.parse::<i64>().ok())
        .flatten()
        .ok_or_else(|| ApiError::bad_request("Identifiant de dresseur invalide."))
}

/// La forme d'un individu (la lettre d'un Zarbi), avec ses images ; `None` sans forme.
pub fn form_of(species_id: i64, key: Option<&str>, shiny: bool) -> Option<types::Form> {
    let species = u16::try_from(species_id).ok().and_then(species::get)?;
    let form = species.form(key?)?;
    Some(types::Form {
        key: form.key.to_owned(),
        name: form.name.to_owned(),
        icon: species.icon_url(shiny, Some(form.key)),
        sprite: species.sprite_url(shiny, Some(form.key)),
    })
}

/// [`form_of`] en JSON ; `null` sans forme.
pub fn form_json(species_id: i64, key: Option<&str>, shiny: bool) -> Value {
    types::value(&form_of(species_id, key, shiny))
}

/// Un Pokémon de la boîte tel que le site le montre.
pub fn individual_json(boxed: &pc::Boxed) -> Value {
    let one = &boxed.individual;
    types::value(&types::Individual {
        id: one.id,
        species_id: one.species,
        shiny: one.shiny,
        sex: one.sex.clone(),
        form: form_of(one.species, one.form.as_deref(), one.shiny),
        ball: one.ball.clone(),
        origin: one.origin.clone(),
        fertile: !one.sterile,
        last: boxed.last,
        locked: one.locked,
        obtained_at: one.obtained_at,
        nickname: one.nickname.clone(),
        showcased: one.showcase,
    })
}

/// `GET /api/users/:userId/pokedex`.
pub async fn pokedex(
    State(site): State<Site>,
    member: Member,
    Path(user): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let user = target(&member, &user)?;
    let entries = dex::entries(&site.app, user).await?;
    Ok(Json(json!({
        "dexSize": species::all(game::generation(&site.app)).count(),
        "entries": entries
            .iter()
            .map(|entry| json!({
                "speciesId": entry.species,
                "shiny": entry.shiny,
                "count": entry.count,
                "firstCaughtAt": entry.first_caught_at,
            }))
            .collect::<Vec<_>>(),
    })))
}

/// Un entier de la requête, borné ; illisible : la valeur par défaut. Comme `parseInt`, seuls les
/// chiffres de tête comptent (`10abc` vaut 10).
fn int_param(value: Option<&String>, fallback: usize, max: usize) -> usize {
    let Some(raw) = value.map(|raw| raw.trim_start()) else {
        return fallback;
    };
    let (negative, digits) = raw
        .strip_prefix('-')
        .map_or((false, raw), |rest| (true, rest));
    let end = digits
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(digits.len());
    match digits[..end].parse::<usize>() {
        Ok(_) if negative => 0,
        Ok(n) => n.min(max),
        // Trop de chiffres pour un entier : au-delà de toute borne.
        Err(_) if end > 0 => max,
        Err(_) => fallback,
    }
}

/// `GET /api/users/:userId/box` : filtrée (`species`, `sex`, `fertile`, `shiny`) et paginée, les
/// plus récents d'abord.
pub async fn boxed(
    State(site): State<Site>,
    member: Member,
    Path(user): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<Value>, ApiError> {
    let user = target(&member, &user)?;
    let mut rows = pc::all(&site.app, user).await?;
    let wanted = |key: &str| query.get(key).map(String::as_str);
    let species = wanted("species")
        .filter(|raw| !raw.is_empty())
        .map(|raw| raw.parse::<i64>().unwrap_or(-1));
    rows.retain(|row| {
        let one = &row.individual;
        species.is_none_or(|id| one.species == id)
            && wanted("sex").is_none_or(|sex| match sex {
                "" => true,
                "none" => one.sex.is_none(),
                sex => one.sex.as_deref() == Some(sex),
            })
            && wanted("fertile").is_none_or(|fertile| one.sterile != (fertile == "true"))
            && wanted("shiny").is_none_or(|shiny| one.shiny == (shiny == "true"))
    });
    rows.sort_by(|a, b| {
        (b.individual.obtained_at, b.individual.id)
            .cmp(&(a.individual.obtained_at, a.individual.id))
    });
    let page_size = int_param(query.get("pageSize"), 50, 200).max(1);
    let pages = rows.len().div_ceil(page_size).max(1);
    let page = int_param(query.get("page"), 0, pages - 1);
    let items: Vec<Value> = rows
        .iter()
        .skip(page * page_size)
        .take(page_size)
        .map(individual_json)
        .collect();
    Ok(Json(json!({
        "total": rows.len(),
        "page": page,
        "pages": pages,
        "pageSize": page_size,
        "items": items,
    })))
}

/// `GET /api/users/:userId/inventory`.
pub async fn inventory(
    State(site): State<Site>,
    member: Member,
    Path(user): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let user = target(&member, &user)?;
    let rows = bag::inventory(&site.app, user).await?;
    let config = site.app.game_config();
    let items: Vec<Value> = rows
        .iter()
        .map(|(key, count)| {
            let item = items::get(&config.pokemon, key);
            json!({
                "key": key,
                "label": item.map_or(key.as_str(), |item| item.label),
                "emoji": item.map(|item| item.emoji),
                "image": items::image_url(item.and_then(|item| item.sprite)),
                "description": item.and_then(|item| item.item.description.as_deref()),
                "count": count,
                // Le prix à l'unité, ou null : le catalogue décide de ce qui se revend.
                "sellValue": item.map(|item| item.sell_value()).filter(|value| *value > 0),
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

/// `GET /api/me/egg`.
pub async fn egg(State(site): State<Site>, member: Member) -> Result<Json<Value>, ApiError> {
    let egg = eggs::view(&site.app, member.id).await?;
    let config = site.app.game_config();
    Ok(Json(
        json!({ "egg": egg.map(|egg| egg_json(&config.pokemon, &egg)) }),
    ))
}

/// `GET /api/me/egg/parents` : les parents possibles, groupés ; la ponte prend l'un des fertiles
/// du groupe choisi.
pub async fn egg_parents(
    State(site): State<Site>,
    member: Member,
) -> Result<Json<Value>, ApiError> {
    let parents = eggs::parents(&site.app, member.id).await?;
    Ok(Json(json!({
        "parents": parents
            .iter()
            .map(|group| json!({
                "speciesId": group.species.id,
                "shiny": group.choice.shiny,
                "sex": group.choice.sex.map(species::Sex::code),
                "count": group.count,
                "babyId": group.baby.map(|baby| baby.id),
            }))
            .collect::<Vec<_>>(),
    })))
}

/// `GET /api/me/pokemon?ids=12,15` : quelques Pokémon du dresseur ; ceux qui ne sont plus à lui sont
/// omis.
pub async fn pokemon(
    State(site): State<Site>,
    member: Member,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Json<Value>, ApiError> {
    let pc = &site.app.game_config().pokemon.pc;
    let most = usize::try_from(pc.max_boxes.saturating_mul(pc.slots_per_box)).unwrap_or(0);
    let ids: Option<Vec<i64>> = query
        .get("ids")
        .map(String::as_str)
        .unwrap_or_default()
        .split(',')
        .filter(|part| !part.is_empty())
        .map(|part| part.parse::<i64>().ok().filter(|id| *id > 0))
        .collect();
    let ids = ids
        .filter(|ids| !ids.is_empty() && ids.len() <= most)
        .ok_or_else(|| ApiError::bad_request("pokemonIds : une liste de Pokémon."))?;
    let rows = pc::all(&site.app, member.id).await?;
    Ok(Json(json!({
        "pokemon": rows
            .iter()
            .filter(|row| ids.contains(&row.individual.id))
            .map(individual_json)
            .collect::<Vec<_>>(),
    })))
}
