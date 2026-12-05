//! La boutique des balls spéciales (`/pk boutique` en v1), depuis le Centre : le catalogue avec le
//! solde, ce qu'on en a et ce qu'on en a acheté aujourd'hui, et un bouton d'achat par ball (la
//! quantité dans une modale). Textes de la v1, dont l'embed devient un conteneur ; la réponse d'un
//! achat suit la boutique redessinée.

use std::fmt::Write as _;

use pcr_app::{
    error::UseCaseError,
    pokemon::shop::{self as cases, View},
};
use pcr_core::{
    bets::whole_number,
    format,
    pokemon::shop::{self as rules, Button},
};
use twilight_model::channel::message::{Component, component::ButtonStyle};
use twilight_util::builder::message::{
    ActionRowBuilder, ButtonBuilder, ContainerBuilder, TextDisplayBuilder,
};

use super::sell::QUANTITY_FIELD;
use crate::{
    Ctx,
    interactions::{Edit, Reply},
    ui,
};

/// La couleur de la boutique en v1.
const GOLD: u32 = 0xf1_c4_0f;

/// La boutique de celui qui clique, dans un nouveau panneau privé.
pub(crate) fn open(ctx: &Ctx, user: i64) -> Reply {
    let ctx = ctx.clone();
    Reply::later(true, async move { Ok(edit(&ctx, user).await) })
}

async fn edit(ctx: &Ctx, user: i64) -> Edit {
    match cases::view(&ctx.app, user).await {
        Ok(view) if view.balls.is_empty() => Edit::Notice(rules::EMPTY.to_owned()),
        Ok(view) => Edit::Panel(vec![panel(&view)]),
        Err(error) => {
            tracing::error!(?error, "reading the shop failed");
            Edit::Notice(rules::READ_FAILED.to_owned())
        }
    }
}

/// La modale de la quantité.
pub(crate) fn buy_form(ball: &str) -> Reply {
    ui::modal(
        Button::BuyForm { ball }.encode(),
        "Acheter des balls",
        vec![ui::text_field(
            QUANTITY_FIELD,
            "Combien en acheter ?",
            None,
            Some("1".to_owned()),
            true,
            None,
        )],
    )
}

/// La quantité envoyée : la boutique redessinée, puis la réponse de la v1.
pub(crate) fn bought(ctx: &Ctx, user: i64, ball: String, typed: &str) -> Reply {
    let ctx = ctx.clone();
    // Une saisie qui n'est pas un entier vaut zéro : le refus dit qu'il en faut au moins un.
    let quantity = whole_number(typed).unwrap_or(0);
    Reply::later_update(async move {
        let bought = match cases::buy(&ctx.app, user, &ball, quantity).await {
            Ok(bought) => bought,
            Err(UseCaseError::Refused(refusal)) => {
                return Ok(Edit::Notice(refusal.text().to_owned()));
            }
            Err(UseCaseError::Db(error)) => {
                tracing::error!(?error, "a shop purchase failed");
                return Ok(Edit::Notice(rules::FAILED.to_owned()));
            }
        };
        let said = rules::bought(&bought.emoji, bought.quantity, &bought.label, bought.cost);
        Ok(match edit(&ctx, user).await {
            Edit::Panel(panel) => Edit::Panels(vec![
                panel,
                vec![TextDisplayBuilder::new(said).build().into()],
            ]),
            _ => Edit::Notice(said),
        })
    })
}

/// Le catalogue : une ligne par ball, son effet, puis le solde et les règles d'achat.
pub(crate) fn panel(view: &View) -> Component {
    let number = |n: u32| format::number(i64::from(n));
    let lines: Vec<String> = view
        .balls
        .iter()
        .map(|ball| {
            format!(
                "{} **{}** — **{}** points · tu en as {}/{} · achetées aujourd'hui {}/{}\n*{}*",
                ball.emoji,
                ball.label,
                number(ball.price),
                format::number(ball.held),
                number(view.limit),
                format::number(ball.bought_today),
                number(view.daily_limit),
                ball.effect
            )
        })
        .collect();
    let mut text = format!("### {}\n{}", rules::TITLE, lines.join("\n\n"));
    let _ = write!(
        text,
        "\n\nTon solde : **{}** points. Une ball achetée ne sert qu'aux Pokémon qui apparaissent \
         **après** son achat.\nAchats du jour : **{}** de chaque au plus, compteur remis à zéro \
         <t:{}:R>.",
        format::number(view.balance),
        number(view.daily_limit),
        view.resets_at.as_second()
    );
    let mut row = ActionRowBuilder::new();
    for ball in &view.balls {
        let mut button = ButtonBuilder::new(ButtonStyle::Primary)
            .custom_id(Button::Buy { ball: ball.key }.encode())
            .label(format!("Acheter : {}", ball.label));
        if let Some(emoji) = ui::emoji(&ball.emoji) {
            button = button.emoji(emoji);
        }
        row = row.component(button.build());
    }
    ContainerBuilder::new()
        .accent_color(Some(GOLD))
        .component(TextDisplayBuilder::new(text).build())
        .component(row.build())
        .build()
        .into()
}
