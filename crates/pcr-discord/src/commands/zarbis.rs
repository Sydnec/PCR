//! `/zarbis [membre]` : les lettres de Zarbi d'un dresseur, réunies et manquantes. Retour de
//! `/pk zarbis` de la v1 à la demande du mainteneur : passer par la fiche de Zarbi dans `/pokedex`
//! était trop détourné pour suivre l'alphabet. Même panneau que le bouton du Pokédex, en privé.

use twilight_interactions::command::{CommandInputData, CommandModel, CreateCommand};
use twilight_model::{
    application::interaction::{Interaction, application_command::CommandData},
    user::User,
};

use crate::{
    Ctx,
    interactions::{EXPIRED, Reply},
    pokemon::dex::letters,
    ui,
};

#[derive(Debug, CommandModel, CreateCommand)]
#[command(
    name = "zarbis",
    desc = "Les lettres de Zarbi réunies et celles qui manquent"
)]
pub struct ZarbisCommand {
    #[command(desc = "Le dresseur dont vous voulez voir les Zarbi")]
    pub membre: Option<User>,
}

pub fn run(ctx: &Ctx, interaction: &Interaction, data: &CommandData) -> Reply {
    let membre = ZarbisCommand::from_interaction(CommandInputData::from(data.clone()))
        .ok()
        .and_then(|command| command.membre);
    let Some(reader) = interaction.author_id() else {
        return ui::ephemeral_text(EXPIRED).into();
    };
    let target = membre.map_or(crate::id(reader.get()), |user| crate::id(user.id.get()));
    let ctx = ctx.clone();
    Reply::later(true, async move { Ok(letters::show(&ctx, target).await) })
}
