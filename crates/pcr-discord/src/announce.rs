//! Poste l'annonce de version (prod) ou l'aperçu des annonces à venir (dev), au premier READY. Une
//! grosse version part en plusieurs messages, chacun dans les limites d'un embed.

use pcr_app::announcements;
use pcr_core::changelog;
use twilight_model::{id::Id, util::Timestamp};
use twilight_util::builder::embed::{EmbedBuilder, EmbedFieldBuilder, EmbedFooterBuilder};

use crate::Ctx;

/// Vert des annonces v1.
const COLOR: u32 = 0x00_ff_00;

pub async fn run(ctx: Ctx) {
    let Some(channel_id) = ctx.app.instance.discord.changelog_channel_id else {
        return;
    };
    let pending = match announcements::pending(&ctx.app).await {
        Ok(Some(pending)) => pending,
        Ok(None) => return,
        Err(error) => {
            tracing::error!(%error, "cannot prepare the release announcement");
            return;
        }
    };

    let header = pending.title.chars().count()
        + pending.description.chars().count()
        + pending.footer.chars().count();
    let pages = changelog::pages(&pending.sections, header);
    for (index, fields) in pages.iter().enumerate() {
        // La suite d'une grosse version : les champs seuls, à la même couleur.
        let mut embed = EmbedBuilder::new().color(COLOR);
        if index == 0 {
            embed = embed
                .title(&pending.title)
                .description(&pending.description)
                .footer(EmbedFooterBuilder::new(pending.footer));
            if let Ok(now) = Timestamp::from_micros(ctx.app.clock.now().as_microsecond()) {
                embed = embed.timestamp(now);
            }
        }
        for (name, value) in fields {
            embed = embed.field(EmbedFieldBuilder::new(*name, value));
        }
        let embeds = [embed.build()];
        if let Err(error) = ctx
            .http
            .create_message(Id::new(channel_id))
            .embeds(&embeds)
            .await
        {
            tracing::warn!(%error, page = index, "cannot post the release announcement");
            // Le premier message n'est pas parti : on réessaiera au prochain démarrage. Une suite
            // perdue ne fait pas tout reposter.
            if index == 0 {
                return;
            }
            continue;
        }
        if index == 0
            && let Err(error) = announcements::mark_posted(&ctx.app, &pending).await
        {
            tracing::error!(%error, "announcement posted but not recorded");
        }
    }
}
