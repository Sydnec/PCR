//! Le Charme Chroma côté cas d'usage : qui le porte, le don quand une espèce complète un Pokédex (dans
//! la transaction qui l'a fait entrer en boîte), et l'annonce dans le salon des apparitions, après
//! le commit ; au démarrage, le rattrapage des dresseurs complets avant l'arrivée de la vérification.
//! Les rôles du charme, reflets de l'inventaire, se règlent côté Discord.

use std::collections::{BTreeMap, BTreeSet};

use pcr_core::{config::GameConfig, pokemon::charms as rules};
use pcr_db::{
    Conn, DbError,
    pokemon::{collection, items},
};

use crate::{App, members::Member, outbox::Outbox};

/// Les générations dont `user` porte le charme.
pub(crate) async fn held(
    conn: &mut Conn,
    config: &GameConfig,
    user: i64,
) -> Result<Vec<u8>, DbError> {
    let inventory = items::inventory(conn, user).await?;
    Ok(rules::held(
        &config.pokemon,
        inventory.iter().map(|(key, _)| key.as_str()),
    ))
}

/// Donne à `user` le charme des générations ouvertes dont il possède désormais toutes les espèces.
/// Sûr à rappeler : le don ne passe qu'une fois (`grant_once`). Rend les générations données.
pub(crate) async fn check(
    conn: &mut Conn,
    config: &GameConfig,
    generation: u8,
    user: i64,
    now_ms: i64,
) -> Result<Vec<u8>, DbError> {
    let owned: BTreeSet<u16> = collection::species(conn, user)
        .await?
        .into_iter()
        .filter_map(|id| u16::try_from(id).ok())
        .collect();
    let mut granted = Vec::new();
    for (charm_generation, item) in rules::earned(&config.pokemon, generation, &owned) {
        let source = format!("pokedex:{charm_generation}");
        if items::grant_once(conn, user, item.key, &source, now_ms).await? {
            granted.push(charm_generation);
        }
    }
    Ok(granted)
}

/// Les générations dont `user` porte le charme, lues hors transaction.
pub async fn held_by(app: &App, user: i64) -> Result<Vec<u8>, DbError> {
    let mut conn = app.db.reader().acquire().await?;
    held(&mut conn, &app.game_config(), user).await
}

/// Les porteurs d'un charme, et les générations de chacun.
pub async fn holders(app: &App) -> Result<BTreeMap<i64, Vec<u8>>, DbError> {
    let config = app.game_config();
    let keys: Vec<&str> = pcr_core::pokemon::items::all(&config.pokemon)
        .filter(|item| item.item.charm.is_some())
        .map(|item| item.key)
        .collect();
    let rows = {
        let mut conn = app.db.reader().acquire().await?;
        items::holders(&mut conn, &keys).await?
    };
    let mut holders: BTreeMap<i64, Vec<u8>> = BTreeMap::new();
    for (user, key) in rows {
        holders
            .entry(user)
            .or_default()
            .extend(rules::held(&config.pokemon, [key.as_str()]));
    }
    Ok(holders)
}

/// Au démarrage : les charmes que la vérification n'aurait pas encore donnés (dresseurs complets
/// avant son arrivée, ou une génération qui vient d'ouvrir). Une transaction par dresseur : une
/// panne n'empêche pas les autres. Rend ce qui a été donné, à annoncer.
pub async fn repair(app: &App) -> Result<Vec<(i64, Vec<u8>)>, DbError> {
    let config = app.game_config();
    let active = super::generation(app);
    let trainers = {
        let mut conn = app.db.reader().acquire().await?;
        collection::trainers(&mut conn).await?
    };
    let mut granted = Vec::new();
    for user in trainers {
        let now_ms = app.clock.now().as_millisecond();
        let mut tx = app.db.writer().begin().await?;
        let charms = check(&mut tx, &config, active, user, now_ms).await?;
        tx.commit().await?;
        if !charms.is_empty() {
            granted.push((user, charms));
        }
    }
    Ok(granted)
}

/// Annonce les charmes que `user` vient de recevoir, dans le salon des apparitions (seul lui est
/// mentionné). Une annonce perdue ne reprend pas le charme : elle est journalisée.
pub async fn announce(app: &App, outbox: &dyn Outbox, user: i64, generations: &[u8]) {
    let config = app.game_config();
    let Some(channel) = super::spawn::channel(app) else {
        return;
    };
    for generation in generations {
        tracing::info!(user, generation, "shiny charm granted");
        let Some(item) = pcr_core::pokemon::items::charm_item(&config.pokemon, *generation) else {
            continue;
        };
        let text = rules::announcement(&config.pokemon, user, *generation, &item);
        if let Err(error) = outbox.post(channel, text, vec![user]).await {
            tracing::warn!(%error, user, generation, "announcing a shiny charm failed");
        }
    }
    if !generations.is_empty() {
        sync_roles(app, outbox, user, None, false).await;
    }
}

/// Règle les rôles du charme d'un membre (`rules::role_change`) : l'objet fait foi, le rôle n'en est
/// que le reflet. `roles` évite de relire le membre quand l'appelant les a déjà ; `left_pokemon_role`
/// dit qu'il vient de quitter le rôle Pokémon. Sans rôles de charme configurés, rien à faire : le
/// charme joue quand même, sans ping.
pub async fn sync_roles(
    app: &App,
    outbox: &dyn Outbox,
    user: i64,
    roles: Option<Vec<i64>>,
    left_pokemon_role: bool,
) {
    let discord = &app.instance.discord;
    let charm_roles: Vec<(u8, i64)> = discord
        .shiny_charm_role_ids
        .iter()
        .filter_map(|(generation, role)| Some((*generation, i64::try_from(*role).ok()?)))
        .collect();
    if charm_roles.is_empty() {
        return;
    }
    // Une lecture ratée ne touche à rien : mieux vaut un rôle de trop un moment qu'un porteur privé de
    // son ping.
    let held = match held_by(app, user).await {
        Ok(held) => held,
        Err(error) => {
            tracing::error!(?error, user, "reading the shiny charms failed");
            return;
        }
    };
    let roles = match roles {
        Some(roles) => roles,
        None => match outbox.member_roles(user).await {
            Ok(Some(roles)) => roles,
            // Parti du serveur : il n'y a plus de rôle à régler.
            Ok(None) => return,
            Err(error) => {
                tracing::warn!(%error, user, "reading a member's roles failed");
                return;
            }
        },
    };
    let pokemon_role = discord
        .pokemon_role_id
        .and_then(|role| i64::try_from(role).ok());
    let has_pokemon_role = pokemon_role.is_some_and(|role| roles.contains(&role));
    for (generation, role) in charm_roles {
        let holds = held.contains(&generation);
        let change = rules::role_change(rules::RoleState {
            holds,
            has_pokemon_role,
            has_role: roles.contains(&role),
            left_pokemon_role,
        });
        let (give, reason) = match change {
            None => continue,
            Some(rules::RoleChange::Add) => (true, rules::ROLE_GIVEN),
            Some(rules::RoleChange::Remove) if holds => (false, rules::ROLE_LEFT_POKEMON),
            Some(rules::RoleChange::Remove) => (false, rules::ROLE_NOT_HELD),
        };
        if let Err(error) = outbox.set_role(user, role, give, reason.to_owned()).await {
            tracing::warn!(%error, user, generation, give, "setting a shiny charm role failed");
        }
    }
}

/// Au démarrage, une fois les charmes rattrapés : les rôles des porteurs, et ceux qu'un membre aurait
/// sans le charme. `members` : tout le serveur, avec les rôles de chacun.
pub async fn repair_roles(app: &App, outbox: &dyn Outbox, members: &[Member]) {
    let charm_roles: BTreeSet<i64> = app
        .instance
        .discord
        .shiny_charm_role_ids
        .values()
        .filter_map(|role| i64::try_from(*role).ok())
        .collect();
    if charm_roles.is_empty() {
        return;
    }
    let holders = match holders(app).await {
        Ok(holders) => holders,
        Err(error) => {
            tracing::error!(?error, "reading the shiny charm holders failed");
            return;
        }
    };
    for member in members {
        let wears = member.roles.iter().any(|role| charm_roles.contains(role));
        if holders.contains_key(&member.id) || wears {
            sync_roles(app, outbox, member.id, Some(member.roles.clone()), false).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use pcr_core::pokemon::charms::required;

    use super::*;
    use crate::testing::TestApp;

    /// Le rattrapage donne le charme à qui a complété le Pokédex sans l'avoir reçu, une seule fois.
    #[tokio::test]
    async fn the_startup_repair_grants_a_missed_charm_once() {
        let t = TestApp::new("charm-repair", "2026-11-27T12:00:00Z").await;
        for (user, species) in [
            (1, required(1).map(|s| s.id).collect::<Vec<_>>()),
            (2, required(1).map(|s| s.id).skip(1).collect()),
        ] {
            for id in species {
                t.sql(format!(
                    "INSERT INTO pokemon_owned (user_id, species_id, origin, obtained_at)
                     VALUES ({user}, {id}, 'capture', 1)"
                ))
                .await;
            }
        }
        assert_eq!(repair(&t.app).await.expect("repair"), [(1, vec![1])]);
        assert!(repair(&t.app).await.expect("again").is_empty());
        assert_eq!(
            holders(&t.app).await.expect("holders"),
            BTreeMap::from([(1, vec![1])])
        );
        assert_eq!(held_by(&t.app, 2).await.expect("held"), Vec::<u8>::new());
        t.close().await;
    }

    const POKEMON: i64 = 700_000_000_000_000_013;
    const CHARM_1: i64 = 700_000_000_000_000_014;
    const CHARM_2: i64 = 700_000_000_000_000_015;

    /// Les rôles suivent l'objet et le rôle Pokémon : donné au porteur qui a le rôle Pokémon, repris à
    /// qui n'a pas le charme, gardé par le porteur sans rôle Pokémon, repris quand il le quitte.
    #[tokio::test]
    async fn the_charm_roles_follow_the_bag_and_the_pokemon_role() {
        use crate::testing::FakeOutbox;
        let t = TestApp::new("charm-roles", "2026-11-27T12:00:00Z").await;
        t.sql(
            "INSERT INTO pokemon_inventory (user_id, item_key, count) VALUES
               (1, 'charme_chroma_1', 1), (2, 'charme_chroma_1', 1)",
        )
        .await;
        let outbox = FakeOutbox::default();
        let members = [
            Member {
                id: 1,
                bot: false,
                roles: vec![POKEMON],
            },
            Member {
                id: 2,
                bot: false,
                roles: vec![CHARM_1],
            },
            Member {
                id: 3,
                bot: false,
                roles: vec![POKEMON, CHARM_1, CHARM_2],
            },
            Member {
                id: 4,
                bot: false,
                roles: vec![POKEMON],
            },
        ];
        outbox
            .roles
            .lock()
            .expect("lock")
            .extend(members.iter().map(|m| (m.id, m.roles.clone())));
        repair_roles(&t.app, &outbox, &members).await;
        let roles = |user| outbox.roles.lock().expect("lock")[&user].clone();
        assert_eq!(roles(1), [POKEMON, CHARM_1], "porteur avec le rôle Pokémon");
        assert_eq!(roles(2), [CHARM_1], "donné à la main : gardé");
        assert_eq!(roles(3), [POKEMON], "sans le charme, jamais son rôle");
        assert_eq!(roles(4), [POKEMON], "ni charme ni rôle : rien");

        outbox.roles.lock().expect("lock").insert(1, vec![CHARM_1]);
        sync_roles(&t.app, &outbox, 1, None, true).await;
        assert!(roles(1).is_empty(), "il quitte le rôle Pokémon");
        t.close().await;
    }
}
