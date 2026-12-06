//! Les emojis d'application du bot en service (`pcr_core::pokemon::emojis`) : `pcr-discord` les lit
//! (et téléverse ceux qui manquent) à chaque connexion, puis les installe ici. La config se recharge
//! aussitôt avec eux : objets et balls les montrent partout, Discord comme site.

use std::{collections::BTreeMap, sync::Arc};

use pcr_core::pokemon::emojis;
use pcr_db::DbError;

use crate::{App, config};

/// Met `found` (nom → `<:nom:id>`) en service et recharge la config s'il a changé.
pub async fn install(app: &App, found: BTreeMap<String, String>) -> Result<(), DbError> {
    if **app.emojis.load() == found {
        return Ok(());
    }
    app.emojis.store(Arc::new(found));
    config::reload(app).await
}

/// L'emoji d'une forme de Zarbi, s'il est en service.
pub fn unown(app: &App, form: &str) -> Option<String> {
    app.emojis.load().get(&emojis::unown_name(form)).cloned()
}
