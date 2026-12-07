//! `/zarbi texte` : le message publié dans le salon, chaque lettre en emoji de Zarbi, le reste tel
//! quel (une image dessinée, comme en v1, quand un emoji manque : `pcr_app::pokemon::unown`). Hors
//! du Centre à la demande du mainteneur en v1 : c'est une façon
//! d'écrire, pas une action du jeu. Les refus sont privés ; la réponse publique se diffère, le
//! temps de dessiner, et s'efface au profit d'un refus privé si l'image n'a pas pu se faire.

use pcr_app::{error::UseCaseError, pokemon::unown};
use pcr_core::pokemon::unown as rules;
use twilight_interactions::command::{CommandInputData, CommandModel, CreateCommand};
use twilight_model::application::interaction::{Interaction, application_command::CommandData};
use twilight_util::builder::message::TextDisplayBuilder;

use crate::{
    Ctx, id,
    interactions::{Edit, Reply},
    ui,
};

/// Le nom de l'image jointe, celui de la v1.
const IMAGE: &str = "zarbi.png";
/// Les plafonds de Discord : un message texte, le texte d'un panneau v2.
const MESSAGE_MAX: usize = 2000;
const PANEL_TEXT_MAX: usize = 4000;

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
    // Les emojis du bot d'abord : un texte se lit, se cite et se copie, et part sans rien dessiner.
    // Un message trop long pour un texte passe en panneau ; au-delà, ou sans l'emoji d'une lettre,
    // l'image de la v1 prend le relais.
    if let Some(text) = unown::emoji_text(&ctx.app, &prepared) {
        let length = text.chars().count();
        if length <= MESSAGE_MAX {
            return Reply::later(false, async move { Ok(Edit::Text(text)) });
        }
        if length <= PANEL_TEXT_MAX {
            return Reply::later(false, async move {
                Ok(Edit::Panel(vec![
                    TextDisplayBuilder::new(text).build().into(),
                ]))
            });
        }
    }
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
