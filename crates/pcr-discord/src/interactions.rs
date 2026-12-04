//! Route chaque interaction vers son handler et répond toujours, même en cas d'échec.

use std::{future::Future, pin::Pin};

use pcr_app::stats::Counter;
use twilight_http::client::InteractionClient;
use twilight_model::{
    application::{
        command::CommandType,
        interaction::{
            Interaction, InteractionData, InteractionType,
            application_command::{CommandData, CommandOptionValue},
        },
    },
    channel::message::{AllowedMentions, Component, MessageFlags},
    http::{
        attachment::Attachment,
        interaction::{InteractionResponse, InteractionResponseData, InteractionResponseType},
    },
};
use twilight_util::builder::message::TextDisplayBuilder;

use crate::{
    Ctx, bets,
    commands::{
        admin, bet, betstats, birthday, classement, color, cotd, ecaflip, edit, estimate, help,
        join, mesrappels, pokedex, poll, randomizabaise, rappel, safe_place, solde, version, week,
        zarbi,
    },
    links, pokemon, reminders, ui,
};

const GENERIC_ERROR: &str = "Une erreur est survenue, réessaie dans un instant.";
pub const EXPIRED: &str = "Ce panneau a expiré, relance la commande.";
/// Les boutons « Traduire » des copies de liens X.
const TRANSLATE: &str = "tweet_translate|";

pub type Work = Pin<Box<dyn Future<Output = anyhow::Result<Edit>> + Send>>;
/// La suite d'une réponse qui tient lieu de message public : elle reçoit l'identifiant du message
/// posté, ou `None` si la réponse a échoué.
pub type Then = Box<dyn FnOnce(Option<i64>) -> Pin<Box<dyn Future<Output = ()> + Send>> + Send>;

/// La réponse d'un handler.
pub enum Reply {
    /// Tout de suite.
    Now(Box<InteractionResponse>),
    /// Différée : Discord affiche « réfléchit… » le temps du travail (au-delà de 3 s, une réponse
    /// immédiate serait refusée), puis le résultat remplace l'attente. Vaut pour une commande, un
    /// bouton ou une modale envoyée : la réponse est un nouveau message.
    Later { ephemeral: bool, work: Work },
    /// Différée sur le message du composant (un menu) : le résultat remplace ce message, et ses
    /// composants disparaissent avec un texte. Jamais pour une modale ouverte depuis un message
    /// public : c'est lui qui serait remplacé.
    LaterUpdate { work: Work },
    /// Une réponse publique immédiate qui devient un message public (celui d'un pari) : immédiate,
    /// parce que la mention d'un rôle n'appelle personne dans une réponse différée puis modifiée.
    /// `then` enregistre ensuite le message.
    Posted {
        response: Box<InteractionResponse>,
        then: Then,
    },
}

impl From<InteractionResponse> for Reply {
    fn from(response: InteractionResponse) -> Self {
        Self::Now(Box::new(response))
    }
}

impl Reply {
    pub fn later(
        ephemeral: bool,
        work: impl Future<Output = anyhow::Result<Edit>> + Send + 'static,
    ) -> Self {
        Self::Later {
            ephemeral,
            work: Box::pin(work),
        }
    }

    pub fn later_update(work: impl Future<Output = anyhow::Result<Edit>> + Send + 'static) -> Self {
        Self::LaterUpdate {
            work: Box::pin(work),
        }
    }
}

/// Ce qui remplace une réponse différée : un texte simple, ou un panneau en composants v2.
#[derive(Debug)]
pub enum Edit {
    Text(String),
    /// Un message classique : un texte et des rangées de boutons (le panneau de lancer). Sur le message
    /// d'un composant, les boutons sont remplacés (vides : retirés).
    Classic {
        content: String,
        components: Vec<Component>,
    },
    /// Le texte seul, boutons laissés tels quels : une réponse qui en croise une autre (un délai
    /// d'attente après une capture) ne doit pas ressusciter des boutons déjà retirés.
    Content(String),
    Panel(Vec<Component>),
    /// Un avis qui laisse le message du composant tel quel et part à sa suite, avec la visibilité de
    /// la réponse : une lecture ratée au clic d'un panneau ne doit pas effacer le panneau qu'on
    /// feuilletait (la v1 répondait à part). Sur une réponse nouvelle, c'est un texte.
    Notice(String),
    /// Plusieurs panneaux, quand un message n'y suffit pas (`/admin poids`) : le premier remplace
    /// la réponse, les suivants partent à sa suite, avec la même visibilité.
    Panels(Vec<Vec<Component>>),
    /// Une image jointe (`name`, à citer par `attachment://name`), sous un panneau v2 qui la montre, ou
    /// seule si `components` est vide (`/zarbi`).
    Image {
        components: Vec<Component>,
        name: String,
        png: Vec<u8>,
    },
    /// La réponse publique s'efface, et un refus privé part à sa place (`/zarbi` sans image : on
    /// n'annonce pas une panne à tout le salon).
    Withdraw(String),
}

pub async fn handle(ctx: Ctx, interaction: Interaction) {
    count_command(&ctx, &interaction);
    let reply = match route(&ctx, &interaction).await {
        Ok(reply) => reply,
        Err(error) => {
            tracing::error!(?error, kind = ?interaction.kind, "interaction failed");
            ui::ephemeral_text(GENERIC_ERROR).into()
        }
    };
    let client = ctx.http.interaction(ctx.application_id);
    match reply {
        Reply::Now(response) => {
            if let Err(error) = client
                .create_response(interaction.id, &interaction.token, &response)
                .await
            {
                tracing::warn!(?error, "could not answer interaction");
            }
        }
        Reply::Posted { response, then } => {
            let posted = match client
                .create_response(interaction.id, &interaction.token, &response)
                .await
            {
                Ok(_) => original_message(&client, &interaction.token).await,
                Err(error) => {
                    tracing::warn!(?error, "could not answer interaction");
                    None
                }
            };
            then(posted).await;
        }
        Reply::Later { ephemeral, work } => {
            let flags = if ephemeral {
                MessageFlags::EPHEMERAL
            } else {
                MessageFlags::empty()
            };
            let defer = InteractionResponse {
                kind: InteractionResponseType::DeferredChannelMessageWithSource,
                data: Some(InteractionResponseData {
                    flags: Some(flags),
                    ..InteractionResponseData::default()
                }),
            };
            complete(&client, &interaction, &defer, work, false, ephemeral).await;
        }
        Reply::LaterUpdate { work } => {
            let defer = InteractionResponse {
                kind: InteractionResponseType::DeferredUpdateMessage,
                data: None,
            };
            // Un menu vit dans un panneau personnel : ses suites le restent.
            complete(&client, &interaction, &defer, work, true, true).await;
        }
    }
}

/// L'identifiant du message que la réponse vient de poster. Introuvable, le message ne sera pas
/// réécrit : `None` le fait reposter par le worker, un doublon valant mieux qu'un message figé.
async fn original_message(client: &InteractionClient<'_>, token: &str) -> Option<i64> {
    match client.response(token).await {
        Ok(response) => match response.model().await {
            Ok(message) => i64::try_from(message.id.get()).ok(),
            Err(error) => {
                tracing::warn!(?error, "could not read the posted interaction response");
                None
            }
        },
        Err(error) => {
            tracing::warn!(?error, "could not fetch the posted interaction response");
            None
        }
    }
}

/// Diffère, fait le travail, puis remplace la réponse (ou le message du composant, `update`).
async fn complete(
    client: &InteractionClient<'_>,
    interaction: &Interaction,
    defer: &InteractionResponse,
    work: Work,
    update: bool,
    ephemeral: bool,
) {
    if let Err(error) = client
        .create_response(interaction.id, &interaction.token, defer)
        .await
    {
        tracing::warn!(?error, "could not defer interaction");
        return;
    }
    let edit = work.await.unwrap_or_else(|error| {
        tracing::error!(?error, kind = ?interaction.kind, "deferred interaction failed");
        Edit::Text(GENERIC_ERROR.to_owned())
    });
    // Un message en composants v2 ne reprend jamais de texte simple : Discord refuserait la
    // modification, et le panneau resterait figé sans rien dire. Le texte s'y écrit en panneau.
    let edit = match edit {
        Edit::Text(text) if update && is_components_v2(interaction) => {
            Edit::Panel(vec![TextDisplayBuilder::new(text).build().into()])
        }
        Edit::Notice(text) if !update => Edit::Text(text),
        edit => edit,
    };
    // Personne n'est notifié par une réponse : un classement ou un récapitulatif cite des
    // membres sans les appeler.
    let silent = AllowedMentions::default();
    // Les suites (avis, panneaux suivants) ont la visibilité de la réponse.
    let visibility = if ephemeral {
        MessageFlags::EPHEMERAL
    } else {
        MessageFlags::empty()
    };
    let sent = write(client, interaction, &edit, update, visibility).await;
    if let Err(error) = sent {
        tracing::warn!(?error, "could not complete deferred interaction");
        return;
    }
    let Edit::Panels(panels) = &edit else {
        return;
    };
    let flags = visibility | MessageFlags::IS_COMPONENTS_V2;
    for components in panels.iter().skip(1) {
        let sent = client
            .create_followup(&interaction.token)
            .allowed_mentions(Some(&silent))
            .components(components)
            .flags(flags)
            .await;
        // Une suite perdue rendrait les suivantes hors de leur ordre : on s'arrête là.
        if let Err(error) = sent {
            tracing::warn!(?error, "could not send a follow-up panel");
            return;
        }
    }
}

/// Écrit la réponse différée (ou sa suite, pour un avis) selon `edit`.
async fn write(
    client: &InteractionClient<'_>,
    interaction: &Interaction,
    edit: &Edit,
    update: bool,
    visibility: MessageFlags,
) -> Result<twilight_http::Response<twilight_model::channel::Message>, twilight_http::Error> {
    // Personne n'est notifié par une réponse : un classement ou un récapitulatif cite des
    // membres sans les appeler.
    let silent = AllowedMentions::default();
    let request = client
        .update_response(&interaction.token)
        .allowed_mentions(Some(&silent));
    match edit {
        // Le message du composant reste tel quel : l'avis part à sa suite.
        Edit::Notice(text) => {
            client
                .create_followup(&interaction.token)
                .allowed_mentions(Some(&silent))
                .content(text)
                .flags(visibility)
                .await
        }
        // Le menu qui a servi disparaît avec le texte qui le remplace.
        Edit::Text(text) if update => request.content(Some(text)).components(Some(&[])).await,
        Edit::Text(text) | Edit::Content(text) => request.content(Some(text)).await,
        Edit::Classic {
            content,
            components,
        } => {
            request
                .content(Some(content))
                .components(Some(components))
                .await
        }
        // Un panneau qui en remplace un autre efface l'image jointe de l'ancien (une vitrine) : sans
        // composant qui la cite, elle resterait collée au message.
        Edit::Panel(components) if update => {
            request
                .components(Some(components))
                .attachments(&[])
                .flags(MessageFlags::IS_COMPONENTS_V2)
                .await
        }
        Edit::Panel(components) => {
            request
                .components(Some(components))
                .flags(MessageFlags::IS_COMPONENTS_V2)
                .await
        }
        Edit::Panels(panels) => {
            request
                .components(Some(panels.first().map_or(&[], Vec::as_slice)))
                .flags(MessageFlags::IS_COMPONENTS_V2)
                .await
        }
        Edit::Image {
            components,
            name,
            png,
        } => {
            let file = [Attachment::from_bytes(name.clone(), png.clone(), 0)];
            let request = request.attachments(&file);
            if components.is_empty() {
                request.await
            } else {
                request
                    .components(Some(components))
                    .flags(MessageFlags::IS_COMPONENTS_V2)
                    .await
            }
        }
        Edit::Withdraw(text) => {
            if let Err(error) = client.delete_response(&interaction.token).await {
                tracing::warn!(?error, "could not withdraw a public answer");
            }
            client
                .create_followup(&interaction.token)
                .allowed_mentions(Some(&silent))
                .content(text)
                .flags(MessageFlags::EPHEMERAL)
                .await
        }
    }
}

/// Le message du composant cliqué est-il en composants v2 (un panneau) ?
fn is_components_v2(interaction: &Interaction) -> bool {
    interaction
        .message
        .as_ref()
        .and_then(|message| message.flags)
        .is_some_and(|flags| flags.contains(MessageFlags::IS_COMPONENTS_V2))
}

/// Chaque commande tapée compte dans les stats de l'année ; une sous-commande à part (« admin
/// points »), sans quoi l'administration se confondrait en une ligne.
fn count_command(ctx: &Ctx, interaction: &Interaction) {
    if interaction.kind != InteractionType::ApplicationCommand {
        return;
    }
    let Some(InteractionData::ApplicationCommand(command)) = &interaction.data else {
        return;
    };
    if command.kind != CommandType::ChatInput {
        return;
    }
    ctx.app.stats.add(
        ctx.app.clock.now(),
        Counter::Command {
            name: command_label(command),
        },
        1,
    );
}

fn command_label(command: &CommandData) -> String {
    match command.options.first() {
        Some(option) if matches!(option.value, CommandOptionValue::SubCommand(_)) => {
            format!("{} {}", command.name, option.name)
        }
        _ => command.name.clone(),
    }
}

async fn route(ctx: &Ctx, interaction: &Interaction) -> anyhow::Result<Reply> {
    // L'autocomplétion arrive avec les données d'une commande : c'est le type qui la distingue.
    if interaction.kind == InteractionType::ApplicationCommandAutocomplete {
        let choices = match &interaction.data {
            Some(InteractionData::ApplicationCommand(command)) if command.name == "admin" => {
                admin::autocomplete(ctx, interaction, command)
            }
            Some(InteractionData::ApplicationCommand(command)) if command.name == "pokedex" => {
                pokedex::autocomplete(ctx, command)
            }
            _ => Vec::new(),
        };
        return Ok(ui::autocomplete(choices).into());
    }
    Ok(match &interaction.data {
        // Le clic droit sur un membre : une commande sans options, qui vise un membre.
        Some(InteractionData::ApplicationCommand(command)) if command.kind == CommandType::User => {
            match command.name.as_str() {
                pokedex::USER_COMMAND => pokedex::user(ctx, command),
                crate::pokemon::compare::USER_COMMAND => {
                    crate::pokemon::compare::user(ctx, interaction, command)
                }
                crate::commands::pokemon::USER_COMMAND => {
                    crate::commands::pokemon::user(ctx, interaction, command)
                }
                crate::pokemon::trades::USER_COMMAND => {
                    crate::pokemon::trades::user(ctx, interaction, command)
                }
                crate::pokemon::showcase::USER_COMMAND => {
                    crate::pokemon::showcase::user(ctx, interaction, command)
                }
                name => {
                    tracing::warn!(name, "unknown user command");
                    ui::ephemeral_text(EXPIRED).into()
                }
            }
        }
        Some(InteractionData::ApplicationCommand(command)) => match command.name.as_str() {
            "admin" => admin::run(ctx, interaction, command).await,
            "bet" => bet::run(ctx, interaction, command).await,
            "betstats" => betstats::run(ctx, interaction, command),
            "birthday" => birthday::run(ctx, interaction, command).await,
            "classement" => classement::run(ctx),
            "color" => color::run(ctx, interaction, command),
            "cotd" => cotd::run(ctx),
            "ecaflip" => ecaflip::run(command),
            "edit" => edit::run(ctx, interaction, command),
            "estimate" => estimate::run(ctx, interaction, command).await,
            "help" => help::run(),
            "join" => join::run(ctx, interaction),
            "mesrappels" => mesrappels::run(ctx, interaction, command),
            "pokedex" => pokedex::run(ctx, interaction, command),
            "pokemon" => crate::commands::pokemon::run(ctx, interaction, command),
            "poll" => poll::run(ctx, interaction, command),
            "randomizabaise" => randomizabaise::run(ctx, interaction),
            "rappel" => rappel::run(ctx, interaction, command),
            "safe-place" => safe_place::run(ctx, command),
            "week" => week::run(ctx, interaction, command),
            "zarbi" => zarbi::run(ctx, interaction, command).await,
            "solde" => solde::run(ctx, interaction, command).await,
            "version" => ui::ephemeral_panel(version::panel(ctx).await).into(),
            name => {
                tracing::warn!(name, "unknown command");
                ui::ephemeral_text(EXPIRED).into()
            }
        },
        Some(InteractionData::MessageComponent(component)) => match component.custom_id.as_str() {
            version::REFRESH => ui::update_panel(version::panel(ctx).await).into(),
            id if id.starts_with(bets::PREFIX) => {
                bets::component(ctx, interaction, component).await
            }
            id if id.starts_with(reminders::PREFIX) => reminders::button(ctx, interaction, id),
            id if id.starts_with(TRANSLATE) => links::translate(ctx, id),
            id if id.starts_with(pokemon::PREFIX) => pokemon::component(ctx, interaction, id).await,
            id if id.starts_with(pokemon::PANEL_PREFIX) => {
                pokemon::panel(ctx, interaction, component).await
            }
            // Un id inconnu vient d'un panneau d'une version précédente : le dire plutôt qu'échouer.
            _ => ui::ephemeral_text(EXPIRED).into(),
        },
        Some(InteractionData::ModalSubmit(modal)) if modal.custom_id.starts_with(bets::PREFIX) => {
            bets::modal(ctx, interaction, modal)
        }
        Some(InteractionData::ModalSubmit(modal))
            if modal.custom_id.starts_with(pokemon::PANEL_PREFIX) =>
        {
            pokemon::modal(ctx, interaction, modal)
        }
        _ => ui::ephemeral_text(EXPIRED).into(),
    })
}
