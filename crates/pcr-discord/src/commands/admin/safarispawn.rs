//! `/admin safarispawn [joueur] [pause]` : ouvre un parc safari, pour un événement ou pour
//! dédommager un dresseur. Sans `joueur`, c'est l'événement public (les apparitions se suspendent) ;
//! avec, le parc lui est réservé et le salon continue sa vie. Le délai entre deux parcs est ignoré,
//! c'est tout l'intérêt d'une ouverture manuelle ; un seul parc public à la fois, lui, tient. Textes
//! de la v1.

use pcr_app::{error::UseCaseError, pokemon::safari};
use pcr_core::pokemon::safari::text;
use twilight_interactions::command::{CommandModel, CreateCommand, ResolvedUser};

use crate::{
    Ctx,
    interactions::{Edit, Reply},
    ui,
};

const FAILED: &str = "❌ Erreur lors de l'ouverture du parc safari.";

#[derive(Debug, CommandModel, CreateCommand)]
#[command(
    name = "safarispawn",
    desc = "Ouvre un parc safari (événement public, ou offert à un dresseur)"
)]
pub struct SafarispawnCommand {
    #[command(desc = "Réserve le parc à ce dresseur (les apparitions ne sont pas suspendues)")]
    pub joueur: Option<ResolvedUser>,
    #[command(
        desc = "Suspendre les apparitions (false les relance, même si un parc les avait gelées)"
    )]
    pub pause: Option<bool>,
}

pub fn run(ctx: &Ctx, command: SafarispawnCommand, admin: u64) -> Reply {
    let app = ctx.app.clone();
    let target = command.joueur.map(|user| {
        (
            crate::id(user.resolved.id.get()),
            ui::display_name(&user.resolved).to_owned(),
        )
    });
    let opening = safari::Opening {
        opened_by: i64::try_from(admin).ok(),
        reserved_for: target.as_ref().map(|(id, _)| *id),
        pause: command.pause,
        ignore_cooldown: true,
    };
    Reply::later(true, async move {
        Ok(Edit::Text(match safari::open(&app, &opening).await {
            Ok(opened) => {
                tracing::info!(
                    admin,
                    park = opened.park,
                    "safari park opened by /admin safarispawn"
                );
                text::park_opened(
                    opened.park,
                    target.as_ref().map(|(_, name)| name.as_str()),
                    opened.paused,
                    opened.resumed,
                )
            }
            Err(UseCaseError::Refused(refusal)) => refusal.text().to_owned(),
            Err(UseCaseError::Db(error)) => {
                tracing::error!(?error, "opening a safari park failed");
                FAILED.to_owned()
            }
        }))
    })
}
