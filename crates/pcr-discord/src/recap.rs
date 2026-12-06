//! « Mon récap » : le bouton sous le récap annuel répond à celui qui clique, en privé, avec ses
//! chiffres de l'année que porte le bouton. Rien n'est enregistré : le bouton marche tant que le
//! fichier de stats de cette année existe.

use pcr_app::recap::{self, Personal};
use pcr_core::recap::mine;
use twilight_model::application::interaction::Interaction;

use crate::{
    Ctx,
    interactions::{Edit, Reply},
    ui,
};

/// Les boutons du récap annuel.
pub const PREFIX: &str = "recap|";

const FAILED: &str = "❌ Erreur lors du calcul de ton récap.";

pub fn button(ctx: &Ctx, interaction: &Interaction, custom_id: &str) -> Reply {
    let (Some(year), Some(user)) = (
        mine::year_of(custom_id),
        interaction.author_id().map(|id| crate::id(id.get())),
    ) else {
        return ui::ephemeral_text(mine::INVALID).into();
    };
    let app = ctx.app.clone();
    Reply::later(true, async move {
        Ok(match recap::mine(&app, year, user).await {
            Ok(Personal::Told(announcement)) => {
                Edit::Panel(crate::pokemon::season::announcement(None, &announcement))
            }
            Ok(Personal::Silent(text)) => Edit::Text(text),
            Err(error) => {
                tracing::error!(?error, year, "personal recap failed");
                Edit::Text(FAILED.to_owned())
            }
        })
    })
}
