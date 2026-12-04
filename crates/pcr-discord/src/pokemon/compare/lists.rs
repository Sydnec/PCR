//! Les deux listes de la comparaison : avec qui échanger (depuis ses doublons, et son menu qui ouvre
//! la comparaison avec l'un d'eux), et à qui manque une espèce (depuis la fiche de `/pokedex`).

use pcr_app::pokemon::compare as cases;
use pcr_core::pokemon::{
    compare::{self as rules, Button},
    dex::{Nav, Page},
    display, species,
};
use twilight_model::channel::message::component::{ButtonStyle, SelectMenuType};
use twilight_util::builder::message::{
    ActionRowBuilder, ButtonBuilder, ContainerBuilder, SectionBuilder, SelectMenuBuilder,
    SelectMenuOptionBuilder, TextDisplayBuilder,
};

use super::{BLUE, MENU_OPTIONS, paging, read_failed};
use crate::{
    Ctx,
    interactions::{EXPIRED, Edit, Reply},
    pokemon::{dex::trainer_label, pc::thumbnail},
};

/// Le bouton des doublons : avec qui échanger, dans un nouveau panneau.
pub(crate) fn partners_button() -> twilight_model::channel::message::component::Button {
    ButtonBuilder::new(ButtonStyle::Secondary)
        .custom_id(
            Button::Partners {
                keep: true,
                page: 0,
                nav: Nav::Open,
            }
            .encode(),
        )
        .label("🤝 Avec qui échanger")
        .build()
}

/// Le bouton de la fiche d'une espèce : à qui elle manque, dans un nouveau panneau.
pub(crate) fn needers_button(species: u16) -> twilight_model::channel::message::component::Button {
    ButtonBuilder::new(ButtonStyle::Secondary)
        .custom_id(
            Button::Needers {
                species,
                keep: true,
                page: 0,
                nav: Nav::Open,
            }
            .encode(),
        )
        .label("📥 À qui il manque")
        .build()
}

/// Une page d'une des deux listes : ouverte depuis un autre panneau, elle s'affiche à côté.
pub(super) fn component(ctx: &Ctx, viewer: i64, button: Button) -> Reply {
    let ctx = ctx.clone();
    let (open, work): (bool, _) = match button {
        Button::Partners { keep, page, nav } => (nav == Nav::Open, List::Partners { keep, page }),
        Button::Needers {
            species,
            keep,
            page,
            nav,
        } => (
            nav == Nav::Open,
            List::Needers {
                species,
                keep,
                page,
            },
        ),
        _ => return crate::ui::ephemeral_text(EXPIRED).into(),
    };
    let run = async move {
        Ok(match work {
            List::Partners { keep, page } => partners(&ctx, viewer, keep, page).await,
            List::Needers {
                species,
                keep,
                page,
            } => needers(&ctx, viewer, species, keep, page).await,
        })
    };
    if open {
        Reply::later(true, run)
    } else {
        Reply::later_update(run)
    }
}

#[derive(Debug, Clone, Copy)]
enum List {
    Partners {
        keep: bool,
        page: usize,
    },
    Needers {
        species: u16,
        keep: bool,
        page: usize,
    },
}

async fn partners(ctx: &Ctx, viewer: i64, keep: bool, page: usize) -> Edit {
    let found = match cases::partners(&ctx.app, viewer, keep).await {
        Ok(found) => found,
        Err(error) => return read_failed(&error),
    };
    let size = ctx.app.game_config().pokemon.box_.page_size;
    let page = Page::of(found.list.len(), page, size);
    let mut parts = vec![
        "### 🤝 Avec qui échanger".to_owned(),
        rules::PARTNERS_INTRO.to_owned(),
    ];
    if keep {
        parts.push(rules::RESERVE_NOTE.to_owned());
    }
    let shown = &found.list[page.start..page.end];
    if shown.is_empty() {
        parts.push(
            if found.offers == 0 {
                rules::NOTHING_TO_OFFER
            } else {
                rules::NOBODY
            }
            .to_owned(),
        );
    } else {
        let lines: Vec<String> = shown
            .iter()
            .map(|p| rules::partner_line(p.user, p.swaps, p.give, p.get))
            .collect();
        parts.push(format!(
            "{}\n-# {}",
            lines.join("\n"),
            rules::list_footer(page.current, page.pages, found.list.len())
        ));
    }
    let mut container = ContainerBuilder::new()
        .accent_color(Some(BLUE))
        .component(TextDisplayBuilder::new(parts.join("\n\n")).build());
    if !shown.is_empty() {
        let mut menu = SelectMenuBuilder::new(Button::Pick { keep }.encode(), SelectMenuType::Text)
            .placeholder("Comparer avec…");
        // Les pseudos se lisent ensemble : un par un, une page attendrait autant d'allers-retours.
        let mut names = tokio::task::JoinSet::new();
        for (index, partner) in shown.iter().take(MENU_OPTIONS).enumerate() {
            let ctx = ctx.clone();
            let user = partner.user;
            names.spawn(async move { (index, user, trainer_label(&ctx, user).await) });
        }
        let mut found: Vec<(usize, i64, String)> = names.join_all().await;
        found.sort_by_key(|(index, _, _)| *index);
        for (_, user, name) in found {
            menu = menu.option(SelectMenuOptionBuilder::new(name, user.to_string()).build());
        }
        container = container.component(ActionRowBuilder::new().component(menu.build()).build());
    }
    let turn = |page, keep, nav| Button::Partners { keep, page, nav }.encode();
    container = container.component(paging(page, keep, turn));
    Edit::Panel(vec![container.build().into()])
}

async fn needers(ctx: &Ctx, viewer: i64, species: u16, keep: bool, page: usize) -> Edit {
    // Un bouton d'une espèce encore fermée (ancien ou forgé) ne montre rien.
    let generation = pcr_app::pokemon::generation(&ctx.app);
    let Some(species) = species::available(species, generation) else {
        return Edit::Notice(EXPIRED.to_owned());
    };
    let found = match cases::needers(&ctx.app, viewer, species, keep).await {
        Ok(found) => found,
        Err(error) => return read_failed(&error),
    };
    let size = ctx.app.game_config().pokemon.box_.page_size;
    let page = Page::of(found.list.len(), page, size);
    let mut parts = vec![
        rules::needers_title(species.name),
        rules::needers_intro(species.name, found.offer.as_ref()),
    ];
    if keep {
        parts.push(rules::RESERVE_NOTE.to_owned());
    }
    if found.list.is_empty() {
        parts.push(rules::everyone_has(species.name));
    } else {
        let lines: Vec<String> = found.list[page.start..page.end]
            .iter()
            .map(|needer| rules::needer_line(needer.user, needer.back))
            .collect();
        parts.push(format!(
            "{}\n-# {}",
            lines.join("\n"),
            rules::list_footer(page.current, page.pages, found.list.len())
        ));
    }
    let header = SectionBuilder::new(thumbnail(species.sprite_url(false, None)))
        .component(TextDisplayBuilder::new(parts.join("\n\n")).build())
        .build();
    let id = species.id;
    let turn = move |page, keep, nav| {
        Button::Needers {
            species: id,
            keep,
            page,
            nav,
        }
        .encode()
    };
    let container = ContainerBuilder::new()
        .accent_color(Some(display::color(species, false)))
        .component(header)
        .component(paging(page, keep, turn));
    Edit::Panel(vec![container.build().into()])
}
