//! L'acceptation : tout se vérifie d'abord (soldes, objets, limites de détention, Pokémon libres de
//! partir), puis tout s'écrit, dans **une** transaction. La v1 retirait, livrait et compensait en
//! cascade ; ici, rien n'est écrit tant qu'un côté manque, et une panne rend tout à l'identique.
//! Ce qui manque à l'initiateur fait échouer l'offre ; ce qui manque à celui qui accepte une offre
//! ouverte à tous la laisse aux autres.

use pcr_core::pokemon::{
    bag::DISABLED,
    species,
    trades::{self as rules, Creature, Side, Status, Trade},
};
use pcr_db::{
    Conn, DbError,
    pokemon::{pc::Individual, trades as store},
    public_messages,
    stats::{Counter, UserColumn},
};
use rand::Rng;

mod sides;

use self::sides::{Taken, cap_reason, check, credit, debit};
use super::{MESSAGE, open, settle_open_error, species_name, trade_of};
use crate::{
    App,
    error::UseCaseError,
    pokemon::{charms, starter},
};

/// Un menu Discord n'a pas plus de vingt-cinq options : les plus récents.
const CHOICES: i64 = 25;

/// Ce qu'un dresseur a gagné à recevoir un Pokémon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arrival {
    pub user: i64,
    pub starters: Vec<starter::Reward>,
    pub charms: Vec<u8>,
}

/// Un échange effectué.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Done {
    /// L'offre relue, avec les individus qui ont vraiment changé de main.
    pub trade: Trade,
    pub arrivals: Vec<Arrival>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Accepted {
    Done(Done),
    /// L'offre demande un Pokémon sans le désigner : celui qui accepte le choisit d'abord.
    Choose {
        species: u16,
        choices: Vec<Creature>,
    },
    /// Un côté de l'initiateur (ou de l'unique destinataire) manque : l'offre a échoué, et la raison
    /// se dit à celui qui a cliqué.
    Failed(String),
}

/// Accepte l'offre `id` au nom de `user` ; `pick` : l'individu qu'il donne, choisi dans le menu.
pub async fn accept(
    app: &App,
    user: i64,
    id: i64,
    pick: Option<i64>,
    rng: &mut (impl Rng + Send),
) -> Result<Accepted, UseCaseError> {
    let config = app.game_config();
    if !config.pokemon.enabled {
        return Err(UseCaseError::refused(DISABLED));
    }
    let now_ms = app.clock.now().as_millisecond();
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    let trade = match open(&mut tx, id, now_ms).await {
        Ok(trade) => trade,
        Err(error) => return Err(settle_open_error(app, tx, error).await),
    };
    let receiver = taker(&trade, user, pick)?;
    if trade.needs_choice() && pick.is_none() {
        return choices(&mut tx, &trade, receiver).await;
    }

    // Les limites de détention d'abord : ce que le receveur donne de la même clé part avant.
    let capped = cap_reason(&mut tx, &config.pokemon, &trade, receiver).await?;
    if let Some((mine, reason)) = capped {
        return refuse_or_fail(app, tx, &trade, mine, reason, now_ms).await;
    }
    let offered = match check(&mut tx, &trade.offer, trade.from, None, &config.pokemon).await? {
        Ok(taken) => taken,
        Err(short) => {
            let reason = rules::shortage(&short, false);
            return refuse_or_fail(app, tx, &trade, false, reason, now_ms).await;
        }
    };
    let requested = match check(&mut tx, &trade.request, receiver, pick, &config.pokemon).await? {
        Ok(taken) => taken,
        Err(short) => {
            let reason = rules::shortage(&short, true);
            return refuse_or_fail(app, tx, &trade, true, reason, now_ms).await;
        }
    };

    // Tout est là : on écrit. Sous la connexion d'écriture unique, rien n'a pu bouger depuis les
    // vérifications ; un écart serait une incohérence, et la transaction s'annule.
    debit(&mut tx, &offered, trade.from, now_ms).await?;
    debit(&mut tx, &requested, receiver, now_ms).await?;
    let config_pokemon = &config.pokemon;
    credit(
        &mut tx,
        config_pokemon,
        &offered,
        trade.from,
        receiver,
        now_ms,
    )
    .await?;
    credit(
        &mut tx,
        config_pokemon,
        &requested,
        receiver,
        trade.from,
        now_ms,
    )
    .await?;
    if !store::accept(&mut tx, id, receiver, now_ms).await? {
        return Err(UseCaseError::refused(rules::ALREADY));
    }
    record_given(&mut tx, &trade, &offered, &requested).await?;
    close_family(&mut tx, &trade, receiver, now_ms).await?;
    public_messages::touch(&mut tx, MESSAGE, id, now_ms).await?;

    // Une espèce de plus au Pokédex : un palier de starter, puis un Charme Chroma, peuvent tomber.
    let generation = super::super::generation(app);
    let mut arrivals = Vec::new();
    for (taken, to) in [(&offered, receiver), (&requested, trade.from)] {
        if matches!(taken, Taken::Pokemon(_)) {
            let starters = starter::check(&mut tx, &config, generation, to, now_ms, rng).await?;
            let charms = charms::check(&mut tx, &config, generation, to, now_ms).await?;
            arrivals.push(Arrival {
                user: to,
                starters,
                charms,
            });
        }
    }
    let trade = store::get(&mut tx, id)
        .await?
        .as_ref()
        .and_then(trade_of)
        .unwrap_or(trade);
    tx.commit().await.map_err(DbError::from)?;
    app.public_messages_changed();
    for user in [trade.from, receiver] {
        let column = UserColumn::Trades;
        app.stats
            .add(app.clock.now(), Counter::PokemonUser { user, column }, 1);
    }
    tracing::info!(
        trade = id,
        from = trade.from,
        to = receiver,
        "trade accepted"
    );
    Ok(Accepted::Done(Done { trade, arrivals }))
}

/// Celui qui reçoit l'offre : son destinataire, ou le premier venu d'une offre ouverte à tous.
fn taker(trade: &Trade, user: i64, pick: Option<i64>) -> Result<i64, UseCaseError> {
    if trade.is_open_to_all() {
        if user == trade.from {
            // Le menu de l'auteur lui-même ne lui était pas destiné (v1).
            let text = if pick.is_some() {
                rules::NOT_FOR_YOU
            } else {
                rules::OWN_OFFER
            };
            return Err(UseCaseError::refused(text));
        }
    } else if trade.to != Some(user) {
        return Err(UseCaseError::refused(rules::NOT_FOR_YOU));
    }
    // L'autorisation d'abord : un tiers apprend que l'offre ne lui est pas destinée.
    if matches!(trade.request, Side::Open) {
        return Err(UseCaseError::refused(rules::OPEN_CHOICE));
    }
    Ok(trade.to.unwrap_or(user))
}

/// L'offre garde l'individu qui a vraiment changé de main quand elle ne le désignait pas.
async fn record_given(
    tx: &mut Conn,
    trade: &Trade,
    offered: &Taken,
    requested: &Taken,
) -> Result<(), DbError> {
    for (taken, side, request) in [
        (offered, &trade.offer, false),
        (requested, &trade.request, true),
    ] {
        if let (Taken::Pokemon(given), Side::Pokemon(creature)) = (taken, side)
            && creature.pokemon.is_none()
        {
            store::record_given(tx, trade.id, request, given).await?;
        }
    }
    Ok(())
}

/// Le menu de celui qui accepte : ses individus de l'espèce demandée, libres de partir.
async fn choices(tx: &mut Conn, trade: &Trade, user: i64) -> Result<Accepted, UseCaseError> {
    let Side::Pokemon(creature) = &trade.request else {
        return Err(UseCaseError::refused(rules::NOT_FOUND));
    };
    let rows = store::candidates(tx, user, i64::from(creature.species), CHOICES).await?;
    if rows.is_empty() {
        return Err(UseCaseError::refused(rules::nothing_to_pick(species_name(
            creature.species,
        ))));
    }
    Ok(Accepted::Choose {
        species: creature.species,
        choices: rows.iter().filter_map(creature_of).collect(),
    })
}

/// Un individu de la boîte, tel qu'un côté le promettrait.
pub(crate) fn creature_of(individual: &Individual) -> Option<Creature> {
    Some(Creature {
        species: u16::try_from(individual.species).ok()?,
        pokemon: Some(individual.id),
        shiny: individual.shiny,
        sex: individual.sex.as_deref().and_then(species::Sex::from_code),
        form: individual.form.clone(),
        fertile: Some(!individual.sterile),
    })
}

/// Un côté manque. Celui de qui accepte une offre ouverte à tous la laisse aux autres, rien n'est
/// écrit ; sinon l'offre échoue, et son message le dit.
async fn refuse_or_fail(
    app: &App,
    mut tx: pcr_db::Transaction,
    trade: &Trade,
    mine: bool,
    reason: String,
    now_ms: i64,
) -> Result<Accepted, UseCaseError> {
    if mine && trade.is_open_to_all() {
        return Err(UseCaseError::refused(reason));
    }
    if !store::resolve(&mut tx, trade.id, Status::Failed.code(), now_ms).await? {
        return Err(UseCaseError::refused(rules::ALREADY));
    }
    public_messages::touch(&mut tx, MESSAGE, trade.id, now_ms).await?;
    tx.commit().await.map_err(DbError::from)?;
    app.public_messages_changed();
    tracing::info!(trade = trade.id, %reason, "trade failed");
    Ok(Accepted::Failed(reason))
}

/// Un échange conclu ferme ce qui reste de l'offre ouverte à tous d'où il vient : conclue par une
/// contre-offre, elle passe « conclue » avec son contre-offrant ; les contre-offres encore en
/// attente sur elle sont annulées, ce qu'elles proposaient n'a plus lieu d'être.
async fn close_family(
    tx: &mut Conn,
    trade: &Trade,
    receiver: i64,
    now_ms: i64,
) -> Result<(), DbError> {
    let Some((root, root_from)) = store::open_root(tx, trade.id).await? else {
        return Ok(());
    };
    if root != trade.id {
        let partner = if trade.from == root_from {
            receiver
        } else {
            trade.from
        };
        if store::settle(tx, root, partner, now_ms).await? {
            public_messages::touch(tx, MESSAGE, root, now_ms).await?;
        }
    }
    for counter in store::pending_counters(tx, root, trade.id).await? {
        if store::resolve(tx, counter, Status::Cancelled.code(), now_ms).await? {
            public_messages::touch(tx, MESSAGE, counter, now_ms).await?;
        }
    }
    Ok(())
}
