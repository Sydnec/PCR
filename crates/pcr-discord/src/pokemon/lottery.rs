//! Le tirage du jour (`/pk loterie` en v1), depuis le Centre ou Mon aventure : un panneau privé qui dit
//! le lot, « rien cette fois » ou « déjà joué », et l'heure du prochain tirage. Textes de la v1, dont
//! l'embed devient un conteneur.

use std::fmt::Write as _;

use pcr_app::{
    error::UseCaseError,
    pokemon::lottery::{self as cases, Outcome},
};
use pcr_core::pokemon::lottery as rules;
use twilight_util::builder::message::{ContainerBuilder, TextDisplayBuilder};

use crate::{
    Ctx,
    interactions::{Edit, Reply},
};

/// Les couleurs de la v1 : gris sans lot, ocre avec.
const GREY: u32 = 0x4f_54_5c;
const OCHRE: u32 = 0xc2_7c_0e;

/// Le tirage de celui qui clique, dans un nouveau panneau privé.
pub(crate) fn play(ctx: &Ctx, user: i64) -> Reply {
    let ctx = ctx.clone();
    Reply::later(true, async move {
        let drawn = match cases::play(&ctx.app, user, &mut pcr_app::App::rng()).await {
            Ok(drawn) => drawn,
            Err(UseCaseError::Refused(refusal)) => {
                return Ok(Edit::Text(refusal.text().to_owned()));
            }
            Err(UseCaseError::Db(error)) => {
                tracing::error!(?error, "a lottery draw failed");
                return Ok(Edit::Text(rules::FAILED.to_owned()));
            }
        };
        let (color, mut body) = match drawn.outcome {
            Outcome::Played => (GREY, rules::PLAYED.to_owned()),
            Outcome::Nothing => (GREY, rules::NOTHING.to_owned()),
            Outcome::Won(prize) => {
                let mut text = rules::won(&prize.emoji, prize.quantity, &prize.label);
                if let Some(notice) = prize.notice {
                    let _ = write!(text, " {notice}");
                }
                if let Some(description) = prize.description {
                    let _ = write!(text, "\n*{description}*");
                }
                (OCHRE, text)
            }
        };
        let _ = write!(body, "\n{}", rules::next_line(drawn.next_at));
        Ok(Edit::Panel(vec![
            ContainerBuilder::new()
                .accent_color(Some(color))
                .component(TextDisplayBuilder::new(format!("### {}\n{body}", rules::TITLE)).build())
                .build()
                .into(),
        ]))
    })
}
