//! L'éclosion : revendiquée sur le statut de l'œuf, puis le bébé entre en boîte, avec les paliers de
//! starter et le Charme Chroma qu'il complète, dans une transaction (la v1 remettait l'œuf à couver
//! si le crédit échouait ; ici, rien n'est écrit). Le message qui franchit le seuil et le balayage
//! peuvent arriver ensemble : un seul fait naître le bébé.

use super::*;

/// Un bébé né d'un œuf.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hatched {
    pub user: i64,
    pub egg: i64,
    pub pokemon: i64,
    pub species: &'static Species,
    pub shiny: bool,
    pub sex: Option<Sex>,
    pub form: Option<&'static str>,
    pub starters: Vec<starter::Reward>,
    pub charms: Vec<u8>,
}

/// Fait éclore l'œuf `id` ; `None` : déjà éclos, ou inconnu.
pub async fn hatch(
    app: &App,
    id: i64,
    rng: &mut (impl Rng + Send),
) -> Result<Option<Hatched>, DbError> {
    let mut tx = app.db.writer().begin().await?;
    let hatched = hatch_in(&mut tx, app, id, rng).await?;
    tx.commit().await?;
    if let Some(born) = &hatched {
        tracing::info!(
            user = born.user,
            egg = born.egg,
            species = born.species.name,
            shiny = born.shiny,
            "egg hatched"
        );
    }
    Ok(hatched)
}

async fn hatch_in(
    tx: &mut Conn,
    app: &App,
    id: i64,
    rng: &mut (impl Rng + Send),
) -> Result<Option<Hatched>, DbError> {
    let config = app.game_config();
    let generation = super::super::generation(app);
    let now_ms = app.clock.now().as_millisecond();
    let Some(egg) = store::claim_hatch(tx, id, now_ms).await? else {
        return Ok(None);
    };
    let Some(species) = species_of(egg.species) else {
        // Une espèce que les données ne connaissent plus : l'œuf reste éclos, sans bébé, plutôt
        // que de revenir à chaque passage.
        tracing::error!(
            egg = id,
            species = egg.species,
            "an egg of an unknown species"
        );
        return Ok(None);
    };
    // Les chances d'une apparition sauvage, multipliées par parent shiny, et par le Charme Chroma
    // de son dresseur s'il porte celui de la génération du bébé.
    let held = charms::held(tx, &config, egg.user).await?;
    let factor = rules::shiny_factor(
        &config.pokemon,
        u8::try_from(egg.shiny_parents).unwrap_or(2),
    ) * capture::charm_factor(&config.pokemon, species, &held);
    let shiny = rules::hatches_shiny(&config.pokemon, factor, rng.random());
    let sex = species.roll_sex(rng);
    let form = species.roll_form(generation, rng);
    let pokemon = collection::insert(
        tx,
        &NewOwned {
            user: egg.user,
            species: i64::from(species.id),
            shiny,
            sex: sex.map(Sex::code),
            form,
            ball: None,
            origin: "oeuf",
            locked: locked_by_default(&config.pokemon, species, shiny),
            obtained_at: now_ms,
        },
    )
    .await?;
    store::set_pokemon(tx, id, pokemon).await?;
    let starters = starter::check(tx, &config, generation, egg.user, now_ms, rng).await?;
    let charms = charms::check(tx, &config, generation, egg.user, now_ms).await?;
    Ok(Some(Hatched {
        user: egg.user,
        egg: id,
        pokemon,
        species,
        shiny,
        sex,
        form,
        starters,
        charms,
    }))
}

/// Un message de plus pour l'œuf de `user`, et l'éclosion si c'était le dernier qui manquait (ou si
/// son échéance est passée).
pub async fn on_message(
    app: &App,
    user: i64,
    rng: &mut (impl Rng + Send),
) -> Result<Option<Hatched>, DbError> {
    let now_ms = app.clock.now().as_millisecond();
    let due = {
        let mut conn = app.db.writer().acquire().await?;
        store::count_message(&mut conn, user, now_ms).await?
    };
    match due {
        Some(id) => hatch(app, id, rng).await,
        None => Ok(None),
    }
}

/// Les œufs dont l'échéance est passée éclosent, même si leur propriétaire se tait.
pub async fn hatch_due(app: &App, rng: &mut (impl Rng + Send)) -> Result<Vec<Hatched>, DbError> {
    let now_ms = app.clock.now().as_millisecond();
    let due = {
        let mut conn = app.db.reader().acquire().await?;
        store::due(&mut conn, now_ms).await?
    };
    let mut born = Vec::new();
    // Un œuf qui échoue n'empêche pas les suivants d'éclore : il retentera à la minute d'après.
    for id in due {
        match hatch(app, id, rng).await {
            Ok(Some(hatched)) => born.push(hatched),
            Ok(None) => {}
            Err(error) => tracing::error!(?error, egg = id, "hatching an egg failed"),
        }
    }
    Ok(born)
}

/// L'annonce dans le salon des apparitions, au mieux : un bébé né sans annonce reste un bébé né.
/// Les paliers de starter et les charmes qu'il a complétés s'annoncent à sa suite.
pub async fn announce(app: &App, outbox: &dyn Outbox, hatched: &Hatched) {
    if let Some(channel) = super::super::spawn::channel(app) {
        let name = display_name(hatched.species, hatched.shiny, hatched.sex, hatched.form);
        let text = rules::hatched(hatched.user, &name, hatched.shiny);
        if let Err(error) = outbox.post(channel, text, vec![hatched.user]).await {
            tracing::warn!(%error, egg = hatched.egg, "announcing a hatch failed");
        }
    }
    starter::announce(app, outbox, hatched.user, &hatched.starters).await;
    charms::announce(app, outbox, hatched.user, &hatched.charms).await;
}

/// Le balayage des éclosions, chaque minute jusqu'à l'arrêt.
pub async fn run(app: App, outbox: Arc<dyn Outbox>, mut shutdown: watch::Receiver<bool>) {
    loop {
        match hatch_due(&app, &mut App::rng()).await {
            Ok(born) => {
                for hatched in &born {
                    announce(&app, &*outbox, hatched).await;
                }
            }
            Err(error) => tracing::error!(?error, "egg hatch sweep failed"),
        }
        tokio::select! {
            () = tokio::time::sleep(TICK) => {}
            _ = shutdown.wait_for(|stop| *stop) => return,
        }
    }
}
