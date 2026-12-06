//! Les espèces et le catalogue : `/api/species`, `/api/species/:id`, `/api/catalogue` (publiques) et
//! `/api/me/lineage/:id` (la fiche d'une espèce pour le dresseur connecté).

use axum::{
    Json,
    extract::{Path, State},
};
use pcr_app::pokemon::{self as game, sheet};
use pcr_core::{
    config::Pokemon,
    pokemon::{
        capture, display, items, lineage,
        rarity::{Rarity, rarity_of},
        sell,
        species::{self, Species},
        throw,
        weights::{Draw, Obtention},
    },
};
use serde_json::{Map, Value, json};

use crate::{Site, auth::Member, error::ApiError};

const RARITIES: [Rarity; 5] = [
    Rarity::Common,
    Rarity::Uncommon,
    Rarity::Rare,
    Rarity::VeryRare,
    Rarity::Legendary,
];

/// Une espèce telle que le site la montre ; les chiffres sont ceux des tirages.
pub fn species_json(
    config: &Pokemon,
    draw: &Draw<'_>,
    generation: u8,
    species: &'static Species,
) -> Value {
    let rarity = rarity_of(species, config);
    json!({
        "id": species.id,
        "name": species.name,
        "generation": species.generation,
        "types": species.types,
        "stage": species.stage,
        "rarity": rarity.key(),
        "rarityLabel": rarity.label(),
        "legendary": species.is_legendary(),
        "baby": species.baby,
        "genderless": species.is_genderless(),
        "femaleShare": species.female_share(),
        // Le taux effectif (plancher compris) : c'est celui que le site affiche.
        "catchRate": capture::effective_catch_rate(&config.capture, u32::from(species.catch_rate)),
        "obtention": draw.obtention(species).key(),
        // Pour une espèce à 🔒 : de quoi elle évolue et avec quel objet, comme la fiche Discord.
        "obtainedBy": (draw.obtention(species) == Obtention::Evolution)
            .then(|| lineage::evolution_hint(species, generation, config))
            .flatten(),
        "sellValue": sell::pokemon_price(config, species, false),
        "sellValueShiny": sell::pokemon_price(config, species, true),
        "evolvesFrom": species
            .evolves_from
            .and_then(|id| species::available(id, generation))
            .map(|parent| parent.id),
        "evolvesInto": lineage::targets(species, generation)
            .iter()
            .map(|target| target.id)
            .collect::<Vec<_>>(),
        "sprite": species.sprite_url(false, None),
        "spriteShiny": species.sprite_url(true, None),
        "icon": species.icon_url(false, None),
        "iconShiny": species.icon_url(true, None),
    })
}

/// `GET /api/species`.
pub async fn list(State(site): State<Site>) -> Json<Value> {
    let config = site.app.game_config();
    let generation = game::generation(&site.app);
    let draw = Draw::new(&config.pokemon, generation);
    Json(json!({
        "generation": generation,
        // Les raretés dans leur ordre, du commun au légendaire : les filtres du site les proposent
        // ainsi.
        "rarities": RARITIES
            .iter()
            .map(|rarity| json!({ "key": rarity.key(), "label": rarity.label() }))
            .collect::<Vec<_>>(),
        "species": species::all(generation)
            .map(|species| species_json(&config.pokemon, &draw, generation, species))
            .collect::<Vec<_>>(),
    }))
}

/// Une espèce jouable désignée dans l'adresse.
pub fn available(app: &pcr_app::App, id: &str) -> Result<&'static Species, ApiError> {
    id.parse::<u16>()
        .ok()
        .and_then(|id| species::available(id, game::generation(app)))
        .ok_or_else(|| ApiError::not_found_with("Espèce inconnue."))
}

/// `GET /api/species/:speciesId`.
pub async fn one(
    State(site): State<Site>,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let species = available(&site.app, &id)?;
    let config = site.app.game_config();
    let generation = game::generation(&site.app);
    let draw = Draw::new(&config.pokemon, generation);
    let mut body = species_json(&config.pokemon, &draw, generation, species);
    body["chain"] = json!(
        lineage::chain(species, generation)
            .iter()
            .map(|link| link.id)
            .collect::<Vec<_>>()
    );
    Ok(Json(body))
}

/// `GET /api/catalogue` : les noms et images des balls et des objets, et les couleurs des types.
pub async fn catalogue(State(site): State<Site>) -> Json<Value> {
    let config = site.app.game_config();
    let pokemon = &config.pokemon;
    let ball = |key: &str, label: &str, emoji: &str, sprite: &str| json!({ "key": key, "label": label, "emoji": emoji, "image": items::image_url(Some(sprite)) });
    let mut balls: Vec<Value> = pokemon
        .capture
        .balls
        .entries()
        .iter()
        .map(|(key, b)| ball(key, &b.label, &b.emoji, &b.sprite))
        .collect();
    balls.extend(
        throw::open_specials(pokemon, game::generation(&site.app))
            .map(|(key, b)| ball(key, &b.label, &b.emoji, &b.sprite)),
    );
    let safari = &pokemon.safari.ball;
    balls.push(ball("safari", &safari.label, &safari.emoji, &safari.sprite));
    let types: Map<String, Value> = display::types()
        .filter_map(|name| {
            let color = display::type_color(name)?;
            Some((name.to_owned(), json!(format!("#{color:06x}"))))
        })
        .collect();
    Json(json!({
        "balls": balls,
        "types": types,
        "items": items::all(pokemon)
            .map(|item| json!({
                "key": item.key,
                "label": item.label,
                "emoji": item.emoji,
                "image": items::image_url(item.sprite),
                "description": item.item.description,
            }))
            .collect::<Vec<_>>(),
    }))
}

/// `GET /api/me/lineage/:speciesId` : la lignée et ce que le dresseur en a, ses formes et ses
/// sexes. Formes et sexes valent `null` sans objet ou sur une lecture ratée : le site omet la ligne.
pub async fn mine(
    State(site): State<Site>,
    member: Member,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let species = available(&site.app, &id)?;
    let sheet = sheet::for_species(&site.app, member.id, &species.id.to_string()).await?;
    let owned = sheet.owned.as_ref().ok_or_else(ApiError::internal)?;
    let lineage: Vec<Value> = sheet
        .chain
        .iter()
        .map(|link| {
            let mine = owned.get(&link.species.id).copied().unwrap_or_default();
            json!({
                "speciesId": link.species.id,
                "stage": link.species.stage,
                "owned": { "normal": mine.normal, "shiny": mine.shiny },
            })
        })
        .collect();
    let forms = sheet.forms.as_ref().map(|owned| {
        species
            .forms_in(sheet.generation)
            .map(|form| {
                json!({
                    "key": form.key,
                    "name": form.name,
                    "icon": species.icon_url(false, Some(form.key)),
                    "owned": owned.iter().any(|key| key == form.key),
                })
            })
            .collect::<Vec<_>>()
    });
    let sexes = sheet.sexes.as_ref().map(|owned| {
        species
            .possible_sexes()
            .into_iter()
            .map(|sex| json!({ "sex": sex.code(), "owned": owned.contains(&sex) }))
            .collect::<Vec<_>>()
    });
    Ok(Json(
        json!({ "lineage": lineage, "forms": forms, "sexes": sexes }),
    ))
}
