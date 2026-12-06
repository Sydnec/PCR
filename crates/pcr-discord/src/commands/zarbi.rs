//! `/zarbi texte` : un message écrit en Zarbi, publié dans le salon, une illustration par lettre
//! (`pcr_app::pokemon::unown`). Hors du Centre à la demande du mainteneur en v1 : c'est une façon
//! d'écrire, pas une action du jeu. Les refus sont privés ; la réponse publique se diffère, le
//! temps de dessiner, et s'efface au profit d'un refus privé si l'image n'a pas pu se faire.

use pcr_app::{error::UseCaseError, pokemon::unown};
use pcr_core::pokemon::unown as rules;
use twilight_interactions::command::{CommandInputData, CommandModel, CreateCommand};
use twilight_model::application::interaction::{Interaction, application_command::CommandData};

use crate::{
    Ctx, id,
    interactions::{Edit, Reply},
    ui,
};

/// Le nom de l'image jointe, celui de la v1.
const IMAGE: &str = "zarbi.png";

#[derive(Debug, CommandModel, CreateCommand)]
#[command(
    name = "zarbi",
    desc = "Écris un message en Zarbi, avec les lettres que tu as réunies"
)]
pub struct ZarbiCommand {
    #[command(desc = "Le message à écrire")]
    pub texte: String,
}

pub async fn run(ctx: &Ctx, interaction: &Interaction, data: &CommandData) -> Reply {
    let (Ok(command), Some(user)) = (
        ZarbiCommand::from_interaction(CommandInputData::from(data.clone())),
        interaction.author_id(),
    ) else {
        return ui::ephemeral_text(rules::READ_FAILED).into();
    };
    let prepared = match unown::prepare(&ctx.app, id(user.get()), &command.texte).await {
        Ok(prepared) => prepared,
        Err(UseCaseError::Refused(refusal)) => return ui::ephemeral_text(refusal.text()).into(),
        Err(UseCaseError::Db(error)) => {
            tracing::error!(?error, "reading the unown letters failed");
            return ui::ephemeral_text(rules::READ_FAILED).into();
        }
    };
    let ctx = ctx.clone();
    Reply::later(false, async move {
        Ok(match unown::draw(&ctx.app, &*ctx.web, prepared).await {
            Some(png) => Edit::Image {
                components: Vec::new(),
                name: IMAGE.to_owned(),
                png,
            },
            None => Edit::Withdraw(rules::UNREACHABLE.to_owned()),
        })
    })
}
