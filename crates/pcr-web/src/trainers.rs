//! Les dresseurs tels que le site les montre : pseudo sur le serveur et avatar, comme une mention.
//! Le bot v2 ne garde pas les membres en cache : l'annuaire du serveur est relu au plus toutes les
//! `web.accessCacheSeconds`, en mémoire (un cache, pas un état de jeu). Un dresseur parti du serveur
//! garde son identifiant, sans nom ; une panne de Discord aussi, sans faire échouer la page.

use std::{collections::HashMap, sync::Arc};

use pcr_app::members::Card;
use serde_json::{Value, json};
use tokio::sync::Mutex;

use crate::Site;

type Cards = Arc<HashMap<i64, Card>>;

#[derive(Debug, Default)]
pub struct Trainers {
    /// L'annuaire et le moment (ms) où il périme. Un verrou asynchrone : deux pages ouvertes en même
    /// temps n'interrogent Discord qu'une fois.
    cached: Mutex<Option<(Cards, i64)>>,
}

impl Trainers {
    /// L'annuaire du serveur ; `None` si Discord ne répond pas.
    pub async fn cards(&self, site: &Site) -> Option<Cards> {
        let now = site.app.clock.now_ms();
        let mut cached = self.cached.lock().await;
        if let Some((cards, until)) = cached.as_ref()
            && *until > now
        {
            return Some(Arc::clone(cards));
        }
        match site.discord.cards().await {
            Ok(list) => {
                let cards: Cards = Arc::new(list.into_iter().map(|card| (card.id, card)).collect());
                let keep = i64::from(site.app.game_config().web.access_cache_seconds) * 1000;
                *cached = Some((Arc::clone(&cards), now + keep));
                Some(cards)
            }
            Err(error) => {
                tracing::warn!(%error, "reading the server members for the site failed");
                None
            }
        }
    }
}

/// `{ id, name, avatar }` : `name` et `avatar` à `null` pour un dresseur inconnu du serveur.
pub fn json(cards: Option<&HashMap<i64, Card>>, user: i64) -> Value {
    let card = cards.and_then(|cards| cards.get(&user));
    json!({
        "id": user.to_string(),
        "name": card.map(|card| card.name.as_str()),
        "avatar": card.map(|card| card.avatar.as_str()),
    })
}
