//! Le Charme Chroma côté Discord : le rattrapage du démarrage (charmes manqués, puis rôles), et les
//! rôles du charme qui suivent les changements du rôle Pokémon (`guildMemberUpdate` en v1).
//!
//! La gateway ne donne que l'état nouveau d'un membre : pour savoir qu'il vient de **quitter** le rôle
//! Pokémon, le bot garde les rôles surveillés de chacun (un cache de Discord, relu au démarrage). Tant
//! qu'il n'est pas chargé, un changement se synchronise sans conclure au départ, comme la v1 avec un
//! ancien membre absent de son cache. La synchronisation ne change rien quand tout est déjà juste :
//! ses propres modifications, qui reviennent par la gateway, s'arrêtent d'elles-mêmes. Le cache n'est
//! lu qu'au premier démarrage : après une coupure, un changement manqué fausse au pire un départ du
//! rôle Pokémon, que le rattrapage du prochain démarrage répare.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
};

use pcr_app::pokemon::charms as cases;
use twilight_model::gateway::payload::incoming::MemberUpdate;

use crate::{Ctx, id, members};

/// Les rôles surveillés (Pokémon et charmes) de chaque membre qui en a ; `None` avant la lecture du
/// serveur.
pub type Watched = Arc<Mutex<Option<HashMap<i64, Vec<i64>>>>>;

/// Le rôle Pokémon et ceux du charme, tels qu'ils vivent en base.
fn watched_roles(ctx: &Ctx) -> Vec<i64> {
    let discord = &ctx.app.instance.discord;
    discord
        .pokemon_role_id
        .iter()
        .chain(discord.shiny_charm_role_ids.values())
        .map(|role| id(*role))
        .collect()
}

fn keep(watched: &[i64], roles: &[i64]) -> Vec<i64> {
    let mut kept: Vec<i64> = roles
        .iter()
        .copied()
        .filter(|role| watched.contains(role))
        .collect();
    kept.sort_unstable();
    kept
}

/// Au premier démarrage : les charmes que la vérification n'a pas encore donnés, annoncés, puis les
/// rôles de tout le serveur.
pub(crate) async fn repair(ctx: Ctx) {
    match cases::repair(&ctx.app).await {
        Ok(granted) => {
            for (user, generations) in granted {
                cases::announce(&ctx.app, &*ctx.outbox, user, &generations).await;
            }
        }
        Err(error) => tracing::error!(?error, "repairing the shiny charms failed"),
    }
    let watched = watched_roles(&ctx);
    if ctx.app.instance.discord.shiny_charm_role_ids.is_empty() {
        return;
    }
    // Le cache s'ouvre avant la lecture : un changement reçu pendant qu'elle dure y entre, et la
    // lecture, plus ancienne, ne l'écrase pas.
    ctx.charm_roles
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_with(HashMap::new);
    let all = match members::all(&ctx.http, ctx.guild_id).await {
        Ok(all) => all,
        Err(error) => {
            tracing::error!(%error, "reading the members for the shiny charm roles failed");
            return;
        }
    };
    let cache: HashMap<i64, Vec<i64>> = all
        .iter()
        .map(|member| (member.id, keep(&watched, &member.roles)))
        .filter(|(_, roles)| !roles.is_empty())
        .collect();
    *ctx.charm_roles
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = Some(cache);
    cases::repair_roles(&ctx.app, &*ctx.outbox, &all).await;
}

/// Un membre arrive ou part : ses rôles d'avant ne disent plus rien de lui.
pub(crate) fn forget(ctx: &Ctx, user: i64) {
    if let Some(cache) = ctx
        .charm_roles
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_mut()
    {
        cache.remove(&user);
    }
}

/// Un membre a changé : si l'un des rôles surveillés a bougé, ses rôles de charme se règlent.
pub(crate) async fn member_updated(ctx: Ctx, update: MemberUpdate) {
    let discord = &ctx.app.instance.discord;
    if discord.shiny_charm_role_ids.is_empty() || update.guild_id != ctx.guild_id {
        return;
    }
    let user = id(update.user.id.get());
    let roles: Vec<i64> = update.roles.iter().map(|role| id(role.get())).collect();
    let now = keep(&watched_roles(&ctx), &roles);
    let before = {
        let mut cache = ctx
            .charm_roles
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        cache.as_mut().map(|cache| {
            let before = cache.remove(&user).unwrap_or_default();
            if !now.is_empty() {
                cache.insert(user, now.clone());
            }
            before
        })
    };
    // Sans rôle surveillé, rien à donner (il faut le rôle Pokémon) ni à reprendre.
    if before.as_ref() == Some(&now) || (before.is_none() && now.is_empty()) {
        return;
    }
    let pokemon = discord.pokemon_role_id.map(id);
    let left_pokemon_role = pokemon.is_some_and(|role| {
        before.as_ref().is_some_and(|before| before.contains(&role)) && !now.contains(&role)
    });
    cases::sync_roles(&ctx.app, &*ctx.outbox, user, Some(roles), left_pokemon_role).await;
}
