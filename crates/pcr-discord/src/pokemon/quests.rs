//! Les quêtes (Centre ou Mon aventure › Quêtes) : un panneau privé avec celles du jour et de la
//! semaine, l'avancée et la récompense de chacune, et un seul bouton qui réclame tout ce qui est fini.

use pcr_app::{
    error::UseCaseError,
    pokemon::quests::{self as cases, Board, Entry, View},
};
use pcr_core::{
    config::GameConfig,
    format,
    pokemon::quests::{self as rules, Button},
};
use twilight_model::channel::message::{Component, component::ButtonStyle};
use twilight_util::builder::message::{
    ActionRowBuilder, ButtonBuilder, ContainerBuilder, TextDisplayBuilder,
};

use crate::{
    Ctx,
    interactions::{Edit, Reply},
};

const OCHRE: u32 = 0xc2_7c_0e;
const READ_FAILED: &str = "❌ Erreur base de données.";

/// Les quêtes de celui qui clique, dans un nouveau panneau privé.
pub(crate) fn open(ctx: &Ctx, user: i64) -> Reply {
    let ctx = ctx.clone();
    Reply::later(true, async move { Ok(edit(&ctx, user).await) })
}

/// Réclame tout ce qui est fini : le panneau redessiné, puis ce qui a été reçu.
pub(crate) fn claim(ctx: &Ctx, user: i64) -> Reply {
    let ctx = ctx.clone();
    Reply::later_update(async move {
        let claimed = match cases::claim(&ctx.app, user).await {
            Ok(claimed) => claimed.text(),
            Err(UseCaseError::Refused(refusal)) => {
                return Ok(Edit::Notice(refusal.text().to_owned()));
            }
            Err(UseCaseError::Db(error)) => {
                tracing::error!(?error, "claiming quest rewards failed");
                return Ok(Edit::Notice(rules::FAILED.to_owned()));
            }
        };
        Ok(match edit(&ctx, user).await {
            Edit::Panel(panel) => Edit::Panels(vec![
                panel,
                vec![TextDisplayBuilder::new(claimed).build().into()],
            ]),
            _ => Edit::Notice(claimed),
        })
    })
}

async fn edit(ctx: &Ctx, user: i64) -> Edit {
    match cases::view(&ctx.app, user, &mut pcr_app::App::rng()).await {
        Ok(view) => Edit::Panel(vec![panel(&ctx.app.game_config(), &view)]),
        Err(UseCaseError::Refused(refusal)) => Edit::Notice(refusal.text().to_owned()),
        Err(UseCaseError::Db(error)) => {
            tracing::error!(?error, "reading quests failed");
            Edit::Notice(READ_FAILED.to_owned())
        }
    }
}

pub(crate) fn panel(config: &GameConfig, view: &View) -> Component {
    let mut container = ContainerBuilder::new()
        .accent_color(Some(OCHRE))
        .component(TextDisplayBuilder::new(format!("### {}", rules::TITLE)).build());
    for board in &view.current {
        let heading = format!(
            "**{}** · nouvelles <t:{}:R>",
            board.scope().title(),
            board.ends_at().as_second()
        );
        container = container.component(block(config, heading, board));
    }
    for board in &view.late {
        let heading = format!("**{}** · {}", board.scope().title(), rules::LATE);
        container = container.component(block(config, heading, board));
    }
    let claimable = view.claimable();
    let label = if claimable > 0 {
        format!("🎁 Réclamer ({claimable})")
    } else {
        "🎁 Réclamer".to_owned()
    };
    container
        .component(
            ActionRowBuilder::new()
                .component(
                    ButtonBuilder::new(ButtonStyle::Success)
                        .custom_id(Button::Claim.encode())
                        .label(label)
                        .disabled(claimable == 0)
                        .build(),
                )
                .build(),
        )
        .build()
        .into()
}

fn block(
    config: &GameConfig,
    heading: String,
    board: &Board,
) -> twilight_model::channel::message::component::TextDisplay {
    let mut lines = vec![heading];
    if board.entries.is_empty() {
        lines.push("*Aucune quête.*".to_owned());
    }
    lines.extend(board.entries.iter().map(|entry| line(config, entry)));
    TextDisplayBuilder::new(lines.join("\n")).build()
}

/// « ▫️ Capture 2 Pokémon · **1/2** », puis la récompense, connue d'avance.
fn line(config: &GameConfig, entry: &Entry) -> String {
    let mark = if entry.claimed {
        "✅"
    } else if entry.done() {
        "🎁"
    } else {
        "▫️"
    };
    format!(
        "{mark} {} · **{}/{}**\n-# {}",
        rules::text(&entry.quest),
        format::number(entry.progress),
        format::number(i64::from(entry.quest.target)),
        rules::reward_text(&config.pokemon, &entry.quest.reward)
    )
}
