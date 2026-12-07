//! Les emojis d'application du bot (`pcr_core::pokemon::emojis`) : au premier READY, la liste de
//! ceux que l'application a déjà, le téléversement de ceux qui manquent (images de PokéAPI rognées
//! par `pcr_app::pokemon::images::emoji`), puis leur mise en service. Un emoji raté s'omet : l'objet
//! garde l'icône de la config, et le prochain démarrage réessaie.
//!
//! Quand les images du code changent (`emojis::IMAGES_VERSION`), les emojis déjà là sont remplacés
//! une fois : l'image neuve se prépare d'abord, l'ancien emoji ne s'efface qu'ensuite (Discord
//! refuse deux emojis du même nom), si bien qu'une source injoignable laisse l'ancien en place.

use std::{collections::BTreeMap, time::Duration};

use base64::Engine as _;
use pcr_core::pokemon::emojis;
use twilight_model::id::{Id, marker::EmojiMarker};

use crate::Ctx;

/// Le délai de téléchargement d'une image : un dépôt lent ne retient pas les suivantes.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(15);

/// Un emoji de l'application : son identifiant et sa mention `<:nom:id>`.
type Existing = BTreeMap<String, (Id<EmojiMarker>, String)>;

pub(crate) async fn sync(ctx: Ctx) {
    let existing = match list(&ctx).await {
        Ok(existing) => existing,
        Err(error) => {
            tracing::warn!(%error, "listing the application emojis failed, config icons stay");
            return;
        }
    };
    let mut found: BTreeMap<String, String> = existing
        .iter()
        .map(|(name, (_, mention))| (name.clone(), mention.clone()))
        .collect();
    // Ceux qu'on a déjà, tout de suite : les téléversements prennent quelques secondes chacun.
    install(&ctx, found.clone()).await;
    let outdated = match pcr_app::emojis::images_outdated(&ctx.app).await {
        Ok(outdated) => outdated,
        Err(error) => {
            tracing::warn!(?error, "reading the emoji images version failed");
            false
        }
    };
    let tree = ctx.app.config.load().tree.clone();
    let todo: Vec<_> = emojis::wanted(&tree)
        .into_iter()
        .filter(|wanted| outdated || !existing.contains_key(&wanted.name))
        .collect();
    let (mut added, mut failed) = (0_usize, 0_usize);
    for wanted in todo {
        match upload(&ctx, &wanted, existing.get(&wanted.name).map(|(id, _)| *id)).await {
            Upload::Done(mention) => {
                found.insert(wanted.name.clone(), mention);
                added += 1;
            }
            Upload::Kept => failed += 1,
            Upload::Lost => {
                found.remove(&wanted.name);
                failed += 1;
            }
        }
    }
    if added > 0 || failed > 0 {
        tracing::info!(added, failed, outdated, "application emojis uploaded");
    }
    // Un remplacement incomplet se reprend en entier au démarrage suivant.
    if outdated
        && failed == 0
        && let Err(error) = pcr_app::emojis::images_refreshed(&ctx.app).await
    {
        tracing::warn!(?error, "noting the emoji images version failed");
    }
    install(&ctx, found).await;
}

/// Ce qu'est devenu un emoji à (re)téléverser.
enum Upload {
    /// Téléversé : sa mention.
    Done(String),
    /// Raté avant d'effacer l'ancien, qui reste (ou rien, s'il n'y en avait pas).
    Kept,
    /// L'ancien effacé, le nouveau refusé : plus d'emoji sous ce nom.
    Lost,
}

async fn upload(ctx: &Ctx, wanted: &emojis::Wanted, old: Option<Id<EmojiMarker>>) -> Upload {
    let mut png = None;
    for url in &wanted.urls {
        png = pcr_app::pokemon::images::emoji(&*ctx.web, url, DOWNLOAD_TIMEOUT).await;
        if png.is_some() {
            break;
        }
    }
    let Some(png) = png else {
        return Upload::Kept;
    };
    if let Some(old) = old
        && let Err(error) = ctx
            .http
            .delete_application_emoji(ctx.application_id, old)
            .await
    {
        tracing::warn!(%error, name = wanted.name, "deleting an outdated emoji failed");
        return Upload::Kept;
    }
    let lost = if old.is_some() {
        Upload::Lost
    } else {
        Upload::Kept
    };
    let image = format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(png)
    );
    let created = ctx
        .http
        .add_application_emoji(ctx.application_id, &wanted.name, &image)
        .await;
    match created {
        Ok(response) => match response.model().await {
            Ok(emoji) => Upload::Done(emojis::mention(
                &wanted.name,
                emoji.id.get(),
                emoji.animated,
            )),
            Err(error) => {
                tracing::warn!(%error, name = wanted.name, "reading a new emoji failed");
                lost
            }
        },
        Err(error) => {
            tracing::warn!(%error, name = wanted.name, "uploading an emoji failed");
            lost
        }
    }
}

async fn install(ctx: &Ctx, found: BTreeMap<String, String>) {
    if let Err(error) = pcr_app::emojis::install(&ctx.app, found).await {
        tracing::error!(
            ?error,
            "reloading the config with the application emojis failed"
        );
    }
}

/// Les emojis de l'application, par nom.
async fn list(ctx: &Ctx) -> anyhow::Result<Existing> {
    let list = ctx
        .http
        .get_application_emojis(ctx.application_id)
        .await?
        .model()
        .await?;
    Ok(list
        .items
        .into_iter()
        .map(|emoji| {
            let mention = emojis::mention(&emoji.name, emoji.id.get(), emoji.animated);
            (emoji.name, (emoji.id, mention))
        })
        .collect())
}
