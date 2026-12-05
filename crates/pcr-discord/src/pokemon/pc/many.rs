//! Plusieurs Pokémon d'une page de sa boîte à la fois, comme la sélection du site : un menu à choix
//! multiples sous la boîte, puis un panneau qui les liste avec le verrou, le déverrouillage et la
//! revente (après une question qui dit ce qu'elle rapporte). Les boutons portent la page, un masque
//! et une empreinte (`pcr_core::pokemon::pc::many`) : rien ne se garde en mémoire, et une boîte qui a
//! bougé entre-temps fait refuser le clic.

use std::fmt::Write as _;

use pcr_app::pokemon::{
    pc::{self as cases, BoxPage, layout},
    sell,
};
use pcr_core::pokemon::{
    dex::Nav,
    pc::{
        self as rules, Button,
        many::{self as group, Act},
    },
};
use twilight_model::channel::message::{
    Component,
    component::{ButtonStyle, SelectMenuType},
};
use twilight_util::builder::message::{
    ActionRowBuilder, ButtonBuilder, ContainerBuilder, SelectMenuBuilder, SelectMenuOptionBuilder,
    TextDisplayBuilder,
};

use super::{BLUE, OPTION_LABEL, READ_FAILED, name_of, page_of};
use crate::pokemon::sell::followed;
use crate::{
    Ctx,
    interactions::{Edit, Reply},
    ui,
};

/// Les refus d'une revente groupée affichés au plus : la suite se résume.
const REASONS_SHOWN: usize = 3;

/// Le menu à choix multiples sous sa propre boîte.
pub(super) fn menu(found: &BoxPage) -> Component {
    let species = found.species.map_or(0, |species| species.id);
    let count = u8::try_from(found.individuals.len()).unwrap_or(u8::MAX);
    let mut menu = SelectMenuBuilder::new(
        Button::Select {
            species,
            page: found.page.current,
        }
        .encode(),
        SelectMenuType::Text,
    )
    .placeholder(group::PLACEHOLDER)
    .min_values(1)
    .max_values(count.max(1));
    for individual in &found.individuals {
        let mut label = format!("#{} · {}", individual.id, name_of(individual));
        if individual.locked {
            label.push_str(" · 🛡️");
        }
        menu = menu.option(
            SelectMenuOptionBuilder::new(
                label.chars().take(OPTION_LABEL).collect::<String>(),
                individual.id.to_string(),
            )
            .build(),
        );
    }
    ActionRowBuilder::new()
        .component(menu.build())
        .build()
        .into()
}

/// Ce qu'un clic désigne : la page relue, les numéros choisis et leur empreinte.
struct Chosen {
    found: BoxPage,
    ids: Vec<i64>,
    mask: u32,
    check: u32,
}

async fn read(ctx: &Ctx, user: i64, species: u16, page: usize) -> Result<BoxPage, Edit> {
    cases::view(&ctx.app, user, rules::filter_species(species), page)
        .await
        .map_err(|error| {
            tracing::error!(?error, "reading a box selection failed");
            Edit::Notice(READ_FAILED.to_owned())
        })
}

fn page_ids(found: &BoxPage) -> Vec<i64> {
    found
        .individuals
        .iter()
        .map(|individual| individual.id)
        .collect()
}

/// Les Pokémon choisis dans le menu : le panneau de la sélection, à la place de la boîte.
pub(crate) fn chosen(ctx: &Ctx, user: i64, species: u16, page: usize, values: &[String]) -> Reply {
    let ctx = ctx.clone();
    let picked: Vec<i64> = values
        .iter()
        .filter_map(|value| value.parse().ok())
        .collect();
    Reply::later_update(async move {
        let found = match read(&ctx, user, species, page).await {
            Ok(found) => found,
            Err(edit) => return Ok(edit),
        };
        let all = page_ids(&found);
        let mask = group::mask_of(&all, &picked);
        let ids = group::chosen(&all, mask);
        if ids.is_empty() {
            return Ok(Edit::Notice(group::MOVED.to_owned()));
        }
        let check = group::check(&ids);
        let chosen = Chosen {
            found,
            ids,
            mask,
            check,
        };
        Ok(Edit::Panel(vec![selection(&chosen, species, None)]))
    })
}

/// Une action sur la sélection, refusée si la boîte a bougé depuis le choix.
pub(crate) fn act(
    ctx: &Ctx,
    user: i64,
    act: Act,
    species: u16,
    page: usize,
    mask: u32,
    check: u32,
) -> Reply {
    let ctx = ctx.clone();
    Reply::later_update(async move {
        let found = match read(&ctx, user, species, page).await {
            Ok(found) => found,
            Err(edit) => return Ok(edit),
        };
        let ids = group::chosen(&page_ids(&found), mask);
        if ids.is_empty() || group::check(&ids) != check {
            return Ok(Edit::Notice(group::MOVED.to_owned()));
        }
        let chosen = Chosen {
            found,
            ids,
            mask,
            check,
        };
        Ok(match act {
            Act::Lock | Act::Unlock => lock(&ctx, user, &chosen, species, act == Act::Lock).await,
            Act::AskSell => ask(&ctx, user, &chosen, species).await,
            Act::Sell => sold(&ctx, user, &chosen, species).await,
        })
    })
}

async fn lock(ctx: &Ctx, user: i64, chosen: &Chosen, species: u16, locked: bool) -> Edit {
    match layout::set_lock(&ctx.app, user, &chosen.ids, locked).await {
        Ok(touched) => {
            let said =
                group::lock_many_text(touched.len(), chosen.ids.len() - touched.len(), locked);
            // La boîte relue montre les boucliers à jour, la réponse à sa suite.
            followed(
                page_of(
                    ctx,
                    user,
                    user,
                    rules::filter_species(species),
                    chosen.found.page.current,
                )
                .await,
                said,
            )
        }
        Err(error) => {
            tracing::error!(?error, "locking a box selection failed");
            Edit::Notice(READ_FAILED.to_owned())
        }
    }
}

async fn ask(ctx: &Ctx, user: i64, chosen: &Chosen, species: u16) -> Edit {
    match sell::quote_many(&ctx.app, user, &chosen.ids).await {
        Ok((_, 0)) => Edit::Notice(group::NOTHING_TO_SELL.to_owned()),
        Ok((points, count)) => Edit::Panel(vec![selection(
            chosen,
            species,
            Some(group::sell_question(count, chosen.ids.len(), points)),
        )]),
        Err(error) => {
            tracing::error!(?error, "quoting a box selection failed");
            Edit::Notice(READ_FAILED.to_owned())
        }
    }
}

async fn sold(ctx: &Ctx, user: i64, chosen: &Chosen, species: u16) -> Edit {
    let report = sell::many(&ctx.app, user, &chosen.ids).await;
    let mut said = group::sold_many(report.sold.len(), report.points);
    for (_, reason) in report.refused.iter().take(REASONS_SHOWN) {
        let _ = write!(said, "\n{reason}");
    }
    let more = report.refused.len().saturating_sub(REASONS_SHOWN);
    if more > 0 {
        let _ = write!(said, "\n-# … et {more} de plus.");
    }
    followed(
        page_of(
            ctx,
            user,
            user,
            rules::filter_species(species),
            chosen.found.page.current,
        )
        .await,
        said,
    )
}

/// Le panneau de la sélection : ce qui est choisi, puis les actions ; `question` : la revente à
/// confirmer, qui remplace les actions par sa validation.
fn selection(chosen: &Chosen, species: u16, question: Option<String>) -> Component {
    let page = chosen.found.page.current;
    let button = |act: Act| {
        Button::Many {
            act,
            species,
            page,
            mask: chosen.mask,
            check: chosen.check,
        }
        .encode()
    };
    let lines: Vec<String> = chosen
        .found
        .individuals
        .iter()
        .filter(|individual| chosen.ids.contains(&individual.id))
        .map(|individual| {
            let shield = if individual.locked { " · 🛡️" } else { "" };
            format!("`#{}` **{}**{shield}", individual.id, name_of(individual))
        })
        .collect();
    let mut text = format!(
        "{}\n{}",
        group::chosen_title(chosen.ids.len()),
        lines.join("\n")
    );
    let back = ButtonBuilder::new(ButtonStyle::Secondary)
        .custom_id(
            Button::Page {
                user: chosen.found.user,
                species,
                page,
                nav: Nav::Back,
            }
            .encode(),
        )
        .label("◀ Boîte")
        .build();
    let buttons = match question {
        Some(question) => {
            let _ = write!(text, "\n\n{question}");
            vec![
                ButtonBuilder::new(ButtonStyle::Danger)
                    .custom_id(button(Act::Sell))
                    .label("💰 Revendre")
                    .build(),
                back,
            ]
        }
        None => vec![
            ButtonBuilder::new(ButtonStyle::Secondary)
                .custom_id(button(Act::Lock))
                .label("🛡️ Verrouiller")
                .build(),
            ButtonBuilder::new(ButtonStyle::Secondary)
                .custom_id(button(Act::Unlock))
                .label("🔓 Déverrouiller")
                .build(),
            ButtonBuilder::new(ButtonStyle::Secondary)
                .custom_id(button(Act::AskSell))
                .label("💰 Revendre…")
                .build(),
            back,
        ],
    };
    let mut container = ContainerBuilder::new()
        .accent_color(Some(BLUE))
        .component(TextDisplayBuilder::new(text).build());
    for row in ui::rows(buttons) {
        container = container.component(row);
    }
    container.build().into()
}
