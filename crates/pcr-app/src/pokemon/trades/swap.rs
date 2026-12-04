//! « Proposer cet échange » depuis la comparaison : l'offre naît par le même chemin que les autres
//! (`create`). Ce qu'on donne est l'individu qui partirait en premier (le moins précieux, jamais un
//! verrouillé ni le dernier de l'espèce) ; ce qu'on demande ne désigne que l'espèce, et le
//! destinataire choisira lequel il donne. Tout se relit au clic : le choix a pu cesser d'être proposé.

use pcr_core::pokemon::{
    bag::DISABLED,
    compare as compared,
    trades::{Creature, Side},
};
use pcr_db::{DbError, pokemon::trades as store};

use super::{Proposal, accept::creature_of, create};
use crate::{App, error::UseCaseError, pokemon::compare};

/// L'issue du bouton.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Swap {
    /// L'offre est enregistrée ; son message part dans le salon.
    Sent(i64),
    /// Le choix n'est plus proposé : la comparaison se réaffiche avec cet avis.
    Stale(String),
    /// Une offre identique attend encore sa réponse.
    Duplicate,
}

/// Propose à `partner` l'échange de `give` (de `user`) contre `get` (de `partner`), dans `channel`.
#[allow(clippy::too_many_arguments)] // Le choix de la comparaison, tel que le bouton le porte.
pub async fn propose_swap(
    app: &App,
    user: i64,
    partner: i64,
    give: u16,
    get: u16,
    keep: bool,
    channel: i64,
) -> Result<Swap, UseCaseError> {
    if !app.game_config().pokemon.enabled {
        return Err(UseCaseError::refused(DISABLED));
    }
    let found = compare::matches(app, user, partner, keep).await?;
    let mine = found.give.iter().any(|entry| entry.species == give);
    let theirs = found.get.iter().any(|entry| entry.species == get);
    if !mine || !theirs {
        return Ok(Swap::Stale(compared::stale_swap(mine, theirs, partner)));
    }
    let now_ms = app.clock.now().as_millisecond();
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    let giving = store::pick(&mut tx, user, i64::from(give), None, None, None, None).await?;
    let receiving = store::pick(&mut tx, partner, i64::from(get), None, None, None, None).await?;
    // Entre la comparaison et ici, le dernier exemplaire a pu partir.
    let (Some(offer), Some(_)) = (giving.as_ref().and_then(creature_of), receiving) else {
        return Ok(Swap::Stale(compared::stale(compared::ONE_GONE)));
    };
    let proposal = Proposal {
        from: user,
        to: Some(partner),
        offer: Side::Pokemon(offer),
        request: Side::Pokemon(Creature {
            species: get,
            pokemon: None,
            shiny: false,
            sex: None,
            form: None,
            fertile: None,
        }),
        counter_of: None,
        channel,
    };
    let Some(id) = create(&mut tx, app, &proposal, now_ms).await? else {
        return Ok(Swap::Duplicate);
    };
    tx.commit().await.map_err(DbError::from)?;
    app.public_messages_changed();
    tracing::info!(
        trade = id,
        from = user,
        to = partner,
        "trade offered from a comparison"
    );
    Ok(Swap::Sent(id))
}
