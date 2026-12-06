//! Le port `MembersPort` de `pcr-app` : la liste complète des membres du serveur, lue par l'API
//! (une page de 1 000 à la fois), et le nom d'un rôle. Les rôles du Charme Chroma la relisent au
//! démarrage.
//!
//! L'API ne la donne qu'avec l'intention privilégiée « Server Members » cochée pour l'application
//! (la v1 l'avait aussi) ; la gateway, elle, n'en a pas besoin.

use std::sync::Arc;

use pcr_app::members::{Card, Directory, Member, MembersPort, PortFuture, Roster};
use twilight_http::Client;
use twilight_model::id::{Id, marker::GuildMarker};

/// Taille de page maximale de l'API.
const PAGE: u16 = 1000;

#[derive(Debug, Clone)]
pub(crate) struct DiscordMembers {
    pub http: Arc<Client>,
    pub guild: Id<GuildMarker>,
}

fn id(id: u64) -> i64 {
    i64::try_from(id).unwrap_or(i64::MAX)
}

impl MembersPort for DiscordMembers {
    fn roster(&self, role: i64) -> PortFuture<'_, Roster> {
        Box::pin(async move {
            let roles = self
                .http
                .roles(self.guild)
                .await
                .map_err(|error| error.to_string())?
                .models()
                .await
                .map_err(|error| error.to_string())?;
            let role_name = roles
                .into_iter()
                .find(|found| id(found.id.get()) == role)
                .map(|found| found.name);

            let members = all(&self.http, self.guild).await?;
            Ok(Roster { role_name, members })
        })
    }
}

/// Tous les membres du serveur et leurs rôles.
pub(crate) async fn all(http: &Client, guild: Id<GuildMarker>) -> Result<Vec<Member>, String> {
    Ok(pages(http, guild)
        .await?
        .into_iter()
        .map(|member| Member {
            id: id(member.user.id.get()),
            bot: member.user.bot,
            roles: member.roles.iter().map(|role| id(role.get())).collect(),
        })
        .collect())
}

const CDN: &str = "https://cdn.discordapp.com";
/// La taille des avatars du site, celle de la v1.
const AVATAR_SIZE: u16 = 64;

impl Directory for DiscordMembers {
    fn cards(&self) -> PortFuture<'_, Vec<Card>> {
        Box::pin(async move {
            let guild = self.guild.get();
            Ok(pages(&self.http, self.guild)
                .await?
                .into_iter()
                .filter(|member| !member.user.bot)
                .map(|member| {
                    let user = member.user.id.get();
                    // Comme `displayAvatarURL` : l'avatar du serveur, sinon celui du compte, sinon
                    // l'avatar par défaut de Discord.
                    let avatar = match (member.avatar, member.user.avatar) {
                        (Some(hash), _) => format!(
                            "{CDN}/guilds/{guild}/users/{user}/avatars/{hash}.png?size={AVATAR_SIZE}"
                        ),
                        (None, Some(hash)) => {
                            format!("{CDN}/avatars/{user}/{hash}.png?size={AVATAR_SIZE}")
                        }
                        (None, None) => format!("{CDN}/embed/avatars/{}.png", (user >> 22) % 6),
                    };
                    Card {
                        id: id(user),
                        name: member
                            .nick
                            .or(member.user.global_name)
                            .unwrap_or(member.user.name),
                        avatar,
                    }
                })
                .collect())
        })
    }
}

/// Tous les membres du serveur, une page de 1 000 à la fois.
async fn pages(
    http: &Client,
    guild: Id<GuildMarker>,
) -> Result<Vec<twilight_model::guild::Member>, String> {
    let mut members = Vec::new();
    let mut after = None;
    loop {
        let mut request = http.guild_members(guild).limit(PAGE);
        if let Some(after) = after {
            request = request.after(after);
        }
        let page = request
            .await
            .map_err(|error| error.to_string())?
            .models()
            .await
            .map_err(|error| error.to_string())?;
        after = page.last().map(|member| member.user.id);
        let full = page.len() == usize::from(PAGE);
        members.extend(page);
        if !full {
            return Ok(members);
        }
    }
}

/// Le pseudo d'un membre sur le serveur (son surnom, à défaut son nom affiché, puis son nom de
/// compte) ; un compte parti garde son nom affiché ; `None` si Discord ne le connaît plus.
pub(crate) async fn display_name(
    http: &Client,
    guild: Id<GuildMarker>,
    user: i64,
) -> Option<String> {
    let id = u64::try_from(user).ok().and_then(Id::new_checked)?;
    if let Ok(response) = http.guild_member(guild, id).await
        && let Ok(member) = response.model().await
    {
        return Some(
            member
                .nick
                .or(member.user.global_name)
                .unwrap_or(member.user.name),
        );
    }
    let found = http.user(id).await.ok()?.model().await.ok()?;
    Some(found.global_name.unwrap_or(found.name))
}
