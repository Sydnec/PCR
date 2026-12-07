//! La boîte PC du site : la lire, y ranger un Pokémon ou un lot, tout ranger par numéro, déplacer,
//! nommer ou archiver une boîte, verrouiller et surnommer. Le rangement n'existe que sur le site ; le verrou et le surnom
//! passent par les mêmes cas d'usage que Discord.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use pcr_app::{
    error::UseCaseError,
    pokemon::pc::{self, layout},
};
use pcr_core::pokemon::pc::layout::{Bounds, not_yours};
use serde_json::{Map, Value, json};

use super::{collection::individual_json, throw::js_number};
use crate::{Site, auth::Member, error::ApiError, guard::Write};

/// Le PC tel que le site le dessine : ses boîtes, et la case de chacun des Pokémon du dresseur.
async fn pc_json(site: &Site, user: i64) -> Result<Map<String, Value>, ApiError> {
    let config = site.app.game_config();
    let settings = &config.pokemon.pc;
    let pc = layout::read(&site.app, user).await?;
    let rows = pc::all(&site.app, user).await?;
    let mut pokemon: Vec<(i64, Value)> = rows
        .iter()
        .filter_map(|row| {
            let pos = *pc.layout.get(&row.individual.id)?;
            let mut json = individual_json(row);
            json.as_object_mut()?.insert("pos".to_owned(), json!(pos));
            Some((pos, json))
        })
        .collect();
    pokemon.sort_by_key(|(pos, _)| *pos);
    Ok(Map::from_iter([
        (
            "slotsPerBox".to_owned(),
            json!(settings.slots_per_box.max(1)),
        ),
        ("columns".to_owned(), json!(settings.columns.max(1))),
        ("maxBoxes".to_owned(), json!(settings.max_boxes.max(1))),
        (
            "boxNameLength".to_owned(),
            json!(settings.box_name_length.max(1)),
        ),
        (
            "nicknameLength".to_owned(),
            json!(settings.nickname_length.max(1)),
        ),
        (
            "boxes".to_owned(),
            pc.boxes
                .iter()
                .map(|b| {
                    json!({
                        "box": b.index,
                        "name": b.name,
                        "custom": b.custom,
                        "defaultName": b.default_name,
                        "archived": b.archived,
                    })
                })
                .collect(),
        ),
        (
            "pokemon".to_owned(),
            pokemon.into_iter().map(|(_, json)| json).collect(),
        ),
    ]))
}

/// `GET /api/me/pc`.
pub async fn view(State(site): State<Site>, member: Member) -> Result<Json<Value>, ApiError> {
    Ok(Json(Value::Object(pc_json(&site, member.id).await?)))
}

/// Un entier au sens de `Number.isInteger(Number(x))` de la v1.
pub(super) fn integer(value: Option<&Value>) -> Option<i64> {
    let n = js_number(value)?;
    #[allow(clippy::cast_possible_truncation)]
    (n.fract() == 0.0 && n.abs() < 9.007_199_254_740_992e15).then_some(n as i64)
}

/// Un entier JSON tel quel (`Number.isInteger(x)` sans conversion) : `null` ou `""` n'en sont pas.
pub(super) fn strict_integer(value: Option<&Value>) -> Option<i64> {
    let n = value?.as_f64()?;
    #[allow(clippy::cast_possible_truncation)]
    (n.fract() == 0.0 && n.abs() < 9.007_199_254_740_992e15).then_some(n as i64)
}

/// Le numéro d'une boîte dans le chemin ; illisible, il ne désigne aucune boîte.
fn box_of(raw: &str) -> i64 {
    integer(Some(&Value::String(raw.to_owned()))).unwrap_or(-1)
}

/// `pokemonIds` : une liste non vide d'entiers (strictement positifs si `positive`), pas plus que le
/// PC n'a de cases. Le rangement de la v1 laissait passer tout entier, refusé ensuite au cas par cas.
pub fn pokemon_ids(
    site: &Site,
    value: Option<&Value>,
    positive: bool,
) -> Result<Vec<i64>, ApiError> {
    let invalid = || ApiError::bad_request("pokemonIds : une liste de Pokémon.");
    let bounds = Bounds::of(&site.app.game_config().pokemon.pc);
    let most = usize::try_from(bounds.max_boxes * bounds.slots_per_box).unwrap_or(usize::MAX);
    let list = value.and_then(Value::as_array).ok_or_else(invalid)?;
    if list.is_empty() || list.len() > most {
        return Err(invalid());
    }
    list.iter()
        .map(|id| strict_integer(Some(id)).filter(|id| !positive || *id > 0))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(invalid)
}

/// `POST /api/me/pc/move` : une case ; l'occupant prend la place qu'on quitte.
pub async fn move_one(
    State(site): State<Site>,
    write: Write<Value>,
) -> Result<Json<Value>, ApiError> {
    let (Some(id), Some(pos)) = (
        integer(write.body.get("pokemonId")),
        integer(write.body.get("pos")),
    ) else {
        return Err(ApiError::bad_request("Déplacement invalide."));
    };
    layout::move_one(&site.app, write.member.id, id, pos).await?;
    view(State(site), write.member).await
}

/// `POST /api/me/pc/move-many` : un lot dans une boîte, qui déborde dans les suivantes.
pub async fn move_many(
    State(site): State<Site>,
    write: Write<Value>,
) -> Result<Json<Value>, ApiError> {
    let ids = pokemon_ids(&site, write.body.get("pokemonIds"), false)
        .map_err(|_| ApiError::bad_request("Rangement invalide."))?;
    let target = strict_integer(write.body.get("box"))
        .ok_or_else(|| ApiError::bad_request("Rangement invalide."))?;
    let moved = layout::move_many(&site.app, write.member.id, &ids, target).await?;
    let mut json = pc_json(&site, write.member.id).await?;
    json.insert("moved".to_owned(), json!(moved));
    // Une seule transaction : aucun autre onglet ne peut déplacer un Pokémon en route.
    json.insert("skipped".to_owned(), json!(0));
    Ok(Json(Value::Object(json)))
}

/// `POST /api/me/pc/sort` : tout le PC rangé par numéro du Pokédex, boîtes archivées exceptées.
pub async fn sort(State(site): State<Site>, write: Write<Value>) -> Result<Json<Value>, ApiError> {
    let moved = layout::sort_by_number(&site.app, write.member.id).await?;
    let mut json = pc_json(&site, write.member.id).await?;
    json.insert("moved".to_owned(), json!(moved));
    Ok(Json(Value::Object(json)))
}

/// `POST /api/me/pc/boxes/:box/move` : la boîte change de rang, avec tout ce qu'elle porte.
pub async fn move_box(
    State(site): State<Site>,
    Path(from): Path<String>,
    write: Write<Value>,
) -> Result<Json<Value>, ApiError> {
    let to = strict_integer(write.body.get("to"))
        .ok_or_else(|| ApiError::bad_request("`to` doit être un numéro de boîte."))?;
    layout::move_box(&site.app, write.member.id, box_of(&from), to).await?;
    view(State(site), write.member).await
}

/// Le texte d'un champ comme `String(x ?? "")` de la v1.
fn text_of(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
    }
}

/// `POST /api/me/pc/boxes/:box/name` : un nom vide rend le nom par défaut.
pub async fn rename_box(
    State(site): State<Site>,
    Path(b): Path<String>,
    write: Write<Value>,
) -> Result<Json<Value>, ApiError> {
    let input = text_of(write.body.get("name"));
    let named = layout::rename_box(&site.app, write.member.id, box_of(&b), &input).await?;
    Ok(Json(json!({ "name": named.name, "custom": named.custom })))
}

/// `POST /api/me/pc/boxes/:box/archive`.
pub async fn archive_box(
    State(site): State<Site>,
    Path(b): Path<String>,
    write: Write<Value>,
) -> Result<Json<Value>, ApiError> {
    let Some(archived) = write.body.get("archived").and_then(Value::as_bool) else {
        return Err(ApiError::bad_request(
            "`archived` doit valoir true ou false.",
        ));
    };
    layout::archive_box(&site.app, write.member.id, box_of(&b), archived).await?;
    view(State(site), write.member).await
}

fn locked_of(body: &Value) -> Result<bool, ApiError> {
    body.get("locked")
        .and_then(Value::as_bool)
        .ok_or_else(|| ApiError::bad_request("locked : true ou false."))
}

/// `POST /api/me/pokemon/:pokemonId/lock` : pose le verrou demandé (il ne bascule pas).
pub async fn lock(
    State(site): State<Site>,
    Path(id): Path<String>,
    write: Write<Value>,
) -> Result<Json<Value>, ApiError> {
    let locked = locked_of(&write.body)?;
    let id = super::throw::positive_id(Some(&Value::String(id)))
        .ok_or_else(|| ApiError::bad_request("pokemonId invalide."))?;
    if layout::set_lock(&site.app, write.member.id, &[id], locked)
        .await?
        .is_empty()
    {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            format!("Le Pokémon #{id} n'est pas dans ta boîte."),
        ));
    }
    Ok(Json(json!({ "id": id, "locked": locked })))
}

/// `POST /api/me/pokemon/lock-many` : le même verrou sur plusieurs Pokémon (bilan du parc).
pub async fn lock_many(
    State(site): State<Site>,
    write: Write<Value>,
) -> Result<Json<Value>, ApiError> {
    let ids = pokemon_ids(&site, write.body.get("pokemonIds"), true)?;
    let locked = locked_of(&write.body)?;
    let touched = layout::set_lock(&site.app, write.member.id, &ids, locked).await?;
    let distinct = ids.iter().collect::<std::collections::BTreeSet<_>>().len();
    Ok(Json(json!({
        "locked": locked,
        "changed": touched.len(),
        "skipped": distinct - touched.len(),
    })))
}

/// `POST /api/me/pokemon/:pokemonId/nickname` : vide, il perd son surnom.
pub async fn nickname(
    State(site): State<Site>,
    Path(raw): Path<String>,
    write: Write<Value>,
) -> Result<Json<Value>, ApiError> {
    let id = integer(Some(&Value::String(raw))).unwrap_or(0);
    let input = text_of(write.body.get("nickname"));
    match pc::rename(&site.app, write.member.id, id, &input).await {
        Ok(renamed) => Ok(Json(json!({ "nickname": renamed.individual.nickname }))),
        // Le texte du site v1, sans l'emoji de Discord.
        Err(UseCaseError::Refused(_)) => Err(ApiError::refused(not_yours(id))),
        Err(error) => Err(error.into()),
    }
}
