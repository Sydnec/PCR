//! Le port `Outbox` de `pcr-app` : ce que les tâches de fond postent sur Discord (rappels en MP,
//! vœux, saints du jour, fils de l'Avent).
//!
//! Chaque envoi dit qui il peut appeler : rien d'autre ne notifie, quoi que contienne le texte (un
//! prénom de saint ou un message de rappel ne mentionne jamais `@everyone`).

use std::sync::Arc;

use pcr_app::outbox::{Announcement, Delivery, Outbox, OutboxFuture, Reminder};
use pcr_core::reminders::created_label;
use twilight_http::{Client, error::ErrorType, request::AuditLogReason as _};
use twilight_model::{
    channel::{
        ChannelType,
        message::{AllowedMentions, MessageFlags},
        thread::AutoArchiveDuration,
    },
    id::{
        Id,
        marker::{ChannelMarker, GuildMarker, RoleMarker, UserMarker},
    },
};
use twilight_util::builder::message::{ContainerBuilder, TextDisplayBuilder};

use crate::{bets::render::clip, members::display_name};

/// Longueur d'un message texte que Discord accepte.
const MESSAGE_MAX: usize = 2000;
/// Derniers messages relus pour ne pas reposter le message d'une tâche rejouée.
const RECENT: u16 = 10;
/// L'or des rappels en v1.
const GOLD: u32 = 0xff_d7_00;

#[derive(Debug)]
pub(crate) struct DiscordOutbox {
    pub http: Arc<Client>,
    pub guild: Id<GuildMarker>,
}

fn channel_id(id: i64) -> Result<Id<ChannelMarker>, String> {
    u64::try_from(id)
        .ok()
        .and_then(Id::new_checked)
        .ok_or_else(|| format!("invalid channel id {id}"))
}

fn user_id(id: i64) -> Option<Id<UserMarker>> {
    u64::try_from(id).ok().and_then(Id::new_checked)
}

/// Un refus que réessayer ne changera pas : MP fermés (50007), compte inconnu (10013), ou tout autre
/// 4xx qu'une limite de débit. Le rappel est alors marqué envoyé, sans quoi il occuperait chaque
/// passage pour toujours.
fn refused_for_good(error: &twilight_http::Error) -> bool {
    match error.kind() {
        ErrorType::Response { status, .. } => status.is_client_error() && status.get() != 429,
        _ => false,
    }
}

impl DiscordOutbox {
    /// Le même texte figure-t-il déjà parmi les derniers messages du salon ? Une tâche rejouée
    /// (arrêt ou panne de la base entre l'envoi et sa marque) ne reposte alors rien.
    async fn already_posted(&self, channel: Id<ChannelMarker>, text: &str) -> bool {
        let Ok(response) = self.http.channel_messages(channel).limit(RECENT).await else {
            return false;
        };
        response.models().await.is_ok_and(|messages| {
            messages
                .iter()
                .any(|message| message.author.bot && message.content == text)
        })
    }

    /// Le fil actif du même nom dans ce salon, s'il existe : la case du jour déjà ouverte.
    async fn open_thread_named(&self, channel: Id<ChannelMarker>, name: &str) -> bool {
        let Ok(response) = self.http.active_threads(self.guild).await else {
            return false;
        };
        response.model().await.is_ok_and(|listing| {
            listing.threads.iter().any(|thread| {
                thread.parent_id == Some(channel) && thread.name.as_deref() == Some(name)
            })
        })
    }
}

impl Outbox for DiscordOutbox {
    fn post(&self, channel: i64, text: String, ping: Vec<i64>) -> OutboxFuture<'_, ()> {
        Box::pin(async move {
            let channel = channel_id(channel)?;
            let text = clip(&text, MESSAGE_MAX);
            if self.already_posted(channel, &text).await {
                return Ok(());
            }
            let mentions = AllowedMentions {
                users: ping.into_iter().filter_map(user_id).collect(),
                ..AllowedMentions::default()
            };
            self.http
                .create_message(channel)
                .content(&text)
                .allowed_mentions(Some(&mentions))
                .await
                .map_err(|e| e.to_string())?;
            Ok(())
        })
    }

    fn open_thread(&self, channel: i64, name: String, text: String) -> OutboxFuture<'_, ()> {
        Box::pin(async move {
            let channel = channel_id(channel)?;
            if self.open_thread_named(channel, &name).await {
                return Ok(());
            }
            let thread = self
                .http
                .create_thread(channel, &name, ChannelType::PublicThread)
                .auto_archive_duration(AutoArchiveDuration::Day)
                .await
                .map_err(|e| e.to_string())?
                .model()
                .await
                .map_err(|e| e.to_string())?;
            let silent = AllowedMentions::default();
            let posted = match self
                .http
                .create_message(thread.id)
                .content(&clip(&text, MESSAGE_MAX))
                .allowed_mentions(Some(&silent))
                .await
            {
                Ok(response) => response.model().await.map_err(|e| e.to_string()),
                Err(error) => Err(error.to_string()),
            };
            let message = match posted {
                Ok(message) => message,
                Err(error) => {
                    // Un fil vide ne doit pas rester : le rejeu en ouvrira un, complet.
                    if let Err(cleanup) = self.http.delete_channel(thread.id).await {
                        tracing::warn!(?cleanup, "could not delete an empty advent thread");
                    }
                    return Err(error);
                }
            };
            // Une épingle manquée ne vaut pas de rouvrir un second fil.
            if let Err(error) = self.http.create_pin(thread.id, message.id).await {
                tracing::warn!(?error, "could not pin the advent message");
            }
            Ok(())
        })
    }

    fn display_name(&self, user: i64) -> OutboxFuture<'_, Option<String>> {
        Box::pin(async move { Ok(display_name(&self.http, self.guild, user).await) })
    }

    fn remind<'a>(&'a self, reminder: &'a Reminder) -> OutboxFuture<'a, Delivery> {
        Box::pin(async move {
            let Some(user) = user_id(reminder.user_id) else {
                return Ok(Delivery::Unreachable);
            };
            let dm = match self.http.create_private_channel(user).await {
                Ok(response) => response.model().await.map_err(|e| e.to_string())?,
                Err(error) if refused_for_good(&error) => {
                    tracing::warn!(?error, "reminder DM channel refused");
                    return Ok(Delivery::Unreachable);
                }
                Err(error) => return Err(error.to_string()),
            };
            let guild = match self.http.guild(self.guild).await {
                Ok(response) => response.model().await.ok().map(|guild| guild.name),
                Err(_) => None,
            };
            let components = reminder_panel(reminder, guild.as_deref());
            let silent = AllowedMentions::default();
            match self
                .http
                .create_message(dm.id)
                .flags(MessageFlags::IS_COMPONENTS_V2)
                .components(&components)
                .allowed_mentions(Some(&silent))
                .await
            {
                Ok(_) => Ok(Delivery::Sent),
                Err(error) if refused_for_good(&error) => {
                    tracing::warn!(?error, "reminder DM refused");
                    Ok(Delivery::Unreachable)
                }
                Err(error) => Err(error.to_string()),
            }
        })
    }

    fn member_roles(&self, user: i64) -> OutboxFuture<'_, Option<Vec<i64>>> {
        Box::pin(async move {
            let Some(user) = user_id(user) else {
                return Ok(None);
            };
            match self.http.guild_member(self.guild, user).await {
                Ok(response) => {
                    let member = response.model().await.map_err(|e| e.to_string())?;
                    Ok(Some(
                        member
                            .roles
                            .iter()
                            .map(|role| crate::id(role.get()))
                            .collect(),
                    ))
                }
                Err(error) if is_not_found(&error) => Ok(None),
                Err(error) => Err(error.to_string()),
            }
        })
    }

    fn set_role(&self, user: i64, role: i64, give: bool, reason: String) -> OutboxFuture<'_, ()> {
        Box::pin(async move {
            let (Some(user), Some(role)) = (
                user_id(user),
                u64::try_from(role)
                    .ok()
                    .and_then(Id::<RoleMarker>::new_checked),
            ) else {
                return Ok(());
            };
            let done = if give {
                self.http
                    .add_guild_member_role(self.guild, user, role)
                    .reason(&reason)
                    .await
            } else {
                self.http
                    .remove_guild_member_role(self.guild, user, role)
                    .reason(&reason)
                    .await
            };
            match done {
                // Parti du serveur : il n'y a plus de rôle à régler.
                Err(error) if is_not_found(&error) => Ok(()),
                Err(error) => Err(error.to_string()),
                Ok(_) => Ok(()),
            }
        })
    }

    fn announce(
        &self,
        channel: i64,
        role: Option<i64>,
        announcement: Announcement,
    ) -> OutboxFuture<'_, ()> {
        Box::pin(async move {
            let channel = channel_id(channel)?;
            let components = crate::pokemon::season::announcement(role, &announcement);
            // Seul le rôle des dresseurs est appelé.
            let mentions = AllowedMentions {
                roles: role
                    .and_then(|role| u64::try_from(role).ok())
                    .and_then(Id::<RoleMarker>::new_checked)
                    .into_iter()
                    .collect(),
                ..AllowedMentions::default()
            };
            self.http
                .create_message(channel)
                .flags(MessageFlags::IS_COMPONENTS_V2)
                .components(&components)
                .allowed_mentions(Some(&mentions))
                .await
                .map_err(|e| e.to_string())?;
            Ok(())
        })
    }
}

/// Un 404 : le membre (ou le rôle) n'existe plus.
fn is_not_found(error: &twilight_http::Error) -> bool {
    matches!(error.kind(), ErrorType::Response { status, .. } if status.get() == 404)
}

/// Le MP d'un rappel, texte de la v1. Le contexte n'est donné que si le serveur se lit : une lecture
/// ratée l'omet plutôt que d'inventer un nom.
fn reminder_panel(
    reminder: &Reminder,
    guild: Option<&str>,
) -> Vec<twilight_model::channel::message::Component> {
    let mut container = ContainerBuilder::new().accent_color(Some(GOLD)).component(
        TextDisplayBuilder::new(clip(
            &format!("### ⏰ Rappel !\n{}", reminder.message),
            MESSAGE_MAX,
        ))
        .build(),
    );
    if let Some(guild) = guild {
        container = container.component(
            TextDisplayBuilder::new(format!(
                "**📍 Contexte**\nCréé dans <#{}> sur **{guild}**",
                reminder.channel_id
            ))
            .build(),
        );
    }
    if let Some(created) = created_label(reminder.created_at) {
        container = container.component(TextDisplayBuilder::new(format!("-# {created}")).build());
    }
    vec![container.build().into()]
}
