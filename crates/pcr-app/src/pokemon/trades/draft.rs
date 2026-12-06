//! Le brouillon d'un échange côté cas d'usage : l'ouvrir (Centre, fiche d'un Pokémon, clic droit,
//! contre-offre), en remplir les côtés après contrôle, chercher ce qu'un côté peut contenir, puis
//! proposer. « Proposer » revérifie tout et, pour une contre-offre, ferme l'offre contrée dans la
//! même transaction que la nouvelle naît : jamais deux offres ouvertes ni aucune après une panne.

use pcr_core::pokemon::{
    bag::DISABLED,
    trades::{
        Side, Status, Trade,
        draft::{self as rules, Choice, Which},
    },
};
use pcr_db::{
    Conn, DbError,
    pokemon::{
        pc as boxes,
        trade_drafts::{self as store, NewDraft, Row},
        trades as offers,
    },
    public_messages,
};

use self::check::{Parties, check_side};
use super::{MESSAGE, Proposal, accept::creature_of, create, trade_of};
use crate::{App, error::UseCaseError};

mod check;
mod compose;
mod find;
mod propose;
#[cfg(test)]
mod tests;

pub use compose::{Composed, Composition, compose};
pub use find::{
    Found, find_items, find_species, free_individuals, individuals, items_of, species_of,
};
pub use propose::{Proposed, propose};

/// Un brouillon relu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    pub id: i64,
    pub from: i64,
    pub to: Option<i64>,
    pub channel: Option<i64>,
    pub give: Option<Choice>,
    pub get: Option<Choice>,
    pub counter_of: Option<i64>,
}

impl Draft {
    fn of(row: Row) -> Self {
        let side = |text: Option<String>| text.as_deref().and_then(Choice::from_json);
        Self {
            id: row.id,
            from: row.from,
            to: row.to,
            channel: row.channel,
            give: side(row.offer),
            get: side(row.request),
            counter_of: row.counter_of,
        }
    }

    pub fn side(&self, which: Which) -> Option<&Choice> {
        match which {
            Which::Give => self.give.as_ref(),
            Which::Get => self.get.as_ref(),
        }
    }

    /// Qui donne et qui reçoit un côté : ce qu'on donne se retire chez soi, ce qu'on demande chez
    /// le destinataire (personne pour une offre ouverte à tous).
    fn parties(&self, which: Which) -> Parties {
        match which {
            Which::Give => Parties {
                owner: Some(self.from),
                receiver: self.to,
                own: true,
            },
            Which::Get => Parties {
                owner: self.to,
                receiver: Some(self.from),
                own: false,
            },
        }
    }
}

/// L'écran du brouillon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    pub draft: Draft,
    pub give: String,
    pub get: String,
    /// L'offre contrée est ouverte à tous : elle le reste.
    pub original_open: bool,
    /// Ce qui vient de se passer (un refus), sans quitter l'écran.
    pub note: Option<String>,
}

fn enabled(app: &App) -> Result<(), UseCaseError> {
    if app.game_config().pokemon.enabled {
        Ok(())
    } else {
        Err(UseCaseError::refused(DISABLED))
    }
}

/// Le brouillon que `user` peut toucher.
async fn load(conn: &mut Conn, user: i64, id: i64, now_ms: i64) -> Result<Draft, UseCaseError> {
    let draft = store::get(conn, id, now_ms)
        .await?
        .map(Draft::of)
        .ok_or_else(|| UseCaseError::refused(rules::GONE))?;
    if draft.from != user {
        return Err(UseCaseError::refused(rules::NOT_YOURS));
    }
    Ok(draft)
}

/// Le texte d'un côté ; un individu désigné se relit (il a pu changer de sexe en évoluant…).
async fn describe(
    conn: &mut Conn,
    app: &App,
    choice: Option<&Choice>,
    which: Which,
) -> Result<String, DbError> {
    let individual = match choice {
        Some(Choice::Pokemon {
            individual: Some(id),
            ..
        }) => boxes::get(conn, *id).await?.as_ref().and_then(creature_of),
        _ => None,
    };
    let config = app.game_config();
    Ok(rules::describe_choice(
        &config.pokemon,
        choice,
        which,
        individual.as_ref(),
    ))
}

async fn view(
    conn: &mut Conn,
    app: &App,
    draft: Draft,
    note: Option<String>,
) -> Result<View, DbError> {
    let give = describe(conn, app, draft.give.as_ref(), Which::Give).await?;
    let get = describe(conn, app, draft.get.as_ref(), Which::Get).await?;
    let original_open = match draft.counter_of {
        Some(id) => offers::get(conn, id)
            .await?
            .is_some_and(|row| row.open_offer),
        None => false,
    };
    Ok(View {
        draft,
        give,
        get,
        original_open,
        note,
    })
}

/// Ouvre un brouillon de `user` vers `to` (personne : ouvert à tous), publié dans `channel`. Ce qu'on
/// demande part de 0 point, ou « à son choix » s'il est ouvert à tous ; `give` vient d'une fiche.
pub async fn open(
    app: &App,
    user: i64,
    to: Option<i64>,
    channel: Option<i64>,
    give: Option<Choice>,
) -> Result<View, UseCaseError> {
    enabled(app)?;
    let get = if to.is_some() {
        Choice::Points(0)
    } else {
        Choice::Open
    };
    insert(app, user, to, channel, None, give, Some(get)).await
}

/// Un brouillon ouvert à tous qui donne le Pokémon `pokemon` de `user` (sa fiche › Échanger) ; un
/// refus du côté (verrouillé, dernier) s'affiche sur l'écran.
pub async fn open_giving(
    app: &App,
    user: i64,
    pokemon: i64,
    channel: Option<i64>,
) -> Result<View, UseCaseError> {
    enabled(app)?;
    let species = {
        let mut conn = app.db.reader().acquire().await.map_err(DbError::from)?;
        boxes::get(&mut conn, pokemon)
            .await?
            .filter(|found| found.user == user)
            .and_then(|found| u16::try_from(found.species).ok())
    };
    let Some(species) = species else {
        return Err(UseCaseError::refused(pcr_core::pokemon::pc::not_in_box(
            pokemon,
        )));
    };
    let opened = open(app, user, None, channel, None).await?;
    let give = Choice::Pokemon {
        species,
        individual: Some(pokemon),
    };
    choose(app, user, opened.draft.id, Which::Give, give).await
}

#[allow(clippy::too_many_arguments)] // Les colonnes d'un brouillon, chacune nommée.
async fn insert(
    app: &App,
    user: i64,
    to: Option<i64>,
    channel: Option<i64>,
    counter_of: Option<i64>,
    give: Option<Choice>,
    get: Option<Choice>,
) -> Result<View, UseCaseError> {
    let config = app.game_config();
    let now_ms = app.clock.now().as_millisecond();
    let (offer, request) = (give.map(|c| c.to_json()), get.map(|c| c.to_json()));
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    let id = store::insert(
        &mut tx,
        &NewDraft {
            from: user,
            to,
            channel,
            offer: offer.as_deref(),
            request: request.as_deref(),
            counter_of,
            created_at: now_ms,
            expires_at: rules::expires_at(&config.pokemon, now_ms),
        },
    )
    .await?;
    let draft = load(&mut tx, user, id, now_ms).await?;
    let view = view(&mut tx, app, draft, None).await?;
    tx.commit().await.map_err(DbError::from)?;
    Ok(view)
}

/// La contre-offre de `user` à l'offre `trade` : côtés inversés, vers son auteur. Les refus sont
/// ceux des boutons de l'offre.
pub async fn open_counter(
    app: &App,
    user: i64,
    trade: i64,
    channel: Option<i64>,
) -> Result<View, UseCaseError> {
    enabled(app)?;
    let now_ms = app.clock.now().as_millisecond();
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    let original = match super::open(&mut tx, trade, now_ms).await {
        Ok(original) => original,
        Err(error) => return Err(super::settle_open_error(app, tx, error).await),
    };
    // Sans salon au clic, la contre-offre part là où l'offre a été publiée (v1).
    let channel = match channel {
        Some(channel) => Some(channel),
        None => public_messages::channel(&mut tx, MESSAGE, original.id).await?,
    };
    drop(tx);
    may_answer(&original, user)?;
    let (give, get) = rules::counter_sides(&original);
    insert(
        app,
        user,
        Some(original.from),
        channel,
        Some(original.id),
        give,
        Some(get),
    )
    .await
}

/// Le destinataire d'une offre, ou n'importe qui d'autre que l'auteur d'une offre ouverte à tous.
fn may_answer(trade: &Trade, user: i64) -> Result<(), UseCaseError> {
    use pcr_core::pokemon::trades as text;
    if trade.is_open_to_all() {
        if user == trade.from {
            return Err(UseCaseError::refused(text::OWN_OFFER));
        }
    } else if trade.to != Some(user) {
        return Err(UseCaseError::refused(text::NOT_FOR_YOU));
    }
    Ok(())
}

/// L'écran du brouillon `id`.
pub async fn show(app: &App, user: i64, id: i64) -> Result<View, UseCaseError> {
    let now_ms = app.clock.now().as_millisecond();
    let mut conn = app.db.reader().acquire().await.map_err(DbError::from)?;
    let draft = load(&mut conn, user, id, now_ms).await?;
    Ok(view(&mut conn, app, draft, None).await?)
}

/// Retient un côté après l'avoir contrôlé ; un refus ne change rien et s'affiche sur l'écran.
pub async fn choose(
    app: &App,
    user: i64,
    id: i64,
    which: Which,
    choice: Choice,
) -> Result<View, UseCaseError> {
    let config = app.game_config();
    let generation = super::super::generation(app);
    let now_ms = app.clock.now().as_millisecond();
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    let draft = load(&mut tx, user, id, now_ms).await?;
    let checked = check_side(
        &mut tx,
        &config.pokemon,
        generation,
        &choice,
        draft.parties(which),
    )
    .await?;
    if let Err(note) = checked {
        return Ok(view(&mut tx, app, draft, Some(note)).await?);
    }
    let json = choice.to_json();
    store::set_side(&mut tx, id, which == Which::Give, Some(&json)).await?;
    let draft = load(&mut tx, user, id, now_ms).await?;
    let view = view(&mut tx, app, draft, None).await?;
    tx.commit().await.map_err(DbError::from)?;
    Ok(view)
}

/// Change le destinataire (`None` : ouvert à tous). Ce qu'on demande se relisait chez l'ancien : un
/// individu qu'il fallait lui demander redevient son espèce. Une contre-offre garde le sien.
pub async fn retarget(
    app: &App,
    user: i64,
    id: i64,
    to: Option<i64>,
) -> Result<View, UseCaseError> {
    let now_ms = app.clock.now().as_millisecond();
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    let draft = load(&mut tx, user, id, now_ms).await?;
    if draft.counter_of.is_none() && draft.to != to {
        store::set_target(&mut tx, id, to).await?;
        if let Some(Choice::Pokemon {
            species,
            individual: Some(_),
        }) = draft.get
        {
            let json = Choice::Pokemon {
                species,
                individual: None,
            }
            .to_json();
            store::set_side(&mut tx, id, false, Some(&json)).await?;
        }
    }
    let draft = load(&mut tx, user, id, now_ms).await?;
    let view = view(&mut tx, app, draft, None).await?;
    tx.commit().await.map_err(DbError::from)?;
    Ok(view)
}

/// Ferme le brouillon.
pub async fn cancel(app: &App, user: i64, id: i64) -> Result<(), UseCaseError> {
    let now_ms = app.clock.now().as_millisecond();
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    load(&mut tx, user, id, now_ms).await?;
    store::delete(&mut tx, id).await?;
    tx.commit().await.map_err(DbError::from)?;
    Ok(())
}

/// Ce que l'offre `trade` dit encore à qui la contre : ouverte à tous, échue…
pub(super) fn readable(row: Option<&offers::Row>) -> Option<Trade> {
    row.and_then(trade_of)
}

/// Le message de l'offre contrée est à réécrire (« contre-offre », sans bouton).
async fn touch(conn: &mut Conn, trade: i64, now_ms: i64) -> Result<(), DbError> {
    public_messages::touch(conn, MESSAGE, trade, now_ms).await
}

/// Une offre ouverte à tous contrée par `user` : elle reste ouverte, et il faut qu'elle le soit.
fn open_counterable(original: &Trade, user: i64, now_ms: i64) -> bool {
    original.status == Status::Pending && original.expires_at > now_ms && original.from != user
}

/// Ce qu'une offre publiée retient de chaque côté.
fn proposal(draft: &Draft, offer: Side, request: Side, channel: i64) -> Proposal {
    Proposal {
        from: draft.from,
        to: draft.to,
        offer,
        request,
        counter_of: draft.counter_of,
        channel,
    }
}
