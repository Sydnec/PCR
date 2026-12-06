//! `/revendre pokemon|objet` (`/pk revendre` en v1, retour demandé par le mainteneur après la 2.0) :
//! ouvre en privé les doublons (menu de revente en lot, quantité dans une modale) ou le sac (menu de
//! revente des objets). Mêmes panneaux que Mon aventure : la revente d'un Pokémon précis reste sur
//! sa fiche, derrière une confirmation.

use twilight_interactions::command::{CommandInputData, CommandModel, CreateCommand};
use twilight_model::application::interaction::{Interaction, application_command::CommandData};

use crate::{
    Ctx,
    interactions::{EXPIRED, Reply},
    pokemon::{bag, duplicates},
    ui,
};

#[derive(Debug, CommandModel, CreateCommand)]
#[command(
    name = "revendre",
    desc = "Revend ce que tu as en trop contre des points"
)]
pub enum RevendreCommand {
    #[command(name = "pokemon")]
    Pokemon(PokemonCommand),
    #[command(name = "objet")]
    Objet(ObjetCommand),
}

#[derive(Debug, CommandModel, CreateCommand)]
#[command(
    name = "pokemon",
    desc = "Revend des Pokémon : un de chaque espèce est toujours conservé"
)]
pub struct PokemonCommand;

#[derive(Debug, CommandModel, CreateCommand)]
#[command(name = "objet", desc = "Revend un objet de ton inventaire")]
pub struct ObjetCommand;

pub fn run(ctx: &Ctx, interaction: &Interaction, data: &CommandData) -> Reply {
    let Some(user) = interaction.author_id() else {
        return ui::ephemeral_text(EXPIRED).into();
    };
    let Ok(command) = RevendreCommand::from_interaction(CommandInputData::from(data.clone()))
    else {
        return ui::ephemeral_text(EXPIRED).into();
    };
    let user = crate::id(user.get());
    let ctx = ctx.clone();
    Reply::later(true, async move {
        let edit = match command {
            RevendreCommand::Pokemon(_) => duplicates::trainer(&ctx, user, user, 0, false).await,
            RevendreCommand::Objet(_) => bag::edit(&ctx, user, user).await,
        };
        Ok(edit)
    })
}
