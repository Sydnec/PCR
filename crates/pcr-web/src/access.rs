//! Qui entre : les membres du serveur qui portent le rôle par défaut (`discord.default_role_id`),
//! revérifié à chaque requête connectée. Discord répond par le bot ; pour ne pas l'interroger à
//! chaque clic, la décision est retenue un moment, en mémoire (un cache, pas un état de jeu) :
//! - un accès accordé, `web.accessCacheSeconds` : un membre privé du rôle sort au plus tard après ce
//!   délai ;
//! - le refus d'un membre parti, `web.accessDenialCacheSeconds` : une session encore valable ne
//!   suffit pas à enchaîner les appels ;
//! - le refus d'un membre présent sans le rôle n'est pas retenu : lui rendre le rôle vaut aussitôt.

use std::{collections::HashMap, sync::Mutex};

use pcr_app::App;

use crate::{discord::Discord, error::ApiError};

/// Pourquoi un visiteur n'entre pas ; le mot est celui de l'adresse d'échec de la connexion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Denial {
    /// Pas (ou plus) membre du serveur.
    Member,
    /// Membre, sans le rôle par défaut.
    Role,
}

impl Denial {
    pub fn reason(self) -> &'static str {
        match self {
            Self::Member => "membre",
            Self::Role => "role",
        }
    }
}

#[derive(Debug, Default)]
pub struct Access {
    decisions: Mutex<HashMap<i64, (Option<Denial>, i64)>>,
}

impl Access {
    /// `None` : il entre. Une panne de Discord n'est pas une porte fermée : elle remonte (502).
    pub async fn check(
        &self,
        app: &App,
        discord: &dyn Discord,
        user: i64,
    ) -> Result<Option<Denial>, ApiError> {
        let now = app.clock.now_ms();
        if let Some((decision, until)) = self.lock().get(&user).copied()
            && until > now
        {
            return Ok(decision);
        }
        let roles = discord.member_roles(user).await.map_err(|error| {
            tracing::warn!(%error, user, "reading a site member failed");
            ApiError::discord_down()
        })?;
        let role = app
            .instance
            .discord
            .default_role_id
            .and_then(|id| i64::try_from(id).ok());
        let (decision, keep_ms) = match roles {
            None => {
                let seconds = app.game_config().web.access_denial_cache_seconds;
                (Some(Denial::Member), i64::from(seconds) * 1000)
            }
            Some(roles) if role.is_some_and(|role| !roles.contains(&role)) => {
                (Some(Denial::Role), 0)
            }
            Some(_) => {
                let seconds = app.game_config().web.access_cache_seconds;
                (None, i64::from(seconds) * 1000)
            }
        };
        let mut decisions = self.lock();
        decisions.retain(|_, (_, until)| *until > now);
        if keep_ms > 0 {
            decisions.insert(user, (decision, now + keep_ms));
        } else {
            decisions.remove(&user);
        }
        Ok(decision)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<i64, (Option<Denial>, i64)>> {
        self.decisions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}
