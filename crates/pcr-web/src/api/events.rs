//! `GET /api/events` : les mises à jour en direct (nouveau en v2). Un flux SSE qui ne porte aucune
//! donnée, seulement « relis » (`refresh`) après chaque changement public validé ; la page relit
//! alors ses routes habituelles, et ses relectures périodiques restent le secours. Plusieurs
//! changements rapprochés se fondent en un signal.

use std::convert::Infallible;

use axum::{
    extract::State,
    response::sse::{Event, KeepAlive, Sse},
};
use futures_util::{Stream, stream};
use tokio::sync::watch;

use crate::{Site, auth::Member};

/// Rien n'y est lu du dresseur : la connexion suffit (la v1 réservait déjà l'onglet aux membres).
pub async fn events(
    State(site): State<Site>,
    _member: Member,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let mut changes = site.app.changes();
    // Seuls les changements à venir comptent : la page vient de tout lire.
    changes.mark_unchanged();
    Sse::new(stream::unfold(
        (changes, site.closing()),
        |(mut changes, mut closing)| async move {
            next(&mut changes, &mut closing).await.then(|| {
                (
                    Ok(Event::default().event("refresh").data("")),
                    (changes, closing),
                )
            })
        },
    ))
    .keep_alive(KeepAlive::default())
}

/// Attend le prochain changement ; `false` : le serveur s'arrête, le flux se ferme.
async fn next(changes: &mut watch::Receiver<u64>, closing: &mut watch::Receiver<bool>) -> bool {
    if *closing.borrow() {
        return false;
    }
    tokio::select! {
        signal = changes.changed() => signal.is_ok(),
        // Sans émetteur (un site sans arrêt propre, en test), ce bras se retire : rien ne fermera.
        Ok(_) = closing.wait_for(|closing| *closing) => false,
    }
}
