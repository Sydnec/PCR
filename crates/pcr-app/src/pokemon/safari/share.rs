//! Publier une visite dans un salon : son bilan une fois finie, ou son direct pendant qu'elle court
//! (le direct devient le bilan à la fin). Un seul verrou pour les deux, `shared_at`, revendiqué en
//! base : deux clics rapprochés ne publient qu'une fois. Le message part après le commit, par le
//! worker ; s'il disparaît (supprimé, salon perdu), la visite redevient partageable.

use pcr_core::pokemon::safari::text;
use pcr_db::{DbError, pokemon::safari as visits, public_messages};

use super::{Author, LIVE_MESSAGE, Visit, expire, read};
use crate::{App, error::UseCaseError};

/// Ce qu'on publie : le bilan d'une visite finie, ou le direct d'une visite en cours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum What {
    Recap,
    Live,
}

async fn publish(
    app: &App,
    user: i64,
    id: i64,
    channel: i64,
    author: &Author,
    what: What,
) -> Result<Visit, UseCaseError> {
    let now_ms = app.clock.now().as_millisecond();
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    // Une visite échue mais pas encore balayée est finie : son bilan se partage.
    expire(&mut tx, Some(user), now_ms).await?;
    let session = visits::session(&mut tx, id)
        .await?
        .filter(|session| session.user_id == user)
        .ok_or_else(|| UseCaseError::refused(text::NOT_YOURS))?;
    let visit = read(app, &mut tx, session).await?;
    match (what, visit.finished(now_ms)) {
        (What::Recap, false) => return Err(UseCaseError::refused(text::NOT_FINISHED)),
        (What::Live, true) => return Err(UseCaseError::refused(text::OVER)),
        _ => {}
    }
    if !visit.shareable {
        return Err(UseCaseError::refused(match what {
            What::Recap => text::ALREADY_SHARED,
            What::Live => text::LIVE_ALREADY,
        }));
    }
    let reclaim = visit.session.shared_at.is_some();
    if !visits::claim_share(&mut tx, id, &author.to_json(), reclaim, now_ms).await? {
        return Err(UseCaseError::refused(text::ALREADY_SHARED));
    }
    // Déclare le message, ou le reposte là où l'on est si l'ancien a disparu.
    public_messages::refresh(&mut tx, LIVE_MESSAGE, id, channel, now_ms).await?;
    let session = visits::session(&mut tx, id)
        .await?
        .ok_or_else(|| UseCaseError::refused(text::NOT_YOURS))?;
    let visit = read(app, &mut tx, session).await?;
    tx.commit().await.map_err(DbError::from)?;
    app.public_messages_changed();
    tracing::info!(user, session = id, channel, ?what, "safari visit shared");
    Ok(visit)
}

/// Publie le bilan de la visite finie `id` dans `channel`, signé `author`.
pub async fn share(
    app: &App,
    user: i64,
    id: i64,
    channel: i64,
    author: &Author,
) -> Result<Visit, UseCaseError> {
    publish(app, user, id, channel, author, What::Recap).await
}

/// Met la visite en cours `id` en direct dans `channel` : le message suit chaque action, puis
/// devient le bilan public.
pub async fn go_live(
    app: &App,
    user: i64,
    id: i64,
    channel: i64,
    author: &Author,
) -> Result<Visit, UseCaseError> {
    publish(app, user, id, channel, author, What::Live).await
}
