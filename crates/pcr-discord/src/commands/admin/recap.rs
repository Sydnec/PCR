//! `/admin recap-annuel apercu` : le récap de l'année en cours, tel qu'il partirait maintenant, en
//! privé. Le vrai part le 1er janvier dans le salon du récap ; rien n'est publié ni enregistré ici.

use pcr_app::recap;
use twilight_interactions::command::{CommandModel, CreateCommand};

use crate::{
    Ctx,
    interactions::{Edit, Reply},
};

#[derive(Debug, CommandModel, CreateCommand)]
#[command(name = "recap-annuel", desc = "Le récap annuel du 1er janvier")]
pub enum RecapCommand {
    #[command(name = "apercu")]
    Apercu(ApercuCommand),
}

#[derive(Debug, CommandModel, CreateCommand)]
#[command(
    name = "apercu",
    desc = "Aperçu du récap de l'année en cours (rien n'est publié)"
)]
pub struct ApercuCommand;

const FAILED: &str = "❌ Erreur lors du calcul de l'aperçu du récap annuel.";
const NOTHING: &str = "📭 Le récap de cette année n'a encore rien à raconter.";

pub fn preview(ctx: &Ctx) -> Reply {
    let app = ctx.app.clone();
    Reply::later(true, async move {
        Ok(match recap::preview(&app).await {
            Ok(Some(announcement)) => {
                Edit::Panel(crate::pokemon::season::announcement(None, &announcement))
            }
            Ok(None) => Edit::Text(NOTHING.to_owned()),
            Err(error) => {
                tracing::error!(?error, "annual recap preview failed");
                Edit::Text(FAILED.to_owned())
            }
        })
    })
}
