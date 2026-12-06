//! `/echange [membre]` (`/pk echange` en v1, retour demandé par le mainteneur après la 2.0) : ouvre le
//! brouillon privé d'un échange, comme Centre › 🤝 Échanges ou le clic droit › Échanger. Sans membre,
//! l'offre est ouverte à tous. Les options de la v1 (côtés tapés à la main) ne reviennent pas : le
//! brouillon les remplace, avec ses menus.

use twilight_interactions::command::{CommandInputData, CommandModel, CreateCommand};
use twilight_model::{
    application::interaction::{Interaction, application_command::CommandData},
    user::User,
};

use crate::{
    Ctx,
    interactions::{EXPIRED, Reply},
    pokemon::trades,
    ui,
};

#[derive(Debug, CommandModel, CreateCommand)]
#[command(
    name = "echange",
    desc = "Propose un échange : Pokémon, points ou objets"
)]
pub struct EchangeCommand {
    #[command(desc = "Le destinataire (vide : ouverte à tous)")]
    pub membre: Option<User>,
}

pub fn run(ctx: &Ctx, interaction: &Interaction, data: &CommandData) -> Reply {
    let Some(author) = interaction.author_id() else {
        return ui::ephemeral_text(EXPIRED).into();
    };
    let membre = EchangeCommand::from_interaction(CommandInputData::from(data.clone()))
        .ok()
        .and_then(|command| command.membre);
    if membre.as_ref().is_some_and(|user| user.bot) {
        return ui::ephemeral_text(pcr_core::pokemon::trades::draft::BOT).into();
    }
    let channel = interaction
        .channel
        .as_ref()
        .map(|channel| crate::id(channel.id.get()));
    let to = membre.map(|user| crate::id(user.id.get()));
    trades::open(ctx, crate::id(author.get()), to, channel)
}
