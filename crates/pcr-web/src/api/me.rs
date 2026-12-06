//! `GET /api/me` : le visiteur connecté, son solde, ses balls, son œuf, et si la boutique est ouverte.

use axum::{Json, extract::State};
use pcr_app::pokemon::{self, eggs::EggView, items::BallStock};
use pcr_core::pokemon::{eggs, throw};
use serde_json::{Value, json};

use super::types;
use crate::{Site, auth::Member, error::ApiError};

pub async fn me(State(site): State<Site>, member: Member) -> Result<Json<Value>, ApiError> {
    let app = &site.app;
    let balance = pcr_app::points::summary(app, member.id).await?.balance;
    let balls = pokemon::items::ball_stock(app, member.id).await?;
    let egg = pokemon::eggs::view(app, member.id).await?;
    let config = app.game_config();
    // La boutique n'a des balls en vente qu'une fois leur génération ouverte ; l'onglet n'apparaît
    // pas avant.
    let shop = throw::open_specials(&config.pokemon, pokemon::generation(app))
        .next()
        .is_some();
    Ok(Json(types::value(&types::Me {
        user: user_of(&member),
        balance,
        balls: balls.iter().map(ball_of).collect(),
        egg: egg.map(|egg| egg_json(&config.pokemon, &egg)),
        shop,
    })))
}

pub fn user_of(member: &Member) -> types::User {
    types::User {
        id: member.id.to_string(),
        username: member.username.clone(),
        avatar: member.avatar.clone(),
        admin: member.admin,
    }
}

pub fn ball_of(ball: &BallStock) -> types::Ball {
    types::Ball {
        key: ball.key.to_owned(),
        label: ball.label.clone(),
        emoji: ball.emoji.clone(),
        image: ball.image.clone(),
        count: ball.count,
    }
}

/// L'œuf en couvaison, avec les facteurs de shiny que le tirage utilisera.
pub fn egg_json(config: &pcr_core::config::Pokemon, view: &EggView) -> Value {
    let egg = &view.egg;
    let shiny_parents = u8::try_from(egg.shiny_parents).unwrap_or(0);
    json!({
        "id": egg.id,
        "speciesId": egg.species,
        "fatherSpeciesId": egg.father_species,
        "motherSpeciesId": egg.mother_species,
        "messages": egg.messages,
        "hatchMessages": egg.hatch_messages,
        "laidAt": egg.laid_at,
        "hatchAt": egg.hatch_at,
        "shinyParents": shiny_parents,
        "shinyFactor": eggs::shiny_factor(config, shiny_parents),
        "charmFactor": view.charm,
    })
}
