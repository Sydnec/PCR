//! La pêche (`/pk pecher` en v1), depuis le Centre : le panneau des cannes (celles qu'on a, celles à
//! trouver), un bouton par canne possédée, et la touche en cours à reprendre. La touche arrive dans un
//! nouveau message privé, classique (un texte et la rangée de balls des panneaux de lancer) : les
//! lancers le réécrivent comme n'importe quel panneau de lancer. Textes de la v1.

use pcr_app::{
    App,
    error::UseCaseError,
    pokemon::{
        fishing::{self as cases, Cast, Touch, View},
        throw,
    },
};
use pcr_core::pokemon::{
    capture, display,
    fishing::{self as rules, Button},
    rarity::Rarity,
};
use twilight_model::channel::message::{Component, component::ButtonStyle};
use twilight_util::builder::message::{ButtonBuilder, ContainerBuilder, TextDisplayBuilder};

use super::throw::ball_row;
use crate::{
    Ctx,
    interactions::{Edit, Reply},
    ui,
};

/// Le bleu de l'eau.
const BLUE: u32 = 0x34_98_db;

/// Le panneau des cannes de celui qui clique, dans un nouveau panneau privé.
pub(crate) fn open(ctx: &Ctx, user: i64) -> Reply {
    let ctx = ctx.clone();
    Reply::later(true, async move {
        Ok(match cases::view(&ctx.app, user).await {
            Ok(view) if !view.open => Edit::Notice(rules::closed(&ctx.app.game_config().pokemon)),
            Ok(view) => Edit::Panel(vec![panel(&view)]),
            Err(error) => {
                tracing::error!(?error, "reading the fishing rods failed");
                Edit::Notice(rules::READ_FAILED.to_owned())
            }
        })
    })
}

/// Lance la ligne : la touche (ou celle qui attendait) dans un nouveau message, le panneau des cannes
/// reste ouvert pour la pêche suivante.
pub(crate) fn cast(ctx: &Ctx, user: i64, rod: &str) -> Reply {
    let ctx = ctx.clone();
    let rod = rod.to_owned();
    Reply::later(true, async move { cast_now(&ctx, user, &rod).await })
}

async fn cast_now(ctx: &Ctx, user: i64, rod: &str) -> anyhow::Result<Edit> {
    let cast = cases::cast(&ctx.app, user, rod, &mut App::rng()).await;
    Ok(match cast {
        Ok(Cast::Bitten {
            touch,
            price,
            label,
        }) => bite(&ctx.app, user, &touch, &rules::bitten(price, &label)).await,
        Ok(Cast::Waiting(touch)) if !touch.spawn.fished => {
            let text = pcr_core::pokemon::shed::waiting(touch.species.name);
            bite(&ctx.app, user, &touch, &text).await
        }
        Ok(Cast::Waiting(touch)) => bite(&ctx.app, user, &touch, rules::ALREADY).await,
        Err(UseCaseError::Refused(refusal)) => Edit::Text(refusal.text().to_owned()),
        Err(UseCaseError::Db(error)) => {
            tracing::error!(?error, "a fishing cast failed");
            Edit::Text(rules::FAILED.to_owned())
        }
    })
}

/// `/pk pecher` sans canne : la ligne part avec la meilleure qu'on a ; pêche fermée ou lecture
/// ratée, le panneau des cannes dit pourquoi.
pub(crate) fn cast_best(ctx: &Ctx, user: i64) -> Reply {
    let ctx = ctx.clone();
    Reply::later(true, async move {
        let rod = match cases::view(&ctx.app, user).await {
            Ok(view) if view.open => view.best_rod().map(|rod| rod.key),
            Ok(_) => {
                return Ok(Edit::Text(rules::closed(&ctx.app.game_config().pokemon)));
            }
            Err(error) => {
                tracing::error!(?error, "reading the fishing rods failed");
                return Ok(Edit::Text(rules::READ_FAILED.to_owned()));
            }
        };
        let Some(rod) = rod else {
            return Ok(Edit::Text(rules::UNKNOWN_ROD.to_owned()));
        };
        cast_now(&ctx, user, rod).await
    })
}

/// La touche en cours, remise sous les yeux (un message fermé ne la perd pas).
pub(crate) fn resume(ctx: &Ctx, user: i64) -> Reply {
    let ctx = ctx.clone();
    Reply::later(true, async move {
        Ok(match cases::touch(&ctx.app, user).await {
            Ok(Some(touch)) => {
                bite(&ctx.app, user, &touch, "🎣 Ta touche t'attend toujours.").await
            }
            Ok(None) => Edit::Text(rules::NO_TOUCH.to_owned()),
            Err(error) => {
                tracing::error!(?error, "reading a fishing bite failed");
                Edit::Text(rules::READ_FAILED.to_owned())
            }
        })
    })
}

/// La touche : l'en-tête, ce que l'annonce d'une apparition en dirait, l'échéance, et les balls.
pub(crate) async fn bite(app: &App, user: i64, touch: &Touch, intro: &str) -> Edit {
    let balls = throw::panel(app, user).await;
    Edit::Classic {
        content: format!("{intro}\n{}", describe(app, touch)),
        components: vec![ball_row(touch.spawn.id, &balls)],
    }
}

/// Le Pokémon qui mord : nom (shiny, sexe, forme), rareté, type, difficulté et chances par ball, comme
/// l'annonce d'une apparition, et sa fuite.
fn describe(app: &App, touch: &Touch) -> String {
    let config = app.game_config();
    let capture_config = &config.pokemon.capture;
    let spawn = &touch.spawn;
    let species = touch.species;
    let name = display::display_name(species, spawn.is_shiny, touch.sex(), spawn.form.as_deref());
    let catch_rate = u32::try_from(spawn.catch_rate).unwrap_or_default();
    let difficulty = capture::difficulty_of(capture_config, catch_rate);
    let chances: Vec<String> = capture::probabilities_by_ball(capture_config, catch_rate)
        .into_iter()
        .filter(|chance| chance.ball.guaranteed != Some(true))
        .map(|chance| {
            format!(
                "{} {}",
                chance.ball.emoji,
                display::chance(chance.probability)
            )
        })
        .collect();
    // Une rareté illisible est omise plutôt que devinée.
    let rarity = Rarity::from_key(&spawn.rarity)
        .map(|rarity| format!(" · **Rareté** {} {}", rarity.icon(), rarity.label()))
        .unwrap_or_default();
    let mut lines = vec![format!(
        "**{name}**{rarity} · **Type** {}",
        species.types.join(" / ")
    )];
    lines.push(format!(
        "**Difficulté — {}**\n{}",
        difficulty.label,
        chances.join(" · ")
    ));
    if let Some(at) = spawn.flees_at {
        lines.push(rules::flees(at));
    }
    lines.join("\n")
}

/// Les cannes : une ligne chacune, la règle du jeu, la touche en attente ; un bouton par canne qu'on a.
pub(crate) fn panel(view: &View) -> Component {
    let lines: Vec<String> = view
        .rods
        .iter()
        .map(|rod| rules::rod_line(&rod.emoji, &rod.label, rod.price, rod.owned))
        .collect();
    let mut text = format!("### 🎣 Pêche\n{}\n\n{}", lines.join("\n"), rules::RULES);
    if view.touch.is_some() {
        text.push_str("\n\n");
        text.push_str(rules::PENDING);
    }
    let mut buttons = Vec::new();
    for rod in view.rods.iter().filter(|rod| rod.owned) {
        let mut button = ButtonBuilder::new(ButtonStyle::Primary)
            .custom_id(Button::Cast { rod: rod.key }.encode())
            .label(format!("Pêcher : {}", rod.label));
        if let Some(emoji) = ui::emoji(&rod.emoji) {
            button = button.emoji(emoji);
        }
        buttons.push(button.build());
    }
    if view.touch.is_some() {
        buttons.push(
            ButtonBuilder::new(ButtonStyle::Success)
                .custom_id(Button::Resume.encode())
                .label("Reprendre ma touche")
                .build(),
        );
    }
    let mut container = ContainerBuilder::new()
        .accent_color(Some(BLUE))
        .component(TextDisplayBuilder::new(text).build());
    for row in ui::rows(buttons) {
        container = container.component(row);
    }
    container.build().into()
}
