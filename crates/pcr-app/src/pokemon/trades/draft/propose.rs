//! « Proposer » : les deux côtés se contrôlent de nouveau (le solde ou le stock ont pu bouger),
//! l'offre naît par `create` comme les autres, et une contre-offre ferme l'offre contrée dans la même
//! transaction. Une offre identique encore ouverte fait de deux clics rapprochés une seule offre : le
//! second lit le refus et rien n'est écrit, pas même la fermeture de l'offre contrée.

use pcr_core::pokemon::trades::{
    Side,
    draft::{self as rules, Which, empty_problem},
};
use pcr_db::{
    DbError,
    pokemon::{trade_drafts as store, trades as offers},
};

use super::{
    Draft, View, check_side, create, load, open_counterable, proposal, readable, touch, view,
};
use crate::{App, error::UseCaseError};

/// L'issue de « Proposer ».
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Proposed {
    /// L'offre est enregistrée ; le worker la publie.
    Sent { to: Option<i64>, counter: bool },
    /// Rien n'est parti : l'écran du brouillon se réaffiche avec ce refus.
    Refused(View),
    /// L'offre contrée n'est plus ouverte : le brouillon est fermé.
    CounterGone,
}

/// Propose le brouillon `id` de `user`.
pub async fn propose(app: &App, user: i64, id: i64) -> Result<Proposed, UseCaseError> {
    let config = app.game_config();
    let generation = super::super::super::generation(app);
    let now_ms = app.clock.now().as_millisecond();
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    let draft = load(&mut tx, user, id, now_ms).await?;
    let refuse = |note: &str| Some(note.to_owned());
    let (Some(give), Some(get)) = (draft.give.clone(), draft.get.clone()) else {
        let view = view(&mut tx, app, draft, refuse(rules::MISSING_SIDE)).await?;
        return Ok(Proposed::Refused(view));
    };
    let mut sides = Vec::with_capacity(2);
    for (which, choice) in [(Which::Give, &give), (Which::Get, &get)] {
        let parties = draft.parties(which);
        match check_side(&mut tx, &config.pokemon, generation, choice, parties).await? {
            Ok(side) => sides.push(side),
            Err(note) => {
                let view = view(&mut tx, app, draft, Some(note)).await?;
                return Ok(Proposed::Refused(view));
            }
        }
    }
    let request = sides.pop().unwrap_or(Side::Open);
    let offer = sides.pop().unwrap_or(Side::Open);
    if let Some(problem) = empty_problem(&offer, &request) {
        let view = view(&mut tx, app, draft, refuse(problem)).await?;
        return Ok(Proposed::Refused(view));
    }
    let Some(channel) = draft.channel else {
        let view = view(&mut tx, app, draft, refuse(rules::NO_CHANNEL)).await?;
        return Ok(Proposed::Refused(view));
    };
    if let Some(original) = draft.counter_of
        && !close_countered(&mut tx, &draft, original, user, now_ms).await?
    {
        // L'offre a expiré ou a été conclue entre-temps : le brouillon n'a plus d'objet.
        store::delete(&mut tx, draft.id).await?;
        tx.commit().await.map_err(DbError::from)?;
        app.public_messages_changed();
        return Ok(Proposed::CounterGone);
    }
    let offered = proposal(&draft, offer, request, channel);
    if create(&mut tx, app, &offered, now_ms).await?.is_none() {
        let note = if draft.to.is_some() {
            rules::DUPLICATE_TO
        } else {
            rules::DUPLICATE_ANYONE
        };
        // Rien ne part : la fermeture de l'offre contrée s'annule avec le reste. L'écran se lit
        // avant : le brouillon n'a pas changé.
        let draft = load(&mut tx, user, id, now_ms).await?;
        let view = view(&mut tx, app, draft, Some(note.to_owned())).await?;
        drop(tx);
        return Ok(Proposed::Refused(view));
    }
    store::delete(&mut tx, draft.id).await?;
    tx.commit().await.map_err(DbError::from)?;
    app.public_messages_changed();
    tracing::info!(draft = id, user, to = ?draft.to, counter = ?draft.counter_of, "trade proposed");
    Ok(Proposed::Sent {
        to: draft.to,
        counter: draft.counter_of.is_some(),
    })
}

/// Ferme l'offre contrée, si elle est encore ouverte ; une offre ouverte à tous ne se ferme pas, elle
/// doit seulement l'être encore (sa famille se fermera à l'acceptation). Une offre échue s'expire ici.
async fn close_countered(
    tx: &mut pcr_db::Conn,
    draft: &Draft,
    original: i64,
    user: i64,
    now_ms: i64,
) -> Result<bool, DbError> {
    let row = offers::get(tx, original).await?;
    let Some(trade) = readable(row.as_ref()) else {
        return Ok(false);
    };
    if trade.is_open_to_all() {
        return Ok(open_counterable(&trade, user, now_ms) && draft.to == Some(trade.from));
    }
    if offers::counter(tx, original, user, now_ms).await? {
        touch(tx, original, now_ms).await?;
        return Ok(true);
    }
    if offers::expire(tx, original, now_ms).await? {
        touch(tx, original, now_ms).await?;
    }
    Ok(false)
}
