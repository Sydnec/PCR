//! Le bilan de saison sur Discord : son message public (`season_recap`, relu dans les statistiques
//! enregistrées), l'aperçu de `/admin saison`, et l'annonce d'une génération qui s'ouvre. Les embeds
//! de la v1 deviennent un conteneur par bloc, sous l'en-tête ; les mentions des podiums n'appellent
//! personne. Textes de la v1 (`pcr_core::pokemon::season::text`).

use pcr_app::{
    App,
    outbox::Announcement,
    pokemon::season::{self, Preview},
};
use pcr_core::pokemon::season::{Stats, text};
use twilight_model::channel::message::{Component, component::ButtonStyle};
use twilight_util::builder::message::{
    ActionRowBuilder, ButtonBuilder, ContainerBuilder, TextDisplayBuilder,
};

use crate::{
    Ctx,
    interactions::{Edit, Reply},
    public_messages::{RenderFuture, Rendered},
};

const FAILED: &str = "❌ Erreur lors du calcul de l'aperçu de la saison.";

/// L'en-tête puis un conteneur par bloc ; sans bloc, l'en-tête seul.
fn components(app: &App, stats: &Stats, header: &str) -> (Vec<Component>, bool) {
    let blocks = text::blocks(&app.game_config().pokemon, stats, header);
    let empty = blocks.is_empty();
    let mut components: Vec<Component> = vec![TextDisplayBuilder::new(header).build().into()];
    components.extend(blocks.iter().map(|block| {
        Component::from(
            ContainerBuilder::new()
                .accent_color(Some(block.color))
                .component(TextDisplayBuilder::new(block.text()).build())
                .build(),
        )
    }));
    (components, empty)
}

/// Le message d'un bilan publié (`public_messages` de type `season_recap`, entité : la saison).
pub(crate) fn render(app: &App, season: i64) -> RenderFuture<'_> {
    Box::pin(async move {
        Ok(season::published(app, season).await?.map(|stats| {
            let (components, _) = components(app, &stats, &text::header(&stats));
            Rendered {
                components,
                ping_roles: Vec::new(),
                ping_users: Vec::new(),
                embeds: Vec::new(),
                content: None,
            }
        }))
    })
}

/// `/admin saison` : l'aperçu de la saison en cours, en privé. Rien n'est publié ni enregistré.
pub(crate) fn preview(ctx: &Ctx) -> Reply {
    let app = ctx.app.clone();
    Reply::later(true, async move {
        Ok(match season::preview(&app).await {
            Ok(Preview::Ready(stats)) => {
                // L'en-tête dit « rien à raconter » selon les blocs, qu'il faut donc compter avant.
                let empty = text::blocks(&app.game_config().pokemon, &stats, "").is_empty();
                let header = text::preview_header(&stats, empty);
                Edit::Panel(components(&app, &stats, &header).0)
            }
            Ok(Preview::Unknown(generation)) => Edit::Text(text::preview_unknown(generation)),
            Err(error) => {
                tracing::error!(?error, "season preview failed");
                Edit::Text(FAILED.to_owned())
            }
        })
    })
}

/// Une annonce (génération, récap annuel) : l'appel du rôle au-dessus, puis le conteneur et son
/// bouton.
pub(crate) fn announcement(role: Option<i64>, announcement: &Announcement) -> Vec<Component> {
    let mut components: Vec<Component> = Vec::new();
    if let Some(role) = role {
        components.push(
            TextDisplayBuilder::new(format!("<@&{role}>"))
                .build()
                .into(),
        );
    }
    let mut container = ContainerBuilder::new()
        .accent_color(Some(announcement.color))
        .component(
            TextDisplayBuilder::new(format!("## {}\n{}", announcement.title, announcement.body))
                .build(),
        );
    if let Some(button) = &announcement.button {
        container = container.component(
            ActionRowBuilder::new()
                .component(
                    ButtonBuilder::new(ButtonStyle::Primary)
                        .custom_id(&button.custom_id)
                        .label(&button.label)
                        .build(),
                )
                .build(),
        );
    }
    components.push(container.build().into());
    components
}
