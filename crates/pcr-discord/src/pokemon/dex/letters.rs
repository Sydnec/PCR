//! Les lettres de Zarbi d'un dresseur : celles qu'il a réunies, avec leur nombre et leurs shiny, et
//! celles qui manquent, sur les formes de la génération ouverte. Zarbi n'a qu'une entrée de Pokédex :
//! c'est ici qu'on suit l'alphabet. Textes de la v1.

use std::fmt::Write as _;

use pcr_app::{
    App,
    error::UseCaseError,
    pokemon::dex::{self, Letters},
};
use pcr_core::{format, pokemon::dex::progress};
use twilight_model::channel::message::{Component, component::UnfurledMediaItem};
use twilight_util::builder::message::{
    ContainerBuilder, SectionBuilder, TextDisplayBuilder, ThumbnailBuilder,
};

use super::trainer_name;
use crate::{Ctx, interactions::Edit};

/// La couleur des lettres en v1.
const GREY: u32 = 0x4f_54_5c;
const READ_FAILED: &str = "❌ Impossible de lire la collection.";

/// Les lettres de `user`, dans un panneau privé à part. Un refus (un bouton d'avant la fermeture de
/// la 2ᵉ génération) ou une lecture ratée s'y dit à la place.
pub(crate) async fn show(ctx: &Ctx, user: i64) -> Edit {
    match dex::letters(&ctx.app, user).await {
        Ok(letters) => {
            let name = trainer_name(ctx, user).await;
            Edit::Panel(vec![panel(&ctx.app, &letters, &name)])
        }
        Err(UseCaseError::Refused(refusal)) => Edit::Notice(refusal.text().to_owned()),
        Err(UseCaseError::Db(error)) => {
            tracing::error!(?error, "reading unown letters failed");
            Edit::Notice(READ_FAILED.to_owned())
        }
    }
}

/// Le panneau des lettres de `name` (échappé). Chaque lettre réunie porte l'emoji de son Zarbi,
/// quand le bot l'a.
pub(crate) fn panel(app: &App, letters: &Letters, name: &str) -> Component {
    let known = letters.letters.len();
    let mine: Vec<_> = letters
        .letters
        .iter()
        .filter(|letter| letter.total > 0)
        .collect();
    let shinies = mine.iter().filter(|letter| letter.shiny > 0).count();
    let (percent, bar) = progress(mine.len(), known);
    let mut header = format!(
        "### 🔤 Zarbi de {name}\n{bar}\n**{}** / {known} formes ({percent} %)",
        mine.len()
    );
    if shinies > 0 {
        let _ = write!(header, " · ✨ {shinies} en shiny");
    }
    let owned = mine
        .iter()
        .map(|letter| {
            let mut text = pcr_app::emojis::unown(app, letter.form.key)
                .map(|emoji| format!("{emoji} "))
                .unwrap_or_default();
            let _ = write!(text, "**{}**", letter.form.name);
            if letter.total > 1 {
                let _ = write!(text, " ×{}", format::number(letter.total));
            }
            if letter.shiny > 0 {
                text.push_str(" ✨");
                if letter.shiny > 1 {
                    text.push_str(&format::number(letter.shiny));
                }
            }
            text
        })
        .collect::<Vec<_>>()
        .join(" · ");
    let missing: Vec<&str> = letters
        .letters
        .iter()
        .filter(|letter| letter.total == 0)
        .map(|letter| letter.form.name)
        .collect();
    let body = format!(
        "**Réunies**\n{}\n**Manquantes**\n{}",
        if owned.is_empty() {
            "Aucune pour l'instant."
        } else {
            &owned
        },
        if missing.is_empty() {
            "Aucune : l'alphabet est complet ! 🎉".to_owned()
        } else {
            missing.join(" ")
        }
    );
    let thumbnail = ThumbnailBuilder::new(UnfurledMediaItem {
        url: letters.species.sprite_url(false, None),
        proxy_url: None,
        height: None,
        width: None,
        content_type: None,
    })
    .build();
    let container = ContainerBuilder::new()
        .accent_color(Some(GREY))
        .component(
            SectionBuilder::new(thumbnail)
                .component(TextDisplayBuilder::new(header).build())
                .build(),
        )
        .component(TextDisplayBuilder::new(body).build())
        .component(
            TextDisplayBuilder::new(
                "-# Chaque Zarbi tire sa lettre à parts égales en naissant : apparition, parc ou œuf.",
            )
            .build(),
        );
    container.build().into()
}
