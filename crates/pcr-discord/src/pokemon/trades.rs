//! Le message public d'une offre d'échange (type `trade`) et ses boutons, repris de la v1
//! (`poke_trade_*`) : l'embed devient un panneau, réécrit d'après la base à chaque changement. Le
//! clic qui conclut réécrit aussi son propre message ; un refus part en privé, avec ses chiffres, et
//! laisse le message tel quel. Le menu du destinataire (quel Pokémon il donne) est privé.

use pcr_app::{
    App,
    error::UseCaseError,
    pokemon::trades::{self as cases, Accepted, Close, View},
};
use pcr_core::pokemon::{
    display::display_name,
    trades::{self as rules, Button, Side, Status},
};
use twilight_model::{
    channel::message::{
        Component, EmojiReactionType,
        component::{ButtonStyle, SelectMenuType},
    },
    id::Id,
};
use twilight_util::builder::message::{
    ActionRowBuilder, ButtonBuilder, ContainerBuilder, SelectMenuBuilder, SelectMenuOptionBuilder,
    TextDisplayBuilder,
};

mod draft;
mod screens;

pub(crate) use draft::{component as draft_component, modal as draft_modal, open};

use crate::{
    Ctx,
    interactions::{Edit, Reply},
    public_messages::{RenderFuture, Rendered},
    ui,
};

/// Le nom de la commande de clic droit.
pub const USER_COMMAND: &str = "Échanger";

/// Le clic droit › Échanger (une commande de membre n'a pas de description).
pub fn user_command() -> twilight_model::application::command::Command {
    twilight_util::builder::command::CommandBuilder::new(
        USER_COMMAND,
        "",
        twilight_model::application::command::CommandType::User,
    )
    .build()
}

/// Le clic droit › Échanger : un brouillon vers ce membre ; un bot ne collectionne rien.
pub fn user(
    ctx: &Ctx,
    interaction: &twilight_model::application::interaction::Interaction,
    data: &twilight_model::application::interaction::application_command::CommandData,
) -> Reply {
    let (Some(viewer), Some(target)) = (interaction.author_id(), data.target_id) else {
        return ui::ephemeral_text(crate::interactions::EXPIRED).into();
    };
    let bot = data
        .resolved
        .as_ref()
        .and_then(|resolved| resolved.users.get(&target.cast()))
        .is_some_and(|user| user.bot);
    if bot {
        return ui::ephemeral_text(rules::draft::BOT).into();
    }
    let channel = interaction
        .channel
        .as_ref()
        .map(|channel| crate::id(channel.id.get()));
    let (viewer, target) = (crate::id(viewer.get()), crate::id(target.get()));
    open(ctx, viewer, Some(target), channel)
}

/// Le message d'une offre (`public_messages` de type `trade`). Le destinataire est appelé tant que
/// l'offre l'attend : une réécriture ne notifie personne, seule la publication le fait.
pub(crate) fn render(app: &App, id: i64) -> RenderFuture<'_> {
    Box::pin(async move {
        Ok(cases::view(app, id).await?.map(|view| {
            let ping_users = match (view.trade.status, view.trade.to) {
                (Status::Pending, Some(to)) => u64::try_from(to).ok().and_then(Id::new_checked),
                _ => None,
            };
            Rendered {
                components: components(app, &view),
                ping_roles: Vec::new(),
                ping_users: ping_users.into_iter().collect(),
                embeds: Vec::new(),
                content: None,
            }
        }))
    })
}

fn components(app: &App, view: &View) -> Vec<Component> {
    let config = app.game_config();
    let trade = &view.trade;
    let (title, color) = rules::title(trade.status);
    let mut text = format!("### {title}\n{}", rules::sentence(&config.pokemon, trade));
    if let Some(line) = rules::status_line(trade) {
        text.push_str("\n\n");
        text.push_str(&line);
    }
    if !view.evolutions.is_empty() {
        let lines: Vec<String> = view
            .evolutions
            .iter()
            .map(|evolution| {
                rules::free_evolution_line(
                    &display_name(evolution.source, evolution.shiny, None, None),
                    &display_name(evolution.target, evolution.shiny, None, None),
                    evolution.receiver,
                )
            })
            .collect();
        text.push_str("\n\n**Évolution gratuite**\n");
        text.push_str(&lines.join("\n"));
    }
    if trade.status == Status::Pending {
        text.push_str("\n\n-# ");
        text.push_str(&rules::footer(trade));
    }
    let mut container = ContainerBuilder::new()
        .accent_color(Some(color))
        .component(TextDisplayBuilder::new(text).build());
    // Une offre contrée ou conclue par une contre-offre n'a plus de boutons : sa suite est ailleurs.
    if !matches!(trade.status, Status::Countered | Status::Settled) {
        container = container.component(buttons(view));
    }
    vec![container.build().into()]
}

fn button(
    id: String,
    label: &str,
    emoji: &str,
    style: ButtonStyle,
    disabled: bool,
) -> twilight_model::channel::message::component::Button {
    ButtonBuilder::new(style)
        .custom_id(id)
        .label(label)
        .emoji(EmojiReactionType::Unicode {
            name: emoji.to_owned(),
        })
        .disabled(disabled)
        .build()
}

/// Accepter et Contre-offre (« Faire une proposition » seul pour une offre « à son choix »),
/// Refuser (sauf ouverte à tous : personne pour la refuser), Annuler ; grisés une fois l'offre close.
fn buttons(view: &View) -> Component {
    let trade = &view.trade;
    let id = trade.id;
    let closed = trade.status != Status::Pending;
    let mut row = ActionRowBuilder::new();
    let counter = Button::Counter { trade: id }.encode();
    if matches!(trade.request, Side::Open) {
        row = row.component(button(
            counter,
            rules::PROPOSAL_LABEL,
            "↩️",
            ButtonStyle::Success,
            closed,
        ));
    } else {
        row = row
            .component(button(
                Button::Accept { trade: id }.encode(),
                "Accepter",
                "✅",
                ButtonStyle::Success,
                closed,
            ))
            .component(button(
                counter,
                rules::COUNTER_LABEL,
                "↩️",
                ButtonStyle::Primary,
                closed,
            ));
    }
    if !trade.open_offer {
        row = row.component(button(
            Button::Decline { trade: id }.encode(),
            "Refuser",
            "❌",
            ButtonStyle::Danger,
            closed,
        ));
    }
    row.component(button(
        Button::Cancel { trade: id }.encode(),
        "Annuler",
        "🚫",
        ButtonStyle::Secondary,
        closed,
    ))
    .build()
    .into()
}

/// Le message de l'offre relu après un clic qui l'a conclue ; `None` : illisible, le worker le
/// réécrira.
async fn fresh(app: &App, id: i64) -> Option<Vec<Component>> {
    match cases::view(app, id).await {
        Ok(view) => view.map(|view| components(app, &view)),
        Err(error) => {
            tracing::warn!(?error, trade = id, "reading a trade to redraw failed");
            None
        }
    }
}

fn refused(error: UseCaseError) -> Edit {
    match error {
        UseCaseError::Refused(refusal) => Edit::Notice(refusal.text().to_owned()),
        UseCaseError::Db(error) => {
            tracing::error!(?error, "a trade click failed");
            Edit::Notice(rules::READ_FAILED.to_owned())
        }
    }
}

/// Un bouton du message d'une offre, ou le menu du destinataire (`values`) ; `channel` : où une
/// contre-offre sera publiée.
pub(crate) async fn component(
    ctx: &Ctx,
    user: i64,
    button: Button,
    values: &[String],
    channel: Option<i64>,
) -> Reply {
    let app = ctx.app.clone();
    match button {
        Button::Decline { trade } | Button::Cancel { trade } => {
            let close = if matches!(button, Button::Cancel { .. }) {
                Close::Cancel
            } else {
                Close::Decline
            };
            Reply::later_update(async move {
                Ok(match cases::close(&app, user, trade, close).await {
                    Ok(_) => fresh(&app, trade).await.map_or_else(
                        || Edit::Notice(rules::title(Status::Cancelled).0.to_owned()),
                        Edit::Panel,
                    ),
                    Err(error) => refused(error),
                })
            })
        }
        Button::Accept { trade } => accept(ctx, user, trade).await,
        Button::Pick { trade } => {
            let Some(pick) = values.first().and_then(|value| value.parse::<i64>().ok()) else {
                return ui::ephemeral_text(rules::PICK_LIST).into();
            };
            let ctx = ctx.clone();
            Reply::later_update(async move {
                Ok(
                    match cases::accept(&ctx.app, user, trade, Some(pick), &mut App::rng()).await {
                        Ok(Accepted::Done(done)) => {
                            announce(&ctx, done);
                            Edit::Text(rules::DONE.to_owned())
                        }
                        Ok(Accepted::Failed(reason)) => Edit::Text(reason),
                        Ok(Accepted::Choose { .. }) => Edit::Text(rules::PICK_LIST.to_owned()),
                        Err(UseCaseError::Refused(refusal)) => {
                            Edit::Text(refusal.text().to_owned())
                        }
                        Err(UseCaseError::Db(error)) => {
                            tracing::error!(?error, "accepting a trade failed");
                            Edit::Text(rules::READ_FAILED.to_owned())
                        }
                    },
                )
            })
        }
        // La contre-offre s'écrit dans un brouillon privé : rien ne change avant « Proposer ».
        Button::Counter { trade } => draft::counter(ctx, user, trade, channel),
    }
}

/// « Accepter » : une offre qui laisse choisir le Pokémon ouvre d'abord le menu, en privé ; les
/// autres s'acceptent sur place, et le message se réécrit.
async fn accept(ctx: &Ctx, user: i64, trade: i64) -> Reply {
    let choosing = match cases::view(&ctx.app, trade).await {
        Ok(view) => view.is_some_and(|view| view.trade.needs_choice()),
        Err(error) => {
            tracing::error!(?error, "reading a trade failed");
            return ui::ephemeral_text(rules::READ_FAILED).into();
        }
    };
    let ctx = ctx.clone();
    if choosing {
        return Reply::later(true, async move {
            Ok(
                match cases::accept(&ctx.app, user, trade, None, &mut App::rng()).await {
                    Ok(Accepted::Choose { species, choices }) => picker(trade, species, &choices),
                    Ok(Accepted::Done(done)) => {
                        announce(&ctx, done);
                        Edit::Text(rules::DONE.to_owned())
                    }
                    Ok(Accepted::Failed(reason)) => Edit::Text(reason),
                    Err(error) => match refused(error) {
                        Edit::Notice(text) => Edit::Text(text),
                        edit => edit,
                    },
                },
            )
        });
    }
    Reply::later_update(async move {
        Ok(
            match cases::accept(&ctx.app, user, trade, None, &mut App::rng()).await {
                Ok(Accepted::Done(done)) => {
                    announce(&ctx, done);
                    fresh(&ctx.app, trade)
                        .await
                        .map_or_else(|| Edit::Notice(rules::DONE.to_owned()), Edit::Panel)
                }
                Ok(Accepted::Failed(reason)) => match fresh(&ctx.app, trade).await {
                    Some(message) => Edit::Panels(vec![
                        message,
                        vec![TextDisplayBuilder::new(reason).build().into()],
                    ]),
                    None => Edit::Notice(reason),
                },
                Ok(Accepted::Choose { .. }) => Edit::Notice(rules::PICK_LIST.to_owned()),
                Err(error) => refused(error),
            },
        )
    })
}

/// Le menu privé : quel individu de l'espèce demandée il donne.
fn picker(trade: i64, species: u16, choices: &[rules::Creature]) -> Edit {
    let name = pcr_core::pokemon::species::get(species).map_or("Pokémon", |species| species.name);
    let mut menu = SelectMenuBuilder::new(Button::Pick { trade }.encode(), SelectMenuType::Text)
        .placeholder(rules::pick_placeholder(name));
    for creature in choices {
        let Some(id) = creature.pokemon else {
            continue;
        };
        let label: String = rules::pick_option(creature).chars().take(100).collect();
        menu = menu.option(SelectMenuOptionBuilder::new(label, id.to_string()).build());
    }
    Edit::Panel(vec![
        TextDisplayBuilder::new(rules::pick_prompt(name))
            .build()
            .into(),
        ActionRowBuilder::new()
            .component(menu.build())
            .build()
            .into(),
    ])
}

/// Les paliers de starter et Charmes Chroma tombés avec l'échange, annoncés à part.
fn announce(ctx: &Ctx, done: cases::Done) {
    let (app, outbox) = (ctx.app.clone(), std::sync::Arc::clone(&ctx.outbox));
    tokio::spawn(async move { cases::announce(&app, &*outbox, &done).await });
}
