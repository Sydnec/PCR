//! La comparaison (`/pk comparer` en v1) : clic droit › Comparer sur un membre montre les échanges
//! d'une espèce contre une espèce qui complètent les deux Pokédex, avec un menu par côté pour choisir
//! l'échange ; « avec qui échanger » s'ouvre depuis ses doublons, « à qui il manque » depuis la fiche
//! de `/pokedex <espèce>` (`compare/lists.rs`). La réserve d'évolution 🧬, active d'office comme en
//! v1, se bascule d'un bouton. Rien n'est gardé en mémoire : tout voyage dans les `custom_id`.

mod lists;
mod propose;

use pcr_app::pokemon::compare as cases;
use pcr_core::pokemon::{
    compare::{self as rules, Button, Match},
    dex::{NOOP, Nav, Page},
    display,
    duplicates::Duplicate,
    species,
};
use twilight_model::{
    application::{
        command::{Command, CommandType},
        interaction::{Interaction, application_command::CommandData},
    },
    channel::message::{
        Component,
        component::{ButtonStyle, SelectMenuType},
    },
};
use twilight_util::builder::{
    command::CommandBuilder,
    message::{
        ActionRowBuilder, ButtonBuilder, ContainerBuilder, SelectMenuBuilder,
        SelectMenuOptionBuilder, TextDisplayBuilder,
    },
};

pub(crate) use lists::{needers_button, partners_button};
use propose::propose;

use super::dex::trainer_name;
use crate::{
    Ctx,
    interactions::{EXPIRED, Edit, Reply},
    ui,
};

/// Le nom de la commande de clic droit.
pub const USER_COMMAND: &str = "Comparer";
/// La couleur de la comparaison en v1.
const BLUE: u32 = 0x3b_88_c3;
/// Le plus d'options qu'un menu Discord accepte.
const MENU_OPTIONS: usize = 25;

/// Le clic droit › Comparer (une commande de membre n'a pas de description).
pub fn user_command() -> Command {
    CommandBuilder::new(USER_COMMAND, "", CommandType::User).build()
}

/// Le clic droit › Comparer : soi et un bot se refusent avant toute lecture.
pub fn user(ctx: &Ctx, interaction: &Interaction, data: &CommandData) -> Reply {
    let (Some(viewer), Some(target)) = (interaction.author_id(), data.target_id) else {
        return ui::ephemeral_text(EXPIRED).into();
    };
    let bot = data
        .resolved
        .as_ref()
        .and_then(|resolved| resolved.users.get(&target.cast()))
        .is_some_and(|user| user.bot);
    let (viewer, partner) = (crate::id(viewer.get()), crate::id(target.get()));
    if let Some(refusal) = rules::refusal(viewer, partner, bot) {
        return ui::ephemeral_text(refusal).into();
    }
    let ctx = ctx.clone();
    Reply::later(true, async move {
        Ok(view(&ctx, viewer, partner, Choice::default(), true, 0).await)
    })
}

/// `/pk comparer [membre]` : la comparaison avec le membre, ou sans lui la liste de ceux avec qui
/// échanger (celle du bouton des doublons).
pub(crate) fn command(
    ctx: &Ctx,
    viewer: i64,
    membre: Option<&twilight_model::user::User>,
) -> Reply {
    let Some(member) = membre else {
        let button = Button::Partners {
            keep: true,
            page: 0,
            nav: pcr_core::pokemon::dex::Nav::Open,
        };
        return lists::component(ctx, viewer, button);
    };
    let partner = crate::id(member.id.get());
    if let Some(refusal) = rules::refusal(viewer, partner, member.bot) {
        return ui::ephemeral_text(refusal).into();
    }
    let ctx = ctx.clone();
    Reply::later(true, async move {
        Ok(view(&ctx, viewer, partner, Choice::default(), true, 0).await)
    })
}

/// L'échange en cours de choix : 0 de chaque côté, rien de choisi.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Choice {
    pub give: u16,
    pub get: u16,
}

/// Un bouton ou un menu de la comparaison ; `values` : le choix d'un menu, `channel` : le salon où
/// une offre proposée sera publiée.
pub(crate) fn component(
    ctx: &Ctx,
    viewer: i64,
    button: Button,
    values: &[String],
    channel: Option<i64>,
) -> Reply {
    let ctx = ctx.clone();
    let picked = values.first().and_then(|value| value.parse::<u16>().ok());
    match button {
        Button::View {
            partner,
            give,
            get,
            keep,
            page,
            ..
        } => Reply::later_update(async move {
            Ok(view(&ctx, viewer, partner, Choice { give, get }, keep, page).await)
        }),
        Button::Give {
            partner,
            get,
            keep,
            page,
        } => Reply::later_update(async move {
            let give = picked.unwrap_or(0);
            Ok(view(&ctx, viewer, partner, Choice { give, get }, keep, page).await)
        }),
        Button::Get {
            partner,
            give,
            keep,
            page,
        } => Reply::later_update(async move {
            let get = picked.unwrap_or(0);
            Ok(view(&ctx, viewer, partner, Choice { give, get }, keep, page).await)
        }),
        Button::Pick { keep } => match values.first().and_then(|value| value.parse::<i64>().ok()) {
            Some(partner) if partner != viewer => Reply::later_update(async move {
                Ok(view(&ctx, viewer, partner, Choice::default(), keep, 0).await)
            }),
            _ => ui::ephemeral_text(EXPIRED).into(),
        },
        Button::Partners { .. } | Button::Needers { .. } => lists::component(&ctx, viewer, button),
        Button::Propose {
            partner,
            give,
            get,
            keep,
        } => propose(&ctx, viewer, channel, (partner, give, get, keep)),
    }
}

pub(super) fn read_failed(error: &impl std::fmt::Debug) -> Edit {
    tracing::error!(?error, "reading collections to compare failed");
    Edit::Notice(rules::READ_FAILED.to_owned())
}

pub(super) async fn view(
    ctx: &Ctx,
    viewer: i64,
    partner: i64,
    choice: Choice,
    keep: bool,
    page: usize,
) -> Edit {
    let found = match cases::matches(&ctx.app, viewer, partner, keep).await {
        Ok(found) => found,
        Err(error) => return read_failed(&error),
    };
    let name = trainer_name(ctx, partner).await;
    let size = ctx.app.game_config().pokemon.box_.page_size;
    let page = rules::page(&found, page, size);
    // Un choix qui n'est plus proposé (la liste a changé entre deux clics) ne s'affiche pas.
    let chosen =
        |list: &[Duplicate], id: u16| list.iter().find(|entry| entry.species == id).copied();
    let mine = chosen(&found.give, choice.give);
    let theirs = chosen(&found.get, choice.get);
    let choice = Choice {
        give: mine.map_or(0, |entry| entry.species),
        get: theirs.map_or(0, |entry| entry.species),
    };
    let mut parts = vec![
        rules::compare_title(&name),
        rules::intro(&found, partner),
        section(
            &rules::give_title(found.give.len()),
            &found.give,
            page,
            &rules::nothing_to_give(partner),
        ),
        section(
            &rules::get_title(found.get.len()),
            &found.get,
            page,
            &rules::nothing_to_get(partner),
        ),
    ];
    if keep {
        parts.push(rules::RESERVE_NOTE.to_owned());
    }
    if found.swaps > 0 && (mine.is_some() || theirs.is_some()) {
        let name = |entry: Option<Duplicate>| {
            entry.and_then(|entry| species::get(entry.species).map(|species| species.name))
        };
        parts.push(rules::chosen(name(mine), name(theirs)));
    }
    parts.push(format!(
        "-# {}",
        rules::page_footer(page.current, page.pages)
    ));
    let mut container = ContainerBuilder::new()
        .accent_color(Some(BLUE))
        .component(TextDisplayBuilder::new(parts.join("\n\n")).build());
    for row in rows(&found, partner, choice, keep, page) {
        container = container.component(row);
    }
    Edit::Panel(vec![container.build().into()])
}

/// La tranche de la page dans une liste : la plus courte s'arrête, l'autre continue.
fn slice(list: &[Duplicate], page: Page) -> &[Duplicate] {
    &list[page.start.min(list.len())..page.end.min(list.len())]
}

fn section(title: &str, list: &[Duplicate], page: Page, empty: &str) -> String {
    let shown = slice(list, page);
    let lines = if !shown.is_empty() {
        shown
            .iter()
            .map(|entry| {
                let (number, name) = species::get(entry.species).map_or_else(
                    || (format!("#{}", entry.species), "?"),
                    |species| (display::dex_number(species), species.name),
                );
                rules::offer_line(&number, name, entry)
            })
            .collect::<Vec<_>>()
            .join("\n")
    } else if list.is_empty() {
        empty.to_owned()
    } else {
        rules::NOTHING_MORE.to_owned()
    };
    format!("{title}\n{lines}")
}

/// Les menus de chaque côté (sans échange possible, rien à choisir), puis les pages et la réserve.
fn rows(found: &Match, partner: i64, choice: Choice, keep: bool, page: Page) -> Vec<Component> {
    let mut rows = Vec::new();
    if found.swaps > 0 {
        let give = Button::Give {
            partner,
            get: choice.get,
            keep,
            page: page.current,
        };
        let get = Button::Get {
            partner,
            give: choice.give,
            keep,
            page: page.current,
        };
        rows.extend(menu(
            give.encode(),
            "Ce que tu donnes",
            slice(&found.give, page),
            choice.give,
        ));
        rows.extend(menu(
            get.encode(),
            "Ce que tu reçois",
            slice(&found.get, page),
            choice.get,
        ));
    }
    if choice.give > 0 && choice.get > 0 {
        let propose = Button::Propose {
            partner,
            give: choice.give,
            get: choice.get,
            keep,
        };
        let button = ButtonBuilder::new(ButtonStyle::Success)
            .custom_id(propose.encode())
            .label(rules::PROPOSE)
            .emoji(
                twilight_model::channel::message::EmojiReactionType::Unicode {
                    name: "🤝".to_owned(),
                },
            )
            .build();
        rows.push(ActionRowBuilder::new().component(button).build().into());
    }
    let turn = |page, keep, nav| {
        Button::View {
            partner,
            give: choice.give,
            get: choice.get,
            keep,
            page,
            nav,
        }
        .encode()
    };
    rows.push(paging(page, keep, turn));
    rows
}

fn menu(id: String, placeholder: &str, list: &[Duplicate], chosen: u16) -> Option<Component> {
    if list.is_empty() {
        return None;
    }
    let mut menu = SelectMenuBuilder::new(id, SelectMenuType::Text).placeholder(placeholder);
    for entry in list.iter().take(MENU_OPTIONS) {
        let name = species::get(entry.species).map_or_else(
            || format!("#{}", entry.species),
            |species| species.name.to_owned(),
        );
        menu = menu.option(
            SelectMenuOptionBuilder::new(name, entry.species.to_string())
                .description(rules::option_details(entry))
                .default(entry.species == chosen)
                .build(),
        );
    }
    Some(
        ActionRowBuilder::new()
            .component(menu.build())
            .build()
            .into(),
    )
}

/// ◀, la page, ▶ et la bascule de la réserve, qui repart de la première page : la liste change de
/// longueur. Les doublons s'en servent aussi.
pub(super) fn paging_buttons(
    page: Page,
    keep: bool,
    turn: impl Fn(usize, bool, Nav) -> String,
) -> Vec<twilight_model::channel::message::component::Button> {
    let single = page.pages <= 1;
    let (label, style) = if keep {
        ("🧬 Réserve d'évolution", ButtonStyle::Primary)
    } else {
        ("🧬 Garder de quoi évoluer", ButtonStyle::Secondary)
    };
    vec![
        ButtonBuilder::new(ButtonStyle::Secondary)
            .custom_id(turn(page.previous(), keep, Nav::Previous))
            .label("◀")
            .disabled(single)
            .build(),
        ButtonBuilder::new(ButtonStyle::Secondary)
            .custom_id(NOOP)
            .label(format!("{}/{}", page.current + 1, page.pages))
            .disabled(true)
            .build(),
        ButtonBuilder::new(ButtonStyle::Secondary)
            .custom_id(turn(page.next(), keep, Nav::Next))
            .label("▶")
            .disabled(single)
            .build(),
        ButtonBuilder::new(style)
            .custom_id(turn(0, !keep, Nav::Back))
            .label(label)
            .build(),
    ]
}

fn paging(page: Page, keep: bool, turn: impl Fn(usize, bool, Nav) -> String) -> Component {
    paging_buttons(page, keep, turn)
        .into_iter()
        .fold(ActionRowBuilder::new(), ActionRowBuilder::component)
        .build()
        .into()
}
