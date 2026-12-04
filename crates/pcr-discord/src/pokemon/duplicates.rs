//! Les doublons (`/pk doublons` en v1) : ceux d'un dresseur (Mon aventure › Doublons), et qui a une
//! espèce en double (la fiche de `/pokedex <espèce>`), page par page, avec ou sans la réserve
//! d'évolution 🧬. Chez soi, un menu revend en lot les normaux d'une espèce (`/pk revendre pokemon`
//! sans individu), la quantité dans une modale ; la liste se redessine, suivie du message de la v1.

use pcr_app::pokemon::{duplicates as cases, sell as sales};
use pcr_core::{
    bets::whole_number,
    pokemon::{
        dex::{NOOP, Nav, Page},
        display,
        duplicates::{self as rules, Button, Duplicate, Holder, Lot, Scope},
        sell, species,
    },
};
use twilight_model::channel::message::{
    Component,
    component::{ButtonStyle, SelectMenuType},
};
use twilight_util::builder::message::{
    ActionRowBuilder, ButtonBuilder, ContainerBuilder, SectionBuilder, SelectMenuBuilder,
    SelectMenuOptionBuilder, TextDisplayBuilder,
};

use super::{adventure, dex::trainer_name, pc::thumbnail, sell as selling};
use crate::{
    Ctx,
    interactions::{EXPIRED, Edit, Reply},
    ui,
};

/// La couleur des doublons en v1.
const BLUE: u32 = 0x3b_88_c3;
/// Le plus d'options qu'un menu Discord accepte.
const MENU_OPTIONS: usize = 25;

/// Le bouton de Mon aventure.
pub(crate) fn adventure_button(owner: i64) -> twilight_model::channel::message::component::Button {
    ButtonBuilder::new(ButtonStyle::Secondary)
        .custom_id(page_id(Scope::Trainer(owner), 0, false, Nav::Open))
        .label("🔁 Doublons")
        .build()
}

/// Le bouton de la fiche d'une espèce : qui l'a en double, dans un nouveau panneau.
pub(crate) fn species_button(species: u16) -> twilight_model::channel::message::component::Button {
    ButtonBuilder::new(ButtonStyle::Secondary)
        .custom_id(page_id(Scope::Species(species), 0, false, Nav::Open))
        .label("🔁 Qui l'a en double")
        .build()
}

fn page_id(scope: Scope, page: usize, keep: bool, nav: Nav) -> String {
    Button::Page {
        scope,
        page,
        keep,
        nav,
    }
    .encode()
}

/// Un bouton ou le menu des doublons ; `values` : le choix d'un menu.
pub(crate) fn component(ctx: &Ctx, viewer: i64, button: Button, values: &[String]) -> Reply {
    let ctx = ctx.clone();
    match button {
        // Depuis la fiche d'une espèce, la liste s'ouvre à côté : la fiche reste.
        Button::Page {
            scope: Scope::Species(species),
            page,
            keep,
            nav: Nav::Open,
        } => Reply::later(
            true,
            async move { Ok(holders(&ctx, species, page, keep).await) },
        ),
        Button::Page {
            scope: Scope::Species(species),
            page,
            keep,
            ..
        } => Reply::later_update(async move { Ok(holders(&ctx, species, page, keep).await) }),
        Button::Page {
            scope: Scope::Trainer(owner),
            page,
            keep,
            ..
        } => Reply::later_update(async move { Ok(trainer(&ctx, viewer, owner, page, keep).await) }),
        Button::Lot { page, keep } => {
            match values
                .first()
                .and_then(|value| value.parse::<u16>().ok())
                .and_then(species::get)
            {
                Some(species) => lot_form(species, page, keep),
                None => ui::ephemeral_text(EXPIRED).into(),
            }
        }
        // Une modale n'arrive jamais d'un bouton.
        Button::LotForm { .. } => ui::ephemeral_text(EXPIRED).into(),
    }
}

fn lot_form(species: &species::Species, page: usize, keep: bool) -> Reply {
    ui::modal(
        Button::LotForm {
            species: species.id,
            page,
            keep,
        }
        .encode(),
        &format!("Revendre des {}", species.name),
        vec![ui::text_field(
            selling::QUANTITY_FIELD,
            "Combien en revendre ?",
            None,
            Some("1".to_owned()),
            true,
            None,
        )],
    )
}

/// La quantité envoyée : les normaux les moins précieux partent, la liste se redessine.
pub(crate) fn lot_sold(
    ctx: &Ctx,
    user: i64,
    species: u16,
    page: usize,
    keep: bool,
    typed: &str,
) -> Reply {
    let ctx = ctx.clone();
    // Une saisie qui n'est pas un entier vaut zéro : le refus dit qu'il en faut au moins un.
    let quantity = whole_number(typed).unwrap_or(0);
    Reply::later_update(async move {
        let sold = match sales::group(&ctx.app, user, species, quantity).await {
            Ok(sold) => sold,
            Err(error) => return Ok(selling::notice(error)),
        };
        let said = sell::sold(&sold.what, sold.points);
        Ok(selling::followed(
            trainer(&ctx, user, user, page, keep).await,
            said,
        ))
    })
}

async fn trainer(ctx: &Ctx, viewer: i64, owner: i64, page: usize, keep: bool) -> Edit {
    let found = match cases::trainer(&ctx.app, owner, keep).await {
        Ok(found) => found,
        Err(error) => {
            tracing::error!(?error, "reading duplicates failed");
            return Edit::Notice(rules::READ_FAILED.to_owned());
        }
    };
    let name = trainer_name(ctx, owner).await;
    let size = ctx.app.game_config().pokemon.box_.page_size;
    let page = Page::of(found.list.len(), page, size);
    let title = format!("### 🔁 Doublons de {name}");
    let body = if found.list.is_empty() {
        if keep {
            format!("{}\n\n{}", rules::RESERVE_NOTE, rules::NONE_BUT_RESERVED)
        } else {
            rules::NONE.to_owned()
        }
    } else {
        let lines: Vec<String> = found.list[page.start..page.end]
            .iter()
            .map(species_line)
            .collect();
        format!(
            "{}\n\n{}\n-# {}",
            rules::note(keep),
            lines.join("\n"),
            rules::footer(
                &found.list,
                page.current,
                page.pages,
                ("espèce en double", "espèces en double")
            )
        )
    };
    let mut container = ContainerBuilder::new()
        .accent_color(Some(BLUE))
        .component(TextDisplayBuilder::new(format!("{title}\n{body}")).build())
        .component(paging(
            Scope::Trainer(owner),
            page,
            keep,
            Some(adventure::back(owner)),
        ));
    // On ne revend que chez soi.
    if viewer == owner
        && let Some(menu) = lots(&found.lots, page.current, keep)
    {
        container = container.component(menu);
    }
    Edit::Panel(vec![container.build().into()])
}

fn species_line(entry: &Duplicate) -> String {
    let (number, name) = species::get(entry.species).map_or_else(
        || (format!("#{}", entry.species), "?"),
        |species| (display::dex_number(species), species.name),
    );
    format!("`{number}` **{name}** {}", rules::counts(entry))
}

async fn holders(ctx: &Ctx, species: u16, page: usize, keep: bool) -> Edit {
    let Some(species) = species::get(species) else {
        return Edit::Notice(EXPIRED.to_owned());
    };
    let list = match cases::holders(&ctx.app, species, keep).await {
        Ok(list) => list,
        Err(error) => {
            tracing::error!(?error, "reading who holds a species failed");
            return Edit::Notice(rules::READ_FAILED.to_owned());
        }
    };
    let size = ctx.app.game_config().pokemon.box_.page_size;
    let page = Page::of(list.len(), page, size);
    let title = format!("### 🔁 {} en double", species.name);
    let body = if list.is_empty() {
        let none = rules::nobody(species.name);
        if keep {
            format!("{}\n\n{none}", rules::RESERVE_NOTE)
        } else {
            none
        }
    } else {
        let lines: Vec<String> = list[page.start..page.end]
            .iter()
            .map(|holder: &Holder| {
                format!("<@{}> {}", holder.user, rules::counts(&holder.duplicate))
            })
            .collect();
        let entries: Vec<Duplicate> = list.iter().map(|holder| holder.duplicate).collect();
        format!(
            "{}\n\n{}\n-# {}",
            rules::note(keep),
            lines.join("\n"),
            rules::footer(
                &entries,
                page.current,
                page.pages,
                ("dresseur", "dresseurs")
            )
        )
    };
    let header = SectionBuilder::new(thumbnail(species.sprite_url(false, None)))
        .component(TextDisplayBuilder::new(format!("{title}\n{body}")).build())
        .build();
    let container = ContainerBuilder::new()
        .accent_color(Some(display::color(species, false)))
        .component(header)
        .component(paging(Scope::Species(species.id), page, keep, None));
    Edit::Panel(vec![container.build().into()])
}

/// Les pages, la réserve d'évolution et le retour éventuel.
fn paging(
    scope: Scope,
    page: Page,
    keep: bool,
    back: Option<twilight_model::channel::message::component::Button>,
) -> Component {
    let single = page.pages <= 1;
    let (label, style) = if keep {
        ("🧬 Réserve d'évolution", ButtonStyle::Primary)
    } else {
        ("🧬 Garder de quoi évoluer", ButtonStyle::Secondary)
    };
    let mut row = ActionRowBuilder::new()
        .component(
            ButtonBuilder::new(ButtonStyle::Secondary)
                .custom_id(page_id(scope, page.previous(), keep, Nav::Previous))
                .label("◀")
                .disabled(single)
                .build(),
        )
        .component(
            ButtonBuilder::new(ButtonStyle::Secondary)
                .custom_id(NOOP)
                .label(format!("{}/{}", page.current + 1, page.pages))
                .disabled(true)
                .build(),
        )
        .component(
            ButtonBuilder::new(ButtonStyle::Secondary)
                .custom_id(page_id(scope, page.next(), keep, Nav::Next))
                .label("▶")
                .disabled(single)
                .build(),
        )
        // Basculer la réserve repart de la première page : la liste change de longueur.
        .component(
            ButtonBuilder::new(style)
                .custom_id(page_id(scope, 0, !keep, Nav::Back))
                .label(label)
                .build(),
        );
    if let Some(back) = back {
        row = row.component(back);
    }
    row.build().into()
}

/// Le menu de la revente en lot, s'il y a de quoi revendre.
fn lots(lots: &[Lot], page: usize, keep: bool) -> Option<Component> {
    if lots.is_empty() {
        return None;
    }
    let mut menu =
        SelectMenuBuilder::new(Button::Lot { page, keep }.encode(), SelectMenuType::Text)
            .placeholder("💰 Revendre en lot");
    for lot in lots.iter().take(MENU_OPTIONS) {
        menu = menu.option(
            SelectMenuOptionBuilder::new(
                rules::lot_option(lot.species.name, lot.spare, lot.unit),
                lot.species.id.to_string(),
            )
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
