//! « 🤝 Proposer cet échange » : l'offre naît du choix de la comparaison et part dans le salon du
//! clic, où le worker la publie en appelant son destinataire. Un choix qui n'est plus proposé
//! réaffiche la comparaison, avec l'avis de la v1.

use pcr_app::{
    error::UseCaseError,
    pokemon::trades::{self as cases, Swap},
};
use pcr_core::pokemon::compare as rules;
use twilight_util::builder::message::TextDisplayBuilder;

use super::{Choice, read_failed, view};
use crate::{
    Ctx,
    interactions::{Edit, Reply},
    ui,
};

/// Le bouton, avec le salon où il a été cliqué ; `(partenaire, donné, reçu, réserve)`.
pub(super) fn propose(
    ctx: &Ctx,
    viewer: i64,
    channel: Option<i64>,
    (partner, give, get, keep): (i64, u16, u16, bool),
) -> Reply {
    let Some(channel) = channel else {
        return ui::ephemeral_text(rules::NO_CHANNEL).into();
    };
    let ctx = ctx.clone();
    Reply::later_update(async move {
        let swap = cases::propose_swap(&ctx.app, viewer, partner, give, get, keep, channel).await;
        Ok(match swap {
            Ok(Swap::Sent(_)) => Edit::Text(rules::swap_sent(
                partner,
                u64::try_from(channel).unwrap_or_default(),
            )),
            Ok(Swap::Duplicate) => Edit::Notice(rules::duplicate_swap(partner)),
            Ok(Swap::Stale(notice)) => {
                // Le choix se réaffiche sans ce qui n'est plus proposé : la vue l'écarte d'elle-même.
                match view(&ctx, viewer, partner, Choice { give, get }, keep, 0).await {
                    Edit::Panel(panel) => Edit::Panels(vec![
                        panel,
                        vec![TextDisplayBuilder::new(notice).build().into()],
                    ]),
                    _ => Edit::Notice(notice),
                }
            }
            Err(UseCaseError::Refused(refusal)) => Edit::Notice(refusal.text().to_owned()),
            Err(UseCaseError::Db(error)) => read_failed(&error),
        })
    })
}
