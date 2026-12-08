//! La vitrine (`/pk vitrine` en v1) : Mon aventure › 🏆 Vitrine, clic droit › Vitrine, le bouton
//! 🏆 Exposer de la fiche, le menu et les flèches de sa propre vitrine, et `poke_showcase_share`
//! (la montrer dans le salon, un envoi par dresseur toutes les `shareCooldownMinutes`). Dessiner son
//! image demande de télécharger les illustrations : chaque réponse se diffère d'abord.

mod render;

use pcr_app::{
    error::UseCaseError,
    pokemon::showcase::{self as cases, Showcase},
};
use pcr_core::{
    links::translation::escape_inline,
    pokemon::{
        pc as boxes,
        showcase::{self as rules, Button},
    },
};
use twilight_model::{
    application::{
        command::{Command, CommandType},
        interaction::{Interaction, application_command::CommandData},
    },
    channel::message::{AllowedMentions, MessageFlags},
    guild::Permissions,
    http::attachment::Attachment,
};
use twilight_util::builder::{command::CommandBuilder, message::TextDisplayBuilder};

use self::render::{Audience, IMAGE};
use super::{READ_FAILED, adventure, dex::trainer_name, pc::individual, pc::name_of};
use crate::{
    Ctx,
    interactions::{Edit, Reply},
    ui,
};

/// Le clic droit › Vitrine.
pub(crate) const USER_COMMAND: &str = "Vitrine";

pub(crate) fn user_command() -> Command {
    CommandBuilder::new(USER_COMMAND, "", CommandType::User).build()
}

/// Le clic droit › Vitrine : la vitrine du membre visé, dans un nouveau panneau privé.
pub(crate) fn user(ctx: &Ctx, interaction: &Interaction, data: &CommandData) -> Reply {
    let (Some(viewer), Some(target)) = (interaction.author_id(), data.target_id) else {
        return ui::ephemeral_text(crate::interactions::EXPIRED).into();
    };
    let bot = data
        .resolved
        .as_ref()
        .and_then(|resolved| resolved.users.get(&target.cast()))
        .is_some_and(|user| user.bot);
    if bot {
        return ui::ephemeral_text(rules::BOT).into();
    }
    let (viewer, owner) = (crate::id(viewer.get()), crate::id(target.get()));
    let ctx = ctx.clone();
    Reply::later(true, async move {
        Ok(show(&ctx, viewer, owner, None, None).await)
    })
}

/// Le bouton de Mon aventure : la vitrine à la place du panneau.
pub(crate) fn adventure_button(owner: i64) -> twilight_model::channel::message::component::Button {
    twilight_util::builder::message::ButtonBuilder::new(
        twilight_model::channel::message::component::ButtonStyle::Secondary,
    )
    .custom_id(Button::View { user: owner }.encode())
    .label("🏆 Vitrine")
    .build()
}

/// Les boutons et le menu `pk:vit…`.
pub(crate) fn component(ctx: &Ctx, viewer: i64, button: Button, values: &[String]) -> Reply {
    let ctx = ctx.clone();
    match button {
        Button::View { user } => {
            Reply::later_update(async move { Ok(show(&ctx, viewer, user, None, None).await) })
        }
        Button::Pick => {
            let selected = values.first().and_then(|value| value.parse().ok());
            Reply::later_update(async move { Ok(show(&ctx, viewer, viewer, selected, None).await) })
        }
        Button::Move { pokemon, place } => Reply::later_update(async move {
            Ok(changed(
                &ctx,
                viewer,
                cases::place(&ctx.app, viewer, pokemon, place).await,
                |c| rules::moved_text(&boxes::label(c.individual.id, &name_of(&c.individual))),
            )
            .await)
        }),
        Button::Remove { pokemon } => Reply::later_update(async move {
            Ok(changed(
                &ctx,
                viewer,
                cases::withdraw(&ctx.app, viewer, pokemon).await,
                |c| rules::left(c.individual.id),
            )
            .await)
        }),
        Button::Toggle {
            pokemon,
            species,
            page,
        } => toggle(&ctx, viewer, pokemon, individual::From { species, page }),
        // Le partage passe par `pokemon::component` (préfixe `poke_` de la v1).
        Button::Share => ui::ephemeral_text(crate::interactions::EXPIRED).into(),
    }
}

/// Après un changement de sa vitrine : elle se redessine, ce qui a changé en tête ; un refus laisse
/// le panneau en place et se dit à sa suite.
async fn changed(
    ctx: &Ctx,
    user: i64,
    result: Result<cases::Changed, UseCaseError>,
    said: impl FnOnce(&cases::Changed) -> String,
) -> Edit {
    match result {
        Ok(changed) => {
            let intro = said(&changed);
            draw(
                ctx,
                &changed.showcase,
                Audience::Owner {
                    selected: Some(changed.individual.id),
                },
                Some(&intro),
                Some(adventure::back(user)),
            )
            .await
        }
        Err(error) => notice(error),
    }
}

fn notice(error: UseCaseError) -> Edit {
    match error {
        UseCaseError::Refused(refusal) => Edit::Notice(refusal.text().to_owned()),
        UseCaseError::Db(error) => {
            tracing::error!(?error, "changing a showcase failed");
            Edit::Notice(READ_FAILED.to_owned())
        }
    }
}

/// La vitrine de `owner` vue par `viewer`, relue en base.
async fn show(
    ctx: &Ctx,
    viewer: i64,
    owner: i64,
    selected: Option<i64>,
    intro: Option<&str>,
) -> Edit {
    let showcase = match cases::view(&ctx.app, owner).await {
        Ok(showcase) => showcase,
        Err(error) => {
            tracing::error!(?error, "reading a showcase failed");
            return Edit::Notice(READ_FAILED.to_owned());
        }
    };
    let name = if viewer == owner {
        None
    } else {
        Some(trainer_name(ctx, owner).await)
    };
    let audience = match &name {
        None => Audience::Owner { selected },
        Some(name) => Audience::Visitor { name },
    };
    draw(
        ctx,
        &showcase,
        audience,
        intro,
        Some(adventure::back(owner)),
    )
    .await
}

/// La vitrine dessinée : avec son image si elle a pu se faire, sans elle sinon.
async fn draw(
    ctx: &Ctx,
    showcase: &Showcase,
    audience: Audience<'_>,
    intro: Option<&str>,
    back: Option<twilight_model::channel::message::component::Button>,
) -> Edit {
    let config = ctx.app.game_config();
    let image = cases::image(&ctx.app, &*ctx.web, showcase).await;
    let components = render::panel(
        &config.pokemon,
        showcase,
        audience,
        intro,
        image.is_some(),
        back,
    );
    match image {
        Some(png) => Edit::Image {
            components,
            name: IMAGE.to_owned(),
            png,
        },
        None => Edit::Panel(components),
    }
}

/// Le bouton 🏆 de la fiche : exposé ou retiré, la fiche redessinée puis la réponse de la v1.
fn toggle(ctx: &Ctx, user: i64, pokemon: i64, from: individual::From) -> Reply {
    let ctx = ctx.clone();
    Reply::later_update(async move {
        Ok(match cases::toggle(&ctx.app, user, pokemon).await {
            Ok(changed) => {
                let found = &changed.individual;
                let said = if found.showcase {
                    rules::joined(&boxes::label(found.id, &name_of(found)))
                } else {
                    rules::left(found.id)
                };
                match individual::redraw(&ctx, user, pokemon, from).await {
                    Some(sheet) => Edit::Panels(vec![
                        vec![sheet],
                        vec![TextDisplayBuilder::new(said).build().into()],
                    ]),
                    None => Edit::Notice(said),
                }
            }
            Err(error) => notice(error),
        })
    })
}

/// Le bouton de la fiche : 🏆 Exposer, ou le retrait d'un Pokémon déjà exposé.
pub(crate) fn sheet_button(
    pokemon: i64,
    shown: bool,
    from: individual::From,
) -> twilight_model::channel::message::component::Button {
    let label = if shown {
        "🏆 Retirer de la vitrine"
    } else {
        "🏆 Exposer"
    };
    twilight_util::builder::message::ButtonBuilder::new(
        twilight_model::channel::message::component::ButtonStyle::Secondary,
    )
    .custom_id(
        Button::Toggle {
            pokemon,
            species: from.species,
            page: from.page,
        }
        .encode(),
    )
    .label(label)
    .build()
}

/// `poke_showcase_share` : la vitrine, relue au moment d'envoyer, part dans le salon du clic (celui
/// des apparitions depuis le Centre, voir `super::channel_of`). Le
/// panneau devient « ✅ montrée dans… » ; un envoi qui n'a sûrement pas pu partir rend la
/// revendication, pour réessayer tout de suite.
pub(crate) async fn share(ctx: &Ctx, interaction: &Interaction, user: i64) -> Reply {
    if !super::redirected(ctx, interaction)
        && let Some(problem) =
            super::safari::posting_problem(interaction, Permissions::ATTACH_FILES)
    {
        return ui::ephemeral_text(problem).into();
    }
    let Some(channel) = super::channel_of(ctx, interaction).and_then(|id| {
        u64::try_from(id)
            .ok()
            .and_then(twilight_model::id::Id::new_checked)
    }) else {
        return ui::ephemeral_text(pcr_core::pokemon::safari::text::NO_CHANNEL).into();
    };
    let claimed = match cases::claim_share(&ctx.app, user).await {
        Ok(claimed) => claimed,
        Err(UseCaseError::Refused(refusal)) => return ui::ephemeral_text(refusal.text()).into(),
        Err(UseCaseError::Db(error)) => {
            tracing::error!(?error, "claiming a showcase share failed");
            return ui::ephemeral_text(READ_FAILED).into();
        }
    };
    let ctx = ctx.clone();
    Reply::later_update(async move {
        let name = escape_inline(&super::dex::trainer_label(&ctx, user).await);
        let config = ctx.app.game_config();
        let image = cases::image(&ctx.app, &*ctx.web, &claimed.showcase).await;
        let components = render::panel(
            &config.pokemon,
            &claimed.showcase,
            Audience::Public { name: &name },
            None,
            image.is_some(),
            None,
        );
        let files: Vec<Attachment> = image
            .map(|png| vec![Attachment::from_bytes(IMAGE.to_owned(), png, 0)])
            .unwrap_or_default();
        let silent = AllowedMentions::default();
        let sent = ctx
            .http
            .create_message(channel)
            .flags(MessageFlags::IS_COMPONENTS_V2)
            .attachments(&files)
            .components(&components)
            .allowed_mentions(Some(&silent))
            .await;
        let mention = format!("<#{}>", channel.get());
        Ok(match sent {
            Ok(_) => {
                tracing::info!(user, channel = channel.get(), "showcase shared");
                Edit::Panel(vec![
                    TextDisplayBuilder::new(rules::shared_in(&mention))
                        .build()
                        .into(),
                ])
            }
            Err(error) => {
                tracing::warn!(?error, user, "sharing a showcase failed");
                if refused_for_good(&error) {
                    if let Err(error) =
                        cases::release_share(&ctx.app, user, claimed.shared_at).await
                    {
                        tracing::error!(?error, "releasing a showcase share failed");
                    }
                    Edit::Notice(rules::cannot_post(&mention))
                } else {
                    Edit::Notice(rules::SHARE_UNSURE.to_owned())
                }
            }
        })
    })
}

/// Un refus que réessayer ne changera pas (droit manquant, salon disparu) : l'envoi n'a pas eu lieu.
/// Une coupure ou une limite de débit, elle, a pu laisser partir le message.
fn refused_for_good(error: &twilight_http::Error) -> bool {
    match error.kind() {
        twilight_http::error::ErrorType::Response { status, .. } => {
            status.is_client_error() && status.get() != 429
        }
        _ => false,
    }
}
