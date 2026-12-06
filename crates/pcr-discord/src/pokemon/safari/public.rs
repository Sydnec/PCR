//! Les messages publics du parc, rendus pour le worker : le parc (`safari_park`, son bouton
//! d'entrée, puis sa fermeture) et la visite publiée (`safari_live` : le direct tant qu'elle court,
//! puis son bilan signé). Le bilan privé et le public sont le même panneau : un second aurait divergé
//! au premier champ ajouté.

use std::fmt::Write as _;

use pcr_app::{
    App,
    pokemon::safari::{self as cases, Author, Event, Park, Published, Visit},
};
use pcr_core::{
    config::{Pokemon, Safari},
    pokemon::{
        display,
        rarity::rarity_of,
        safari::{Button, Outcome, text},
        species,
    },
};
use twilight_model::{
    channel::message::{Component, component::ButtonStyle},
    id::Id,
};
use twilight_util::builder::message::{
    ActionRowBuilder, ButtonBuilder, ContainerBuilder, SectionBuilder, TextDisplayBuilder,
    ThumbnailBuilder,
};

use crate::pokemon::spawn::media;
use crate::public_messages::{RenderFuture, Rendered};

/// Le vert du parc.
pub(super) const GREEN: u32 = 0x2e_cc_71;
/// Le gris d'un parc fermé ou d'un bilan vide.
const GREY: u32 = 0x4f_54_5c;

pub(crate) fn render_park(app: &App, id: i64) -> RenderFuture<'_> {
    Box::pin(async move {
        Ok(cases::park(app, id).await?.map(|park| {
            let safari = &app.game_config().pokemon.safari;
            let mut ping_roles = Vec::new();
            let mut ping_users = Vec::new();
            let mut components = Vec::new();
            // L'annonce appelle le rôle du jeu, ou le seul dresseur à qui le parc est offert.
            let mention = match park.reserved_for {
                Some(user) => {
                    ping_users.extend(u64::try_from(user).ok().and_then(Id::new_checked));
                    Some(format!("<@{user}>"))
                }
                None => app.instance.discord.pokemon_role_id.map(|role| {
                    ping_roles.extend(Id::new_checked(role));
                    format!("<@&{role}>")
                }),
            };
            if let Some(mention) = mention.filter(|_| park.open) {
                components.push(TextDisplayBuilder::new(mention).build().into());
            }
            components.push(park_panel(safari, &park));
            Rendered {
                components,
                ping_roles,
                ping_users,
                embeds: Vec::new(),
                content: None,
            }
        }))
    })
}

fn park_panel(safari: &Safari, park: &Park) -> Component {
    if !park.open {
        return ContainerBuilder::new()
            .accent_color(Some(GREY))
            .component(
                TextDisplayBuilder::new(format!(
                    "### {}\n{}\n-# Parc #{}",
                    text::PARK_CLOSED_TITLE,
                    text::park_closed(park.entries),
                    park.id
                ))
                .build(),
            )
            .build()
            .into();
    }
    let reserved = park.reserved_for.is_some();
    let body = format!(
        "### {}\n{}\n\n**{}**\n{}\n\n**{}**\n{}\n\n{} · {}\n-# {}",
        text::park_title(reserved),
        text::park_intro(park.reserved_for),
        text::PARK_AWAITS,
        text::park_awaits(safari),
        text::PARK_PLAYS,
        text::park_plays(safari),
        text::park_closes(park.expires_at),
        text::park_entries(park.entries),
        text::park_footer(park.id, reserved)
    );
    let enter = ButtonBuilder::new(ButtonStyle::Success)
        .custom_id(Button::Enter { park: park.id }.encode())
        .label(text::ENTER_LABEL)
        .emoji(
            twilight_model::channel::message::EmojiReactionType::Unicode {
                name: "🏕️".to_owned(),
            },
        )
        .build();
    ContainerBuilder::new()
        .accent_color(Some(GREEN))
        .component(TextDisplayBuilder::new(body).build())
        .component(ActionRowBuilder::new().component(enter).build())
        .build()
        .into()
}

pub(crate) fn render_live(app: &App, id: i64) -> RenderFuture<'_> {
    Box::pin(async move {
        Ok(cases::published(app, id).await?.map(|published| {
            let now_ms = app.clock.now().as_millisecond();
            let config = app.game_config();
            let config = &config.pokemon;
            let component = if published.visit.finished(now_ms) {
                let intro = text::expired_before_end(published.visit.session.actions_left);
                let author = published.author.clone().unwrap_or_else(|| Author {
                    name: text::DEFAULT_AUTHOR.to_owned(),
                    avatar: None,
                });
                recap(config, &published.visit, intro.as_deref(), Some(&author))
            } else {
                live(config, &published)
            };
            Rendered {
                components: vec![component],
                ping_roles: Vec::new(),
                ping_users: Vec::new(),
                embeds: Vec::new(),
                content: None,
            }
        }))
    })
}

/// Le direct : qui joue, le Pokémon en vignette, sa lignée en une ligne, les dernières actions et
/// les prises. Chances, type et rareté restent dans la vue du dresseur : ils ne servent qu'à qui lance.
fn live(config: &Pokemon, published: &Published) -> Component {
    let safari = &config.safari;
    let visit = &published.visit;
    let session = &visit.session;
    let Some(encounter) = &visit.encounter else {
        return recap(config, visit, None, published.author.as_ref());
    };
    let species = encounter.species;
    let name = display::display_name(species, false, encounter.sex, encounter.form.as_deref());
    let author = published
        .author
        .as_ref()
        .map_or(text::DEFAULT_AUTHOR, |author| author.name.as_str());
    let mut head = format!(
        "-# {}\n### {}\n{}",
        text::live_author(author),
        text::live_title(&name, encounter.shiny),
        text::live_actions(session.actions_left, safari)
    );
    let sheet = &encounter.sheet;
    if let Some(owned) = &sheet.owned {
        if sheet.chain.len() > 1 {
            let _ = write!(
                head,
                "\n**{}**\n{}",
                text::THEIR_LINEAGE,
                compact_lineage(sheet, encounter.shiny)
            );
        } else {
            let mine = owned.get(&species.id).copied().unwrap_or_default();
            let _ = write!(
                head,
                "\n**{}**\n{}",
                text::THEIR_DEX,
                text::owned_line(mine.normal, mine.shiny, encounter.shiny, true)
            );
        }
    }
    let lines: Vec<String> = published
        .events
        .iter()
        .filter_map(|event| event_line(safari, event))
        .collect();
    let caught = catch_names(config, visit, false);
    let body = format!(
        "**{}**\n{}\n\n**{}**\n{}",
        text::RECENT_ACTIONS,
        if lines.is_empty() {
            text::NO_ACTIONS.to_owned()
        } else {
            lines.join("\n")
        },
        text::live_catches(caught.len()),
        if caught.is_empty() {
            text::NOTHING_YET.to_owned()
        } else {
            caught.join(", ")
        }
    );
    let thumbnail = ThumbnailBuilder::new(media(
        species.sprite_url(encounter.shiny, encounter.form.as_deref()),
    ))
    .build();
    ContainerBuilder::new()
        .accent_color(Some(display::color(species, encounter.shiny)))
        .component(
            SectionBuilder::new(thumbnail)
                .component(TextDisplayBuilder::new(head).build())
                .build(),
        )
        .component(TextDisplayBuilder::new(body).build())
        .build()
        .into()
}

/// La lignée en une ligne, pour les spectateurs : les stades par des flèches, un embranchement
/// (Évoli) par des barres, et seul ce que le dresseur possède se marque.
fn compact_lineage(sheet: &pcr_app::pokemon::sheet::Sheet, shiny: bool) -> String {
    let owned = sheet.owned.as_ref();
    let mut stages: Vec<(u8, Vec<String>)> = Vec::new();
    for link in &sheet.chain {
        let counts = owned
            .and_then(|owned| owned.get(&link.species.id).copied())
            .unwrap_or_default();
        let has = if shiny {
            counts.shiny > 0
        } else {
            counts.normal + counts.shiny > 0
        };
        let label = if link.species.id == sheet.species.id {
            format!("__**{}**__", link.species.name)
        } else {
            link.species.name.to_owned()
        };
        let entry = format!("{} {label}", if has { "✅" } else { "❔" });
        match stages
            .iter_mut()
            .find(|(stage, _)| *stage == link.species.stage)
        {
            Some((_, names)) => names.push(entry),
            None => stages.push((link.species.stage, vec![entry])),
        }
    }
    stages.sort_by_key(|(stage, _)| *stage);
    stages
        .into_iter()
        .map(|(_, names)| names.join(" / "))
        .collect::<Vec<_>>()
        .join(" → ")
}

fn event_line(safari: &Safari, event: &Event) -> Option<String> {
    let outcome = Outcome::from_key(&event.outcome)?;
    let species = u16::try_from(event.species_id)
        .ok()
        .and_then(species::get)?;
    let sex = event.sex.as_deref().and_then(species::Sex::from_code);
    let name = display::display_name(species, event.shiny, sex, event.form.as_deref());
    Some(text::event_line(outcome, &name, safari))
}

/// Les noms des prises ; `rarity` les précède de leur pastille (le bilan, une par ligne).
fn catch_names(config: &Pokemon, visit: &Visit, rarity: bool) -> Vec<String> {
    visit
        .catches
        .iter()
        .filter_map(|catch| {
            let species = u16::try_from(catch.species_id)
                .ok()
                .and_then(species::get)?;
            let name = display::display_name(species, catch.shiny, None, catch.form.as_deref());
            Some(if rarity {
                format!("{} {name}", rarity_of(species, config).icon())
            } else {
                name
            })
        })
        .collect()
}

/// Le bilan d'une visite ; `author` le signe pour le salon, `intro` le précède (la dernière action,
/// ou les actions jamais jouées).
pub(super) fn recap(
    config: &Pokemon,
    visit: &Visit,
    intro: Option<&str>,
    author: Option<&Author>,
) -> Component {
    let safari = &config.safari;
    let session = &visit.session;
    let caught = catch_names(config, visit, true);
    let mut body = format!("### {}\n", text::RECAP_TITLE);
    if let Some(intro) = intro {
        let _ = write!(body, "{intro}\n\n");
    }
    let _ = write!(
        body,
        "{}\n\n**{}**\n{}\n\n**{}**\n{}\n-# {}",
        text::recap_line(caught.len(), author.map(|author| author.name.as_str())),
        text::recap_catches_title(author.is_some()),
        if caught.is_empty() {
            text::RECAP_NOTHING.to_owned()
        } else {
            caught.join("\n")
        },
        text::recap_actions_title(safari),
        text::recap_actions(
            safari,
            session.balls_thrown,
            session.baits_used,
            session.flees
        ),
        text::recap_footer(session.id)
    );
    let color = if caught.is_empty() { GREY } else { GREEN };
    let text_display = TextDisplayBuilder::new(body).build();
    let container = ContainerBuilder::new().accent_color(Some(color));
    match author.and_then(|author| author.avatar.clone()) {
        Some(avatar) => container
            .component(
                SectionBuilder::new(ThumbnailBuilder::new(media(avatar)).build())
                    .component(text_display)
                    .build(),
            )
            .build()
            .into(),
        None => container.component(text_display).build().into(),
    }
}
