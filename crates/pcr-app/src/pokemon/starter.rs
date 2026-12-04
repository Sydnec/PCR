//! Le starter de génération côté cas d'usage : ce que montre le panneau, le choix (revendication,
//! stade 1, paliers déjà atteints et Charme Chroma, en une transaction), la vérification des paliers
//! dans la transaction de chaque arrivée en boîte, le rattrapage du démarrage et l'annonce des
//! paliers dans le salon des apparitions, après le commit.

use std::collections::BTreeSet;

use pcr_core::{
    config::{GameConfig, Pokemon},
    pokemon::{
        locked_by_default,
        species::{self, Sex, Species},
        starter::{self as rules, Progress, Tier},
    },
};
use pcr_db::{
    Conn, DbError,
    pokemon::{
        collection::{self, NewOwned},
        starter as starters,
    },
};
use rand::Rng;

use super::charms;
use crate::{App, error::UseCaseError, outbox::Outbox};

/// Un palier donné.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reward {
    pub generation: u8,
    pub percent: u32,
    pub species: &'static Species,
    pub shiny: bool,
}

/// Un palier dans le panneau : ce qu'il donnera (rien si la lignée est trop courte), et son état.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TierView {
    pub tier: Tier,
    pub reward: Option<&'static Species>,
    pub given: bool,
    pub reached: bool,
}

/// Une génération qui propose un starter, telle que le dresseur la voit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenerationView {
    pub generation: u8,
    pub choices: Vec<&'static Species>,
    /// Son starter, s'il a choisi.
    pub chosen: Option<&'static Species>,
    pub progress: Progress,
    pub tiers: Vec<TierView>,
}

/// Une génération ouverte propose-t-elle un starter ? Mon aventure n'en montre le bouton qu'alors.
pub fn open(app: &App) -> bool {
    !rules::generations(&app.game_config().pokemon, super::generation(app)).is_empty()
}

/// Rien à choisir encore : quand le choix arrivera.
pub fn none_open(app: &App) -> String {
    rules::none_open(&app.game_config().pokemon, super::generation(app))
}

/// Les générations ouvertes qui proposent un starter, pour `user`.
pub async fn view(app: &App, user: i64) -> Result<Vec<GenerationView>, DbError> {
    let config = app.game_config();
    let config = &config.pokemon;
    let active = super::generation(app);
    let mut conn = app.db.reader().acquire().await?;
    let chosen = starters::of(&mut conn, user).await?;
    let owned = owned(&mut conn, user).await?;
    let tiers = rules::tiers(config);
    let mut views = Vec::new();
    for generation in rules::generations(config, active) {
        let starter = chosen
            .iter()
            .find(|c| c.generation == i64::from(generation))
            .and_then(|c| u16::try_from(c.species).ok())
            .and_then(species::get);
        let progress = Progress::of(generation, &owned);
        let given: BTreeSet<i64> = match starter {
            Some(_) => starters::given(&mut conn, user, i64::from(generation))
                .await?
                .into_iter()
                .collect(),
            None => BTreeSet::new(),
        };
        views.push(GenerationView {
            generation,
            choices: rules::choices(config, generation),
            chosen: starter,
            progress,
            tiers: starter
                .map(|starter| {
                    tiers
                        .iter()
                        .map(|tier| TierView {
                            tier: *tier,
                            reward: rules::lineage_at(starter, tier.stage),
                            given: given.contains(&i64::from(tier.percent)),
                            reached: progress.reached(tier.percent),
                        })
                        .collect()
                })
                .unwrap_or_default(),
        });
    }
    Ok(views)
}

/// Le starter qu'on s'apprête à choisir : sa génération, ou le refus qui empêche le choix.
pub async fn ask(
    app: &App,
    user: i64,
    species: u16,
) -> Result<(u8, &'static Species), UseCaseError> {
    let config = app.game_config();
    let (generation, starter) = offer(&config.pokemon, super::generation(app), species)?;
    let mut conn = app.db.reader().acquire().await.map_err(DbError::from)?;
    if let Some(name) = already(&mut conn, user, generation).await? {
        return Err(UseCaseError::refused(rules::already_chosen(
            name, generation,
        )));
    }
    Ok((generation, starter))
}

/// Un choix fait.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chosen {
    pub generation: u8,
    pub species: &'static Species,
    /// Les paliers que le Pokédex avait déjà atteints, donnés aussitôt.
    pub rewards: Vec<Reward>,
    /// Les Charmes Chroma que ces arrivées ont complétés.
    pub charms: Vec<u8>,
}

/// Choisit `species` pour `user`, définitivement : la revendication, le stade 1, les paliers déjà
/// atteints et le Charme Chroma tiennent dans une transaction. Deux clics simultanés n'en donnent
/// qu'un : le second voit la revendication du premier.
pub async fn choose(
    app: &App,
    user: i64,
    species: u16,
    rng: &mut (impl Rng + Send),
) -> Result<Chosen, UseCaseError> {
    let config = app.game_config();
    let active = super::generation(app);
    let (generation, starter) = offer(&config.pokemon, active, species)?;
    let now_ms = app.clock.now().as_millisecond();
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    if !starters::claim(
        &mut tx,
        user,
        i64::from(generation),
        i64::from(starter.id),
        now_ms,
    )
    .await?
    {
        let name = already(&mut tx, user, generation)
            .await?
            .unwrap_or("un starter");
        return Err(UseCaseError::refused(rules::already_chosen(
            name, generation,
        )));
    }
    give(
        &mut tx,
        &config.pokemon,
        active,
        user,
        starter,
        false,
        now_ms,
        rng,
    )
    .await?;
    let rewards = check(&mut tx, &config, active, user, now_ms, rng).await?;
    let charms = charms::check(&mut tx, &config, active, user, now_ms).await?;
    tx.commit().await.map_err(DbError::from)?;
    tracing::info!(user, generation, species = starter.name, "starter chosen");
    Ok(Chosen {
        generation,
        species: starter,
        rewards,
        charms,
    })
}

/// Le starter proposé par une génération ouverte, revalidé (le bouton a pu rester ouvert).
fn offer(
    config: &Pokemon,
    active: u8,
    species: u16,
) -> Result<(u8, &'static Species), UseCaseError> {
    let generation = rules::generation_of(config, active, species)
        .ok_or_else(|| UseCaseError::refused(rules::NOT_OFFERED))?;
    let starter = species::get(species).ok_or_else(|| UseCaseError::refused(rules::NOT_OFFERED))?;
    Ok((generation, starter))
}

/// Le nom du starter déjà choisi pour `generation`, s'il y en a un.
async fn already(
    conn: &mut Conn,
    user: i64,
    generation: u8,
) -> Result<Option<&'static str>, DbError> {
    Ok(starters::of(conn, user)
        .await?
        .into_iter()
        .find(|c| c.generation == i64::from(generation))
        .map(|c| {
            u16::try_from(c.species)
                .ok()
                .and_then(species::get)
                .map_or("un starter", |s| s.name)
        }))
}

async fn owned(conn: &mut Conn, user: i64) -> Result<BTreeSet<u16>, DbError> {
    Ok(collection::species(conn, user)
        .await?
        .into_iter()
        .filter_map(|id| u16::try_from(id).ok())
        .collect())
}

/// Un starter ou une récompense rejoint la boîte (origine « starter », sans ball).
#[allow(clippy::too_many_arguments)] // Un individu : à qui, quelle espèce, shiny, quand, son tirage.
async fn give(
    conn: &mut Conn,
    config: &Pokemon,
    active: u8,
    user: i64,
    species: &'static Species,
    shiny: bool,
    now_ms: i64,
    rng: &mut (impl Rng + ?Sized),
) -> Result<i64, DbError> {
    let sex = species.roll_sex(rng).map(Sex::code);
    let form = species.roll_form(active, rng);
    collection::insert(
        conn,
        &NewOwned {
            user,
            species: i64::from(species.id),
            shiny,
            sex,
            form,
            ball: None,
            origin: "starter",
            locked: locked_by_default(config, species, shiny),
            obtained_at: now_ms,
        },
    )
    .await
}

/// Donne à `user`, dans la transaction ouverte, les paliers de ses starters que son Pokédex a
/// atteints et qu'il n'a pas reçus. À appeler après chaque arrivée en boîte : sûr à rappeler, chaque
/// palier se revendique avant son don. Une récompense est une espèce de plus au Pokédex, qui peut
/// atteindre le palier suivant : on relit jusqu'à ce que plus rien ne soit dû.
pub(crate) async fn check(
    conn: &mut Conn,
    config: &GameConfig,
    active: u8,
    user: i64,
    now_ms: i64,
    rng: &mut (impl Rng + ?Sized),
) -> Result<Vec<Reward>, DbError> {
    let config = &config.pokemon;
    let tiers = rules::tiers(config);
    let mut rewards = Vec::new();
    if tiers.is_empty() {
        return Ok(rewards);
    }
    for chosen in starters::of(conn, user).await? {
        let Some(generation) = u8::try_from(chosen.generation)
            .ok()
            .filter(|g| *g <= active)
        else {
            continue;
        };
        let Some(starter) = u16::try_from(chosen.species).ok().and_then(species::get) else {
            continue;
        };
        // Au plus un passage par palier, plus celui qui constate qu'il n'y a plus rien.
        for _ in 0..=tiers.len() {
            let progress = Progress::of(generation, &owned(conn, user).await?);
            let given: BTreeSet<u32> = starters::given(conn, user, chosen.generation)
                .await?
                .into_iter()
                .filter_map(|percent| u32::try_from(percent).ok())
                .collect();
            let mut gave = false;
            for tier in rules::due(&tiers, progress, &given) {
                let Some(target) = rules::lineage_at(starter, tier.stage) else {
                    tracing::warn!(
                        starter = starter.name,
                        stage = tier.stage,
                        "starter tier without species"
                    );
                    continue;
                };
                let percent = i64::from(tier.percent);
                if !starters::claim_tier(conn, user, chosen.generation, percent, now_ms).await? {
                    continue;
                }
                give(conn, config, active, user, target, tier.shiny, now_ms, rng).await?;
                rewards.push(Reward {
                    generation,
                    percent: tier.percent,
                    species: target,
                    shiny: tier.shiny,
                });
                gave = true;
            }
            if !gave {
                break;
            }
        }
    }
    Ok(rewards)
}

/// Ce que le rattrapage a donné à un dresseur, à annoncer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repaired {
    pub user: i64,
    pub rewards: Vec<Reward>,
    pub charms: Vec<u8>,
}

/// Au démarrage : le stade 1 qu'une coupure aurait laissé sans don (un starter reçu ne quitte
/// jamais la boîte, le dernier exemplaire d'une espèce reste : qui n'en a aucun ne l'a jamais reçu),
/// puis les paliers dus. Une transaction par starter : une panne n'empêche pas les autres.
pub async fn repair(app: &App, rng: &mut (impl Rng + Send)) -> Result<Vec<Repaired>, DbError> {
    let config = app.game_config();
    let active = super::generation(app);
    let chosen = {
        let mut conn = app.db.reader().acquire().await?;
        starters::all(&mut conn).await?
    };
    let mut repaired = Vec::new();
    for starter in chosen {
        let Some(species) = u16::try_from(starter.species).ok().and_then(species::get) else {
            continue;
        };
        let now_ms = app.clock.now().as_millisecond();
        let user = starter.user;
        let mut tx = app.db.writer().begin().await?;
        if !owned(&mut tx, user).await?.contains(&species.id) {
            give(
                &mut tx,
                &config.pokemon,
                active,
                user,
                species,
                false,
                now_ms,
                rng,
            )
            .await?;
            tracing::info!(user, species = species.name, "starter stage 1 repaired");
        }
        let rewards = check(&mut tx, &config, active, user, now_ms, rng).await?;
        let charms = charms::check(&mut tx, &config, active, user, now_ms).await?;
        tx.commit().await?;
        if !rewards.is_empty() || !charms.is_empty() {
            repaired.push(Repaired {
                user,
                rewards,
                charms,
            });
        }
    }
    Ok(repaired)
}

/// Annonce les paliers que `user` vient de recevoir, dans le salon des apparitions (seul lui est
/// mentionné). Une annonce perdue ne reprend pas le Pokémon : elle est journalisée.
pub async fn announce(app: &App, outbox: &dyn Outbox, user: i64, rewards: &[Reward]) {
    for reward in rewards {
        tracing::info!(
            user,
            generation = reward.generation,
            percent = reward.percent,
            species = reward.species.name,
            shiny = reward.shiny,
            "starter tier granted"
        );
    }
    let Some(channel) = super::spawn::channel(app) else {
        return;
    };
    for reward in rewards {
        let text = rules::announcement(
            user,
            reward.generation,
            reward.percent,
            reward.species.name,
            reward.shiny,
        );
        if let Err(error) = outbox.post(channel, text, vec![user]).await {
            tracing::warn!(%error, user, percent = reward.percent, "announcing a starter tier failed");
        }
    }
}

#[cfg(test)]
mod tests;
