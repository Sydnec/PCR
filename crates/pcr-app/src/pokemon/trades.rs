//! Les échanges côté cas d'usage : lire une offre, la publier (son message public, type `trade`), la
//! refuser, l'annuler, l'accepter (`accept`) et laisser expirer celles que personne n'a prises. Chaque
//! geste tient dans une transaction gardée sur le statut : de deux clics simultanés, un seul conclut,
//! et l'autre lit « déjà traitée ». Le message public se réécrit d'après la base après le commit.

use std::time::Duration;

use pcr_core::pokemon::{
    bag::DISABLED,
    species::{self, Sex, Species},
    trades::{self as rules, Creature, Side, Status, Trade},
};
use pcr_db::{
    Conn, DbError,
    pokemon::trades::{self as store, NewTrade, Row, SideRow},
    public_messages,
};
use tokio::sync::watch;

use crate::{App, error::UseCaseError, outbox::Outbox};

pub(crate) mod accept;
pub mod draft;
mod swap;
#[cfg(test)]
mod tests;

pub use accept::{Accepted, Arrival, Done, accept};
pub use swap::{Swap, propose_swap};

/// Le type de message public d'une offre.
pub const MESSAGE: &str = "trade";
/// Le balayage des offres échues : une offre lue après son échéance s'expire de toute façon au clic.
const TICK: Duration = Duration::from_mins(5);

/// Un côté rangé, relu ; `None` : une ligne qui ne dit rien de lisible.
fn side_of(row: &SideRow) -> Option<Side> {
    if row.open {
        return Some(Side::Open);
    }
    if let Some(points) = row.points {
        return Some(Side::Points(points));
    }
    if let (Some(key), Some(quantity)) = (&row.item, row.item_qty) {
        return Some(Side::Item {
            key: key.clone(),
            quantity,
        });
    }
    let species = u16::try_from(row.species?).ok().filter(|id| *id > 0)?;
    Some(Side::Pokemon(Creature {
        species,
        pokemon: row.pokemon,
        shiny: row.shiny,
        sex: row.sex.as_deref().and_then(Sex::from_code),
        form: row.form.clone(),
        fertile: row.fertile,
    }))
}

/// Un côté à ranger.
fn row_of(side: &Side) -> SideRow {
    match side {
        Side::Points(points) => SideRow {
            points: Some(*points),
            ..SideRow::default()
        },
        Side::Item { key, quantity } => SideRow {
            item: Some(key.clone()),
            item_qty: Some(*quantity),
            ..SideRow::default()
        },
        Side::Pokemon(creature) => SideRow {
            pokemon: creature.pokemon,
            species: Some(i64::from(creature.species)),
            shiny: creature.shiny,
            sex: creature.sex.map(|sex| sex.code().to_owned()),
            form: creature.form.clone(),
            fertile: creature.fertile,
            ..SideRow::default()
        },
        Side::Open => SideRow {
            open: true,
            ..SideRow::default()
        },
    }
}

/// Une offre rangée, relue ; `None` : un statut ou un côté illisible.
pub(crate) fn trade_of(row: &Row) -> Option<Trade> {
    Some(Trade {
        id: row.id,
        from: row.from,
        to: row.to,
        open_offer: row.open_offer,
        offer: side_of(&row.offer)?,
        request: side_of(&row.request)?,
        status: Status::from_code(&row.status)?,
        counter_of: row.counter_of,
        expires_at: row.expires_at,
    })
}

/// L'évolution gratuite qu'un côté promet à son receveur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FreeEvolution {
    pub source: &'static Species,
    pub target: &'static Species,
    pub shiny: bool,
    /// `None` : une offre ouverte à tous, pas encore prise.
    pub receiver: Option<i64>,
}

/// Ce que montre le message d'une offre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    pub trade: Trade,
    pub evolutions: Vec<FreeEvolution>,
}

/// L'offre `id` telle que son message la montre ; `None` : introuvable ou illisible.
pub async fn view(app: &App, id: i64) -> Result<Option<View>, DbError> {
    let mut conn = app.db.reader().acquire().await?;
    let Some(trade) = store::get(&mut conn, id).await?.as_ref().and_then(trade_of) else {
        return Ok(None);
    };
    drop(conn);
    Ok(Some(view_of(app, trade)))
}

/// Les offres encore ouvertes qui regardent `user` (les siennes, celles qu'on lui adresse et celles
/// ouvertes à tous), comme leurs messages les montrent : la page Échanges du site.
pub async fn board(app: &App, user: i64) -> Result<Vec<View>, DbError> {
    /// Au-delà, les plus anciennes se lisent encore dans le salon : la page reste légère.
    const SHOWN: i64 = 100;
    let now_ms = app.clock.now().as_millisecond();
    let mut conn = app.db.reader().acquire().await?;
    let rows = store::pending_for(&mut conn, user, now_ms, SHOWN).await?;
    drop(conn);
    Ok(rows
        .iter()
        .filter_map(trade_of)
        .map(|trade| view_of(app, trade))
        .collect())
}

fn view_of(app: &App, trade: Trade) -> View {
    // Une offre refusée, annulée ou expirée n'a rien donné : l'évolution ne se promet que tant que
    // l'échange peut avoir lieu, ou qu'il a eu lieu.
    let mut evolutions = Vec::new();
    if matches!(trade.status, Status::Pending | Status::Accepted) {
        let config = app.game_config();
        let generation = super::generation(app);
        for (side, receiver) in [(&trade.offer, trade.to), (&trade.request, Some(trade.from))] {
            if let Side::Pokemon(creature) = side
                && let Some((source, target)) =
                    rules::free_evolution(&config.pokemon, generation, creature)
            {
                evolutions.push(FreeEvolution {
                    source,
                    target,
                    shiny: creature.shiny,
                    receiver,
                });
            }
        }
    }
    View { trade, evolutions }
}

/// Les côtés d'une offre identique : même auteur et destinataire, mêmes côtés.
fn same_sides(row: &Row, offer: &SideRow, request: &SideRow) -> bool {
    row.offer == *offer && row.request == *request
}

/// Une offre à publier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposal {
    pub from: i64,
    /// `None` : ouverte à tous.
    pub to: Option<i64>,
    pub offer: Side,
    pub request: Side,
    pub counter_of: Option<i64>,
    pub channel: i64,
}

/// Enregistre l'offre et son message public, dans la transaction de l'appelant ; `None` : une offre
/// identique attend encore sa réponse (deux clics rapprochés publieraient deux offres, deux mentions).
pub(crate) async fn create(
    tx: &mut Conn,
    app: &App,
    proposal: &Proposal,
    now_ms: i64,
) -> Result<Option<i64>, DbError> {
    let offer = row_of(&proposal.offer);
    let request = row_of(&proposal.request);
    let pending = store::pending_between(tx, proposal.from, proposal.to).await?;
    if pending
        .iter()
        .any(|row| row.expires_at > now_ms && same_sides(row, &offer, &request))
    {
        return Ok(None);
    }
    let config = app.game_config();
    let id = store::insert(
        tx,
        &NewTrade {
            from: proposal.from,
            to: proposal.to,
            open_offer: proposal.to.is_none(),
            offer: &offer,
            request: &request,
            counter_of: proposal.counter_of,
            created_at: now_ms,
            expires_at: rules::expires_at(&config.pokemon, now_ms),
        },
    )
    .await?;
    public_messages::create(tx, MESSAGE, id, proposal.channel, now_ms).await?;
    Ok(Some(id))
}

/// Refuser ou annuler.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Close {
    Decline,
    Cancel,
}

/// L'offre lue au clic, encore ouverte et pas échue ; échue, elle s'expire ici (et son message le
/// dira), et le clic lit qu'elle a expiré.
pub(crate) async fn open(tx: &mut Conn, id: i64, now_ms: i64) -> Result<Trade, OpenError> {
    let trade = store::get(tx, id)
        .await?
        .as_ref()
        .and_then(trade_of)
        .ok_or(OpenError::Refused(rules::NOT_FOUND))?;
    if trade.status != Status::Pending {
        return Err(OpenError::Refused(rules::ALREADY));
    }
    if trade.expires_at <= now_ms {
        // Une réponse partie juste avant l'échéance a conclu l'offre : son message est à elle.
        if !store::expire(tx, id, now_ms).await? {
            return Err(OpenError::Refused(rules::ALREADY));
        }
        public_messages::touch(tx, MESSAGE, id, now_ms).await?;
        return Err(OpenError::Expired);
    }
    Ok(trade)
}

/// Pourquoi une offre ne se traite pas au clic.
#[derive(Debug)]
pub(crate) enum OpenError {
    Refused(&'static str),
    /// Échue : elle vient de passer expirée, à valider.
    Expired,
    Db(DbError),
}

impl From<DbError> for OpenError {
    fn from(error: DbError) -> Self {
        Self::Db(error)
    }
}

/// Valide l'expiration constatée au clic, puis la dit.
pub(crate) async fn settle_open_error(
    app: &App,
    tx: pcr_db::Transaction,
    error: OpenError,
) -> UseCaseError {
    match error {
        OpenError::Refused(text) => UseCaseError::refused(text),
        OpenError::Db(error) => error.into(),
        OpenError::Expired => match tx.commit().await {
            Ok(()) => {
                app.public_messages_changed();
                UseCaseError::refused(rules::EXPIRED)
            }
            Err(error) => DbError::from(error).into(),
        },
    }
}

/// Refuse ou annule l'offre `id` au nom de `user` ; rend son statut final.
pub async fn close(app: &App, user: i64, id: i64, close: Close) -> Result<Status, UseCaseError> {
    if !app.game_config().pokemon.enabled {
        return Err(UseCaseError::refused(DISABLED));
    }
    let now_ms = app.clock.now().as_millisecond();
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    let trade = match open(&mut tx, id, now_ms).await {
        Ok(trade) => trade,
        Err(error) => return Err(settle_open_error(app, tx, error).await),
    };
    let status = match close {
        Close::Cancel if user != trade.from => {
            return Err(UseCaseError::refused(rules::ONLY_AUTHOR));
        }
        Close::Cancel => Status::Cancelled,
        // Une offre ouverte à tous n'a personne pour la refuser.
        Close::Decline if trade.is_open_to_all() => {
            return Err(UseCaseError::refused(if user == trade.from {
                rules::OWN_OFFER
            } else {
                rules::NO_DECLINE
            }));
        }
        Close::Decline if trade.to != Some(user) => {
            return Err(UseCaseError::refused(rules::NOT_FOR_YOU));
        }
        Close::Decline => Status::Declined,
    };
    if !store::resolve(&mut tx, id, status.code(), now_ms).await? {
        return Err(UseCaseError::refused(rules::ALREADY));
    }
    public_messages::touch(&mut tx, MESSAGE, id, now_ms).await?;
    tx.commit().await.map_err(DbError::from)?;
    app.public_messages_changed();
    tracing::info!(trade = id, user, status = status.code(), "trade closed");
    Ok(status)
}

/// Les offres échues passent expirées, et leur message perd ses boutons.
pub async fn expire_due(app: &App) -> Result<usize, DbError> {
    let now_ms = app.clock.now().as_millisecond();
    let mut tx = app.db.writer().begin().await?;
    let mut expired = 0;
    for id in store::due(&mut tx, now_ms).await? {
        if store::expire(&mut tx, id, now_ms).await? {
            public_messages::touch(&mut tx, MESSAGE, id, now_ms).await?;
            expired += 1;
        }
    }
    tx.commit().await?;
    if expired > 0 {
        app.public_messages_changed();
        tracing::info!(expired, "trade offers expired");
    }
    Ok(expired)
}

/// Le balayage des offres échues, toutes les cinq minutes jusqu'à l'arrêt.
pub async fn run(app: App, mut shutdown: watch::Receiver<bool>) {
    loop {
        if let Err(error) = expire_due(&app).await {
            tracing::error!(?error, "trade expiry sweep failed");
        }
        tokio::select! {
            () = tokio::time::sleep(TICK) => {}
            _ = shutdown.wait_for(|stop| *stop) => return,
        }
    }
}

/// Les paliers de starter et Charmes Chroma qu'un échange a fait tomber, annoncés après le commit.
pub async fn announce(app: &App, outbox: &dyn Outbox, accepted: &accept::Done) {
    for arrival in &accepted.arrivals {
        super::starter::announce(app, outbox, arrival.user, &arrival.starters).await;
        super::charms::announce(app, outbox, arrival.user, &arrival.charms).await;
    }
}

/// Le nom d'une espèce, pour les textes ; « Pokémon » si les données ne la connaissent plus.
fn species_name(id: u16) -> &'static str {
    species::get(id).map_or("Pokémon", |species| species.name)
}
