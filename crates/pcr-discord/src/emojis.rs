//! Les emojis d'application du bot (`pcr_core::pokemon::emojis`) : au premier READY, la liste de
//! ceux que l'application a déjà, le téléversement de ceux qui manquent (images de PokéAPI rognées
//! par `pcr_app::pokemon::images::emoji`), puis leur mise en service. Un emoji raté s'omet : l'objet
//! garde l'icône de la config, et le prochain démarrage réessaie.

use std::{collections::BTreeMap, time::Duration};

use base64::Engine as _;
use pcr_core::pokemon::emojis;

use crate::Ctx;

/// Le délai de téléchargement d'une image : un dépôt lent ne retient pas les suivantes.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(15);

pub(crate) async fn sync(ctx: Ctx) {
    let mut found = match list(&ctx).await {
        Ok(found) => found,
        Err(error) => {
            tracing::warn!(%error, "listing the application emojis failed, config icons stay");
            return;
        }
    };
    // Ceux qu'on a déjà, tout de suite : les téléversements prennent quelques secondes chacun.
    if let Err(error) = pcr_app::emojis::install(&ctx.app, found.clone()).await {
        tracing::error!(
            ?error,
            "reloading the config with the application emojis failed"
        );
    }
    let tree = ctx.app.config.load().tree.clone();
    let missing: Vec<_> = emojis::wanted(&tree)
        .into_iter()
        .filter(|wanted| !found.contains_key(&wanted.name))
        .collect();
    if missing.is_empty() {
        return;
    }
    let mut added = 0_usize;
    for wanted in missing {
        let Some(png) =
            pcr_app::pokemon::images::emoji(&*ctx.web, &wanted.url, DOWNLOAD_TIMEOUT).await
        else {
            continue;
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
                Ok(emoji) => {
                    found.insert(
                        wanted.name.clone(),
                        emojis::mention(&wanted.name, emoji.id.get(), emoji.animated),
                    );
                    added += 1;
                }
                Err(error) => {
                    tracing::warn!(%error, name = wanted.name, "reading a new emoji failed");
                }
            },
            Err(error) => {
                tracing::warn!(%error, name = wanted.name, "uploading an emoji failed");
            }
        }
    }
    tracing::info!(added, "application emojis uploaded");
    if let Err(error) = pcr_app::emojis::install(&ctx.app, found).await {
        tracing::error!(
            ?error,
            "reloading the config with the application emojis failed"
        );
    }
}

/// Les emojis de l'application, nom → `<:nom:id>`.
async fn list(ctx: &Ctx) -> anyhow::Result<BTreeMap<String, String>> {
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
            (emoji.name, mention)
        })
        .collect())
}
