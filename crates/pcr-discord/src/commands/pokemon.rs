//! `/pokemon [membre]` et le clic droit › Aventure sur un membre : Mon aventure (`pokemon::adventure`),
//! d'où s'ouvrent la boîte, le sac et le Pokédex. Remplace `/pk boite`, `/pk verrou`, `/pk renommer`,
//! `/pk inventaire` et `/pk web`. Celle d'un autre dresseur se lit sans rien y changer. Réponses
//! privées.

use twilight_interactions::command::{CommandInputData, CommandModel, CreateCommand};
use twilight_model::{
    application::{
        command::{Command, CommandType},
        interaction::{Interaction, application_command::CommandData},
    },
    user::User,
};
use twilight_util::builder::command::CommandBuilder;

use crate::{
    Ctx,
    interactions::{EXPIRED, Reply},
    pokemon::adventure,
    ui,
};

/// Le nom de la commande de clic droit, celui qu'affiche le menu Applications.
pub const USER_COMMAND: &str = "Aventure";

#[derive(Debug, CommandModel, CreateCommand)]
#[command(
    name = "pokemon",
    desc = "Mon aventure : ta boîte, tes Pokémon un par un, ton sac"
)]
pub struct PokemonCommand {
    #[command(desc = "Le dresseur dont tu veux voir l'aventure")]
    pub membre: Option<User>,
}

/// Le clic droit › Aventure (une commande de membre n'a pas de description).
pub fn user_command() -> Command {
    CommandBuilder::new(USER_COMMAND, "", CommandType::User).build()
}

pub fn run(ctx: &Ctx, interaction: &Interaction, data: &CommandData) -> Reply {
    let Some(viewer) = interaction.author_id() else {
        return ui::ephemeral_text(EXPIRED).into();
    };
    let viewer = crate::id(viewer.get());
    let membre = PokemonCommand::from_interaction(CommandInputData::from(data.clone()))
        .ok()
        .and_then(|command| command.membre);
    let owner = membre.map_or(viewer, |user| crate::id(user.id.get()));
    adventure::open(ctx, viewer, owner)
}

/// Le clic droit › Aventure : l'aventure du membre visé.
pub fn user(ctx: &Ctx, interaction: &Interaction, data: &CommandData) -> Reply {
    match (interaction.author_id(), data.target_id) {
        (Some(viewer), Some(target)) => {
            adventure::open(ctx, crate::id(viewer.get()), crate::id(target.get()))
        }
        _ => ui::ephemeral_text(EXPIRED).into(),
    }
}
