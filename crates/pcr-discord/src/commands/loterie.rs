//! `/loterie` (`/pk loterie` en v1, retour demandé par le mainteneur après la 2.0) : le tirage du jour,
//! le même que Centre › Loterie, dans un panneau privé.

use twilight_interactions::command::{CommandModel, CreateCommand};
use twilight_model::application::interaction::Interaction;

use crate::{
    Ctx,
    interactions::{EXPIRED, Reply},
    pokemon::lottery,
    ui,
};

#[derive(Debug, CommandModel, CreateCommand)]
#[command(
    name = "loterie",
    desc = "Tente ta chance : un tirage par jour, un lot ou rien"
)]
pub struct LoterieCommand;

pub fn run(ctx: &Ctx, interaction: &Interaction) -> Reply {
    match interaction.author_id() {
        Some(user) => lottery::play(ctx, crate::id(user.get())),
        None => ui::ephemeral_text(EXPIRED).into(),
    }
}
