//! Le starter de génération (`/pk starter` en v1), depuis Mon aventure : où en est le dresseur,
//! génération par génération (son starter, la progression du Pokédex et les paliers), ou les starters
//! entre lesquels choisir. Le choix passe par une confirmation : il ne se reprend pas. Textes de la
//! v1 ; le panneau remplace celui de l'aventure, avec un retour.

use std::sync::Arc;

use pcr_app::{
    App,
    error::UseCaseError,
    pokemon::{
        charms,
        starter::{self as cases, GenerationView},
    },
};
use pcr_core::pokemon::{
    generation,
    starter::{self as rules, Button},
};
use twilight_model::channel::message::{Component, component::ButtonStyle};
use twilight_util::builder::message::{
    ActionRowBuilder, ButtonBuilder, ContainerBuilder, TextDisplayBuilder,
};

use super::adventure;
use crate::{
    Ctx,
    interactions::{Edit, Reply},
};

/// Le vert des pousses.
const GREEN: u32 = 0x2e_cc_71;

/// Le panneau du starter, à la place de l'aventure (aussi : l'annulation d'une confirmation).
pub(crate) fn status(ctx: &Ctx, user: i64) -> Reply {
    let ctx = ctx.clone();
    Reply::later_update(async move { Ok(show(&ctx.app, user).await) })
}

async fn show(app: &App, user: i64) -> Edit {
    match cases::view(app, user).await {
        Ok(views) => Edit::Panel(vec![panel(app, user, &views)]),
        Err(error) => {
            tracing::error!(?error, "reading the starters failed");
            Edit::Notice(rules::READ_FAILED.to_owned())
        }
    }
}

/// La confirmation d'un choix, revalidé : le panneau a pu rester ouvert.
pub(crate) fn pick(ctx: &Ctx, user: i64, species: u16) -> Reply {
    let ctx = ctx.clone();
    Reply::later_update(async move {
        let (generation, starter) = match cases::ask(&ctx.app, user, species).await {
            Ok(ask) => ask,
            Err(UseCaseError::Refused(refusal)) => {
                return Ok(Edit::Notice(refusal.text().to_owned()));
            }
            Err(UseCaseError::Db(error)) => {
                tracing::error!(?error, "reading a starter choice failed");
                return Ok(Edit::Notice(rules::READ_FAILED.to_owned()));
            }
        };
        let row = ActionRowBuilder::new()
            .component(
                ButtonBuilder::new(ButtonStyle::Success)
                    .custom_id(Button::Confirm { species }.encode())
                    .label(format!("Choisir {}", starter.name))
                    .build(),
            )
            .component(
                ButtonBuilder::new(ButtonStyle::Secondary)
                    .custom_id(Button::Status.encode())
                    .label("Annuler")
                    .build(),
            );
        Ok(Edit::Panel(vec![
            ContainerBuilder::new()
                .accent_color(Some(GREEN))
                .component(
                    TextDisplayBuilder::new(rules::confirm(starter.name, generation)).build(),
                )
                .component(row.build())
                .build()
                .into(),
        ]))
    })
}

/// Le choix confirmé : le panneau redessiné, la réponse de la v1 à sa suite, et l'annonce des paliers
/// déjà atteints (et du Charme Chroma qu'ils complètent) dans le salon.
pub(crate) fn confirm(ctx: &Ctx, user: i64, species: u16) -> Reply {
    let ctx = ctx.clone();
    Reply::later_update(async move {
        let chosen = match cases::choose(&ctx.app, user, species, &mut App::rng()).await {
            Ok(chosen) => chosen,
            Err(UseCaseError::Refused(refusal)) => {
                return Ok(Edit::Notice(refusal.text().to_owned()));
            }
            Err(UseCaseError::Db(error)) => {
                tracing::error!(?error, "a starter choice failed");
                return Ok(Edit::Notice(rules::FAILED.to_owned()));
            }
        };
        let app = ctx.app.clone();
        let outbox = Arc::clone(&ctx.outbox);
        let (rewards, charm_generations) = (chosen.rewards.clone(), chosen.charms.clone());
        tokio::spawn(async move {
            cases::announce(&app, &*outbox, user, &rewards).await;
            charms::announce(&app, &*outbox, user, &charm_generations).await;
        });
        let listed: Vec<(&str, bool, u32)> = chosen
            .rewards
            .iter()
            .map(|reward| (reward.species.name, reward.shiny, reward.percent))
            .collect();
        let said = rules::chosen(chosen.species.name, chosen.generation, &listed);
        Ok(match show(&ctx.app, user).await {
            Edit::Panel(panel) => Edit::Panels(vec![
                panel,
                vec![TextDisplayBuilder::new(said).build().into()],
            ]),
            _ => Edit::Notice(said),
        })
    })
}

/// Au démarrage : ce qu'une coupure a laissé (stade 1, paliers), donné puis annoncé.
pub(crate) async fn repair(ctx: Ctx) {
    let repaired = match cases::repair(&ctx.app, &mut App::rng()).await {
        Ok(repaired) => repaired,
        Err(error) => {
            tracing::error!(?error, "repairing the starters failed");
            return;
        }
    };
    for done in repaired {
        cases::announce(&ctx.app, &*ctx.outbox, done.user, &done.rewards).await;
        charms::announce(&ctx.app, &*ctx.outbox, done.user, &done.charms).await;
    }
}

/// Le panneau : un bloc par génération, puis le retour à l'aventure.
fn panel(app: &App, user: i64, views: &[GenerationView]) -> Component {
    let mut container = ContainerBuilder::new().accent_color(Some(GREEN));
    if views.is_empty() {
        let text = format!(
            "### 🌱 Starter de génération\n{}",
            rules::none_open(&app.game_config().pokemon)
        );
        container = container.component(TextDisplayBuilder::new(text).build());
    }
    for (index, view) in views.iter().enumerate() {
        let title = if index == 0 {
            "### 🌱 Starter de génération\n"
        } else {
            ""
        };
        let heading = format!("**{} génération**", generation::ordinal(view.generation));
        let Some(starter) = view.chosen else {
            let names: Vec<String> = view
                .choices
                .iter()
                .map(|s| format!("**{}**", s.name))
                .collect();
            let text = format!(
                "{title}{heading} — à choisir : {}.\nLe choix est définitif.",
                names.join(", ")
            );
            let mut row = ActionRowBuilder::new();
            for choice in &view.choices {
                row = row.component(
                    ButtonBuilder::new(ButtonStyle::Primary)
                        .custom_id(Button::Pick { species: choice.id }.encode())
                        .label(choice.name)
                        .build(),
                );
            }
            container = container
                .component(TextDisplayBuilder::new(text).build())
                .component(row.build());
            continue;
        };
        let tiers: Vec<String> = view
            .tiers
            .iter()
            .map(|tier| {
                let name = tier.reward.map_or_else(
                    || "?".to_owned(),
                    |s| rules::reward_name(s, tier.tier.shiny),
                );
                format!(
                    "{} **{} %** : {name}",
                    rules::tier_mark(tier.given, tier.reached),
                    tier.tier.percent
                )
            })
            .collect();
        let text = format!(
            "{title}{heading} — ton starter : **{}**\n{}\n{}",
            starter.name,
            rules::progress_line(view.progress),
            tiers.join("\n")
        );
        container = container.component(TextDisplayBuilder::new(text).build());
    }
    container
        .component(
            ActionRowBuilder::new()
                .component(adventure::back(user))
                .build(),
        )
        .build()
        .into()
}
