//! Le parc safari côté Discord : le message public du parc et la visite publiée (`public`), les
//! écrans privés (`screens`), et les boutons `poke_safari_*` de la v1, routés par
//! `pokemon::component`. Le Centre remplace `/pk safari` : son bouton 🏕️ dit ce que l'entrée
//! consommerait, sans jamais débiter avant le clic qui paie.
//!
//! La visite vit dans un éphémère réécrit à chaque clic : chaque bouton est une nouvelle interaction,
//! si bien que la visite survit aux 15 minutes d'un jeton d'interaction. Fermé d'un geste, il se
//! refait par le bouton du parc ou par le Centre, la partie là où elle en était.

mod public;
mod screens;

use pcr_app::{
    App,
    error::UseCaseError,
    pokemon::safari::{self as cases, Author, Entered, Payment},
};
use pcr_core::pokemon::{
    safari::{self as rules, Button, Mode, text},
    weights::Draw,
};
use twilight_model::{
    application::interaction::{Interaction, InteractionData},
    guild::Permissions,
};
use twilight_util::builder::message::TextDisplayBuilder;

pub(crate) use public::{render_live, render_park};

use crate::{
    Ctx,
    interactions::{EXPIRED, Edit, Reply},
    ui,
};

const READ_FAILED: &str = "❌ Erreur base de données.";

fn now_ms(app: &App) -> i64 {
    app.clock.now().as_millisecond()
}

/// Le bouton 🏕️ du Centre : la visite en cours, le parc offert, le refus prévisible, ou la
/// confirmation de l'entrée payante.
pub(crate) fn offer(ctx: &Ctx, user: i64) -> Reply {
    let ctx = ctx.clone();
    Reply::later(true, async move {
        Ok(match cases::offer(&ctx.app, user).await {
            Ok(offer) => {
                let config = ctx.app.game_config();
                Edit::Panel(screens::offer(
                    &config.pokemon,
                    &offer,
                    &[],
                    now_ms(&ctx.app),
                ))
            }
            Err(error) => {
                tracing::error!(?error, "reading the safari offer failed");
                Edit::Text(READ_FAILED.to_owned())
            }
        })
    })
}

/// Un bouton ou un menu `poke_safari_*`.
pub(crate) fn component(ctx: &Ctx, interaction: &Interaction, button: Button) -> Reply {
    let Some(author) = interaction.author() else {
        return ui::ephemeral_text(EXPIRED).into();
    };
    let user = crate::id(author.id.get());
    let signature = Author {
        name: ui::display_name(author).to_owned(),
        avatar: Some(ui::avatar_url(author)),
    };
    match button {
        Button::Enter { park } => enter(ctx, user, park),
        Button::Generations { mode } => {
            let values = match &interaction.data {
                Some(InteractionData::MessageComponent(data)) => data
                    .values
                    .iter()
                    .filter_map(|value| value.parse().ok())
                    .collect(),
                _ => Vec::new(),
            };
            generations(ctx, user, mode, values)
        }
        Button::Go { mode, generations } => go(ctx, user, mode, generations),
        Button::Cancel => ui::update_panel(vec![
            TextDisplayBuilder::new(text::CANCELLED).build().into(),
        ])
        .into(),
        Button::Share { session } | Button::Live { session } => {
            let streamed = matches!(button, Button::Live { .. });
            match share_channel(ctx, interaction) {
                Ok(channel) => publish(ctx, user, session, channel, signature, streamed),
                Err(problem) => ui::ephemeral_text(problem).into(),
            }
        }
        Button::Ball { .. } | Button::Bait { .. } | Button::Flee { .. } => match button.action() {
            Some((action, session, token)) => act(ctx, user, session, token, action),
            None => ui::ephemeral_text(EXPIRED).into(),
        },
    }
}

/// Le bot doit pouvoir publier dans le salon du clic : c'est lui qui poste. Exiger la même chose du
/// dresseur reviendrait à lui refuser un bouton qu'on lui a mis sous les yeux. Rien n'est consommé
/// avant cette garde.
pub(crate) fn posting_problem(interaction: &Interaction, extra: Permissions) -> Option<String> {
    let Some(channel) = interaction.channel.as_ref() else {
        return Some(text::NO_CHANNEL.to_owned());
    };
    if interaction.guild_id.is_none() {
        return Some(text::LIVE_IN_DM.to_owned());
    }
    let send = if channel.kind.is_thread() {
        Permissions::SEND_MESSAGES_IN_THREADS
    } else {
        Permissions::SEND_MESSAGES
    };
    let needed = Permissions::VIEW_CHANNEL | send | extra;
    let allowed = interaction
        .app_permissions
        .is_some_and(|permissions| permissions.contains(needed));
    (!allowed).then(|| text::cannot_post(crate::id(channel.id.get())))
}

/// Le bouton du parc. Dès la 2ᵉ génération, on choisit d'abord ce qu'on vise ; une visite en cours,
/// elle, se rouvre tout de suite.
fn enter(ctx: &Ctx, user: i64, park: i64) -> Reply {
    let ctx = ctx.clone();
    Reply::later(true, async move {
        let app = &ctx.app;
        let config = app.game_config();
        let draw = Draw::new(&config.pokemon, pcr_app::pokemon::generation(app));
        let choices = rules::generation_choices(&draw);
        if choices.len() > 1 {
            return Ok(match cases::resume(app, user).await {
                Ok(Some(visit)) => Edit::Panel(screens::visit(
                    &config.pokemon,
                    &visit,
                    Some(text::RESUMED),
                    now_ms(app),
                )),
                Ok(None) => Edit::Panel(screens::picker(Mode::Park { park }, &choices, &[], None)),
                Err(error) => {
                    tracing::error!(?error, "resuming a safari visit failed");
                    Edit::Text(READ_FAILED.to_owned())
                }
            });
        }
        Ok(entered(
            app,
            cases::enter_park(app, user, park, "", &mut App::rng()).await,
        ))
    })
}

/// Le menu des générations réécrit son message ; l'entrée payante relit l'offre (son bouton porte
/// le prix ou le ticket, qui ont pu changer).
fn generations(ctx: &Ctx, user: i64, mode: Mode, chosen: Vec<u8>) -> Reply {
    let ctx = ctx.clone();
    Reply::later_update(async move {
        let app = &ctx.app;
        let config = app.game_config();
        Ok(match mode {
            Mode::Park { .. } => {
                let draw = Draw::new(&config.pokemon, pcr_app::pokemon::generation(app));
                let choices = rules::generation_choices(&draw);
                Edit::Panel(screens::picker(mode, &choices, &chosen, None))
            }
            Mode::Paid => match cases::offer(app, user).await {
                Ok(offer) => Edit::Panel(screens::offer(
                    &config.pokemon,
                    &offer,
                    &chosen,
                    now_ms(app),
                )),
                Err(error) => {
                    tracing::error!(?error, "reading the safari offer failed");
                    Edit::Notice(READ_FAILED.to_owned())
                }
            },
        })
    })
}

/// Le bouton qui entre : l'entrée offerte d'un parc, ou l'entrée payante (tout se revérifie au
/// clic : le menu a pu rester ouvert pendant qu'un parc offert s'ouvrait).
fn go(ctx: &Ctx, user: i64, mode: Mode, generations: String) -> Reply {
    let ctx = ctx.clone();
    Reply::later_update(async move {
        let app = &ctx.app;
        let result = match mode {
            Mode::Park { park } => {
                cases::enter_park(app, user, park, &generations, &mut App::rng()).await
            }
            Mode::Paid => cases::buy(app, user, &generations, &mut App::rng()).await,
        };
        Ok(entered(app, result))
    })
}

/// La visite ouverte (ou rouverte), avec ce que l'entrée a coûté.
fn entered(app: &App, result: Result<Entered, UseCaseError>) -> Edit {
    let config = app.game_config();
    let safari = &config.pokemon.safari;
    let (visit, intro) = match result {
        Ok(Entered::Resumed(visit)) => (visit, Some(text::RESUMED.to_owned())),
        Ok(Entered::Started { visit, payment }) => {
            let intro = match payment {
                Payment::Free => None,
                Payment::Ticket(label) => Some(text::entered_with_ticket(&label, safari)),
                Payment::Points(_) => Some(text::entered_paying(safari)),
            };
            (visit, intro)
        }
        Err(UseCaseError::Refused(refusal)) => return Edit::Text(refusal.text().to_owned()),
        Err(UseCaseError::Db(error)) => {
            tracing::error!(?error, "entering the safari park failed");
            return Edit::Text(READ_FAILED.to_owned());
        }
    };
    Edit::Panel(screens::visit(
        &config.pokemon,
        &visit,
        intro.as_deref(),
        now_ms(app),
    ))
}

/// Une action : l'écran se réécrit avec son récit. Un refus laisse le plateau en place et s'explique
/// à part.
fn act(ctx: &Ctx, user: i64, session: i64, token: i64, action: rules::Action) -> Reply {
    let ctx = ctx.clone();
    Reply::later_update(async move {
        let app = &ctx.app;
        Ok(
            match cases::play(app, user, session, token, action, &mut App::rng()).await {
                Ok(played) => {
                    let config = app.game_config();
                    let line = text::outcome_line(
                        played.outcome,
                        &played.target.name(),
                        &config.pokemon.safari,
                    );
                    let panel =
                        screens::visit(&config.pokemon, &played.visit, Some(&line), now_ms(app));
                    if !played.starters.is_empty() || !played.charms.is_empty() {
                        let (app, outbox) = (app.clone(), std::sync::Arc::clone(&ctx.outbox));
                        tokio::spawn(async move {
                            cases::announce(&app, &*outbox, user, &played).await;
                        });
                    }
                    Edit::Panel(panel)
                }
                Err(UseCaseError::Refused(refusal)) => Edit::Notice(refusal.text().to_owned()),
                Err(UseCaseError::Db(error)) => {
                    tracing::error!(?error, "a safari action failed");
                    Edit::Notice(READ_FAILED.to_owned())
                }
            },
        )
    })
}

/// Où part un partage : le salon du clic, sauf le salon du Centre, réservé à son message permanent
/// (demande du mainteneur) : le bilan et le direct vont alors dans le salon des apparitions, que le
/// bot écrit déjà, d'où l'absence de contrôle des droits. La confirmation nomme le salon choisi.
fn share_channel(ctx: &Ctx, interaction: &Interaction) -> Result<i64, String> {
    let discord = &ctx.app.instance.discord;
    let clicked = interaction.channel.as_ref().map(|channel| channel.id.get());
    if let (Some(clicked), Some(center), Some(spawns)) = (
        clicked,
        discord.pokemon_center_channel_id,
        discord.pokemon_channel_id,
    ) && clicked == center
    {
        return Ok(crate::id(spawns));
    }
    if let Some(problem) = posting_problem(interaction, Permissions::empty()) {
        return Err(problem);
    }
    clicked
        .map(crate::id)
        .ok_or_else(|| text::NO_CHANNEL.to_owned())
}

/// Publie le bilan (`streamed` : le direct) dans `channel`, signé de qui clique.
fn publish(
    ctx: &Ctx,
    user: i64,
    session: i64,
    channel: i64,
    author: Author,
    streamed: bool,
) -> Reply {
    let ctx = ctx.clone();
    Reply::later_update(async move {
        let app = &ctx.app;
        let result = if streamed {
            cases::go_live(app, user, session, channel, &author).await
        } else {
            cases::share(app, user, session, channel, &author).await
        };
        Ok(match result {
            Ok(visit) => {
                let config = app.game_config();
                if streamed {
                    let line = text::live_in(channel);
                    Edit::Panel(screens::visit(
                        &config.pokemon,
                        &visit,
                        Some(&line),
                        now_ms(app),
                    ))
                } else {
                    Edit::Panel(vec![public::recap(
                        &config.pokemon,
                        &visit,
                        Some(&text::shared_in(channel)),
                        None,
                    )])
                }
            }
            Err(UseCaseError::Refused(refusal)) => Edit::Notice(refusal.text().to_owned()),
            Err(UseCaseError::Db(error)) => {
                tracing::error!(?error, "publishing a safari visit failed");
                Edit::Notice(READ_FAILED.to_owned())
            }
        })
    })
}
