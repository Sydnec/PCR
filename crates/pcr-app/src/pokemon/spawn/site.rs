//! Ce que l'onglet Capture du site montre : l'apparition du salon (ou la touche d'une pêche) vue par
//! un dresseur, avec les mêmes chances, prix et balls en poche que les boutons Discord, la dernière
//! apparition finie, la pause d'un parc et les objets au sol. Une lecture secondaire ratée (charmes,
//! balls de la boutique, lignée) tait sa partie plutôt que de faire échouer la page.

use pcr_core::{
    config::GameConfig,
    pokemon::{
        capture, items as catalogue,
        species::{self, Species},
        throw as rules,
    },
};
use pcr_db::{
    DbError,
    pokemon::{
        drops::{self, Open},
        items,
        spawn::{self as spawns, Spawn, Throw},
        units,
    },
};

use crate::{
    App,
    pokemon::{
        charms,
        sheet::{self, Sheet},
        throw::panel::{in_pocket, personal_price},
    },
};

/// Le Charme Chroma d'une apparition qui brille pour ses porteurs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Charm {
    pub label: String,
    pub emoji: String,
    pub sprite: Option<String>,
    /// Le visiteur le porte : il voit le Pokémon briller, comme il l'attraperait.
    pub mine: bool,
}

/// Une ball ordinaire contre cette apparition, pour ce dresseur.
#[derive(Debug, Clone, PartialEq)]
pub struct SeenBall {
    pub key: &'static str,
    pub label: String,
    pub emoji: String,
    pub sprite: String,
    /// Son prix pour ce dresseur (celui de la Master Ball monte à chaque achat).
    pub price: i64,
    pub probability: f64,
    pub guaranteed: bool,
    /// En poche : elles partent avant les points.
    pub free: i64,
}

/// Une ball de la boutique : celles achetées avant l'apparition servent (`eligible`).
#[derive(Debug, Clone, PartialEq)]
pub struct SeenSpecial {
    pub key: &'static str,
    pub label: String,
    pub emoji: String,
    pub sprite: String,
    pub probability: f64,
    pub held: i64,
    pub eligible: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    pub spawn: Spawn,
    pub species: &'static Species,
    pub charm: Option<Charm>,
    pub sheet: Sheet,
    pub balls: Vec<SeenBall>,
    pub specials: Vec<SeenSpecial>,
    pub throws: Vec<Throw>,
}

/// L'apparition `spawn` vue par `user` ; `None` pour une espèce hors des données.
pub async fn seen(app: &App, user: i64, spawn: Spawn) -> Result<Option<Seen>, DbError> {
    let config = app.game_config();
    let generation = super::super::generation(app);
    let Some(species) = u16::try_from(spawn.species_id).ok().and_then(species::get) else {
        return Ok(None);
    };
    let catch_rate = u32::try_from(spawn.catch_rate).unwrap_or_default();
    let mut conn = app.db.reader().acquire().await?;
    let throws = spawns::recent_throws(
        &mut conn,
        spawn.id,
        i64::from(config.pokemon.spawn.throw_log_size),
    )
    .await?;
    let inventory = items::inventory(&mut conn, user).await?;
    let held_charms = charms::held(&mut conn, &config, user)
        .await
        .inspect_err(|error| tracing::warn!(?error, "reading shiny charms failed"))
        .unwrap_or_default();
    let charm = charm(&config, species, &spawn, &held_charms);
    let shiny = spawn.is_shiny || charm.as_ref().is_some_and(|charm| charm.mine);
    let mut balls = Vec::new();
    for chance in capture::probabilities_by_ball(&config.pokemon.capture, catch_rate) {
        balls.push(SeenBall {
            key: chance.key,
            label: chance.ball.label.clone(),
            emoji: chance.ball.emoji.clone(),
            sprite: chance.ball.sprite.clone(),
            price: personal_price(&mut conn, user, chance.key, chance.ball).await?,
            probability: chance.probability,
            guaranteed: chance.ball.guaranteed == Some(true),
            free: in_pocket(&config, &inventory, chance.key),
        });
    }
    let units = units::counts(&mut conn, user, spawn.spawned_at)
        .await
        .inspect_err(|error| tracing::warn!(?error, "reading special balls failed"))
        .unwrap_or_default();
    let specials = rules::open_specials(&config.pokemon, generation)
        .filter_map(|(key, ball)| {
            let mine = units.iter().find(|row| row.ball == key);
            let special = rules::ball(&config.pokemon, generation, key)?;
            Some(SeenSpecial {
                key,
                label: ball.label.clone(),
                emoji: ball.emoji.clone(),
                sprite: ball.sprite.clone(),
                probability: special.probability(
                    &config.pokemon,
                    catch_rate,
                    spawn.fished,
                    species.id,
                ),
                held: mine.map_or(0, |row| row.held),
                eligible: mine.map_or(0, |row| row.eligible),
            })
        })
        .collect();
    let sheet = sheet::read(
        app,
        &mut conn,
        user,
        species,
        shiny,
        catch_rate,
        spawn.form.clone(),
    )
    .await;
    Ok(Some(Seen {
        spawn,
        species,
        charm,
        sheet,
        balls,
        specials,
        throws,
    }))
}

fn charm(config: &GameConfig, species: &Species, spawn: &Spawn, held: &[u8]) -> Option<Charm> {
    if !spawn.charm_shiny {
        return None;
    }
    let item = catalogue::charm_item(&config.pokemon, species.generation)?;
    Some(Charm {
        label: item.label.to_owned(),
        emoji: item.emoji.to_owned(),
        sprite: item.sprite.map(str::to_owned),
        mine: capture::charm_factor(&config.pokemon, species, held) > 1.0,
    })
}

/// Le salon pour l'onglet Capture.
#[derive(Debug, Clone, PartialEq)]
pub struct Board {
    pub active: Option<Spawn>,
    pub last: Option<Spawn>,
    /// La fin de la pause des apparitions (un parc occupe le salon), si elle court encore.
    pub paused_until: Option<i64>,
    pub drops: Vec<Open>,
}

pub async fn board(app: &App, user: i64) -> Result<Board, DbError> {
    let now_ms = app.clock.now_ms();
    let mut conn = app.db.reader().acquire().await?;
    let state = spawns::state(&mut conn).await?;
    Ok(Board {
        active: spawns::active(&mut conn).await?,
        last: spawns::last_ended(&mut conn).await?,
        paused_until: Some(state.paused_until).filter(|until| *until > now_ms),
        drops: drops::open_for(&mut conn, user).await?,
    })
}
