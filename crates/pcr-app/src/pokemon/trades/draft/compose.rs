//! Une offre composée d'un coup, depuis le site : le formulaire tient les deux côtés, et le brouillon
//! ne vit que le temps de les contrôler. On passe par les mêmes gestes que les boutons de Discord
//! (ouvrir, choisir chaque côté, proposer), donc par les mêmes contrôles ; au premier refus, le
//! brouillon se ferme et rien ne part. Proposer ne débite rien : seule l'acceptation déplace points,
//! objets et Pokémon, dans sa propre transaction.

use pcr_core::pokemon::trades::draft::{self as rules, Choice, Which};

use super::{Proposed, cancel, choose, open, open_counter, propose};
use crate::{App, error::UseCaseError};

/// L'offre à composer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Composition {
    /// `None` : ouverte à tous (ignoré pour une contre-offre, qui va à l'auteur de l'offre contrée).
    pub to: Option<i64>,
    pub give: Choice,
    pub get: Choice,
    /// L'offre que celle-ci contre.
    pub counter_of: Option<i64>,
    /// Le salon où l'offre se publie.
    pub channel: Option<i64>,
}

/// L'issue de la composition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Composed {
    /// L'offre est enregistrée ; son message part dans le salon.
    Sent { to: Option<i64>, counter: bool },
    /// Rien n'est parti : la raison, telle que l'écran du brouillon la dirait.
    Refused(String),
}

/// Compose et propose l'offre de `user`.
pub async fn compose(
    app: &App,
    user: i64,
    composition: Composition,
) -> Result<Composed, UseCaseError> {
    if composition.counter_of.is_none() && composition.to == Some(user) {
        return Ok(Composed::Refused(rules::SELF_TRADE.to_owned()));
    }
    let opened = match composition.counter_of {
        Some(trade) => open_counter(app, user, trade, composition.channel).await?,
        None => open(app, user, composition.to, composition.channel, None).await?,
    };
    let id = opened.draft.id;
    let outcome = fill_and_propose(app, user, id, composition.give, composition.get).await;
    // Un brouillon refusé ne sert plus : il ne doit pas rester à expirer en base. Une fermeture
    // ratée n'a pas d'effet sur le jeu (il expire de lui-même), on ne la fait pas remonter.
    if !matches!(outcome, Ok(Composed::Sent { .. })) && cancel(app, user, id).await.is_err() {
        tracing::warn!(draft = id, user, "closing a refused site draft failed");
    }
    outcome
}

async fn fill_and_propose(
    app: &App,
    user: i64,
    id: i64,
    give: Choice,
    get: Choice,
) -> Result<Composed, UseCaseError> {
    for (which, choice) in [(Which::Give, give), (Which::Get, get)] {
        let view = choose(app, user, id, which, choice).await?;
        if let Some(note) = view.note {
            return Ok(Composed::Refused(note));
        }
    }
    Ok(match propose(app, user, id).await? {
        Proposed::Sent { to, counter } => Composed::Sent { to, counter },
        Proposed::Refused(view) => {
            Composed::Refused(view.note.unwrap_or_else(|| rules::BAD_CHOICE.to_owned()))
        }
        Proposed::CounterGone => Composed::Refused(rules::COUNTER_GONE.to_owned()),
    })
}
