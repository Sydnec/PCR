//! Les écrans privés du parc : la visite (la rencontre et ses boutons, ou le bilan et son partage),
//! le choix des générations visées et la confirmation de l'entrée payante. Une visite ne s'affiche que
//! de deux façons, et un seul point d'entrée les rend, pour que l'entrée, la reprise et les actions
//! montrent rigoureusement la même chose.

use std::fmt::Write as _;

use pcr_app::pokemon::safari::{Encounter, Offer, Visit};
use pcr_core::{
    config::Pokemon,
    pokemon::{
        display, generation,
        rarity::rarity_of,
        safari::{self as rules, Button, GenerationChoice, Mode, text},
    },
};
use twilight_model::channel::message::{
    Component, EmojiReactionType,
    component::{ButtonStyle, MediaGallery, MediaGalleryItem, SelectMenuType},
};
use twilight_util::builder::message::{
    ActionRowBuilder, ButtonBuilder, ContainerBuilder, SelectMenuBuilder, SelectMenuOptionBuilder,
    TextDisplayBuilder,
};

use super::public::recap;
use crate::{
    pokemon::{
        sheet::{self, Owner},
        spawn::media,
    },
    ui,
};

fn unicode(name: &str) -> EmojiReactionType {
    EmojiReactionType::Unicode {
        name: name.to_owned(),
    }
}

/// La visite : `intro` en tête (la dernière action, la reprise, l'entrée), puis la rencontre, ou le
/// bilan une fois finie.
pub(super) fn visit(
    config: &Pokemon,
    visit: &Visit,
    intro: Option<&str>,
    now_ms: i64,
) -> Vec<Component> {
    let mut components = Vec::new();
    match &visit.encounter {
        Some(encounter) if !visit.finished(now_ms) => {
            components.push(encounter_panel(config, visit, encounter, intro));
            components.push(action_row(config, visit, encounter));
        }
        _ => {
            // Un direct se clôt sur le bilan : on le dit, sinon l'absence du bouton de partage
            // ressemblerait à un oubli.
            let mut lead = intro.map(str::to_owned);
            if let Some(channel) = visit.published_in {
                let line = text::live_recap(channel);
                lead = Some(lead.map_or_else(|| line.clone(), |lead| format!("{lead}\n{line}")));
            }
            components.push(recap(config, visit, lead.as_deref(), None));
            if visit.shareable {
                let share = ButtonBuilder::new(ButtonStyle::Secondary)
                    .custom_id(
                        Button::Share {
                            session: visit.session.id,
                        }
                        .encode(),
                    )
                    .label(text::SHARE_LABEL)
                    .emoji(unicode("📤"))
                    .build();
                components.push(ActionRowBuilder::new().component(share).build().into());
            }
        }
    }
    components
}

fn encounter_panel(
    config: &Pokemon,
    visit: &Visit,
    encounter: &Encounter,
    intro: Option<&str>,
) -> Component {
    let safari = &config.safari;
    let species = encounter.species;
    let rarity = rarity_of(species, config);
    let name = display::display_name(species, false, encounter.sex, encounter.form.as_deref());
    let mut head = String::new();
    if let Some(intro) = intro {
        let _ = writeln!(head, "{intro}");
    }
    let _ = write!(
        head,
        "### {}",
        text::encounter_title(&name, encounter.shiny)
    );
    let probability = rules::catch_probability(config, encounter.catch_rate, encounter.bait);
    let mut lines = vec![
        format!("**Rareté** {} {}", rarity.icon(), rarity.label()),
        format!("**Type** {}", species.types.join(" / ")),
        format!(
            "**Chances de capture**\n{}",
            text::chances(
                probability,
                encounter.bait,
                rules::bait_factor(safari, encounter.bait),
                rules::flee_chance(safari, encounter.bait)
            )
        ),
    ];
    // La lignée dit déjà ce que le dresseur a du Pokémon rencontré (▸) : « Ton Pokédex » ne sert
    // qu'à une espèce seule. Une collection illisible omet les deux plutôt que d'annoncer zéro.
    let sheet = &encounter.sheet;
    if sheet.chain.len() > 1 {
        if sheet.owned.is_some() {
            lines.extend(sheet::lineage(sheet, Owner::Reader));
        }
    } else if let Some(owned) = &sheet.owned {
        let mine = owned.get(&species.id).copied().unwrap_or_default();
        lines.push(format!(
            "**Ton Pokédex**\n{}",
            text::owned_line(mine.normal, mine.shiny, encounter.shiny, false)
        ));
    }
    if let Some(forms) = sheet::forms(sheet) {
        lines.push(format!("**Formes**\n{forms}"));
    }
    lines.push(format!(
        "**Actions restantes** {}",
        text::actions_left(visit.session.actions_left, safari)
    ));
    let mut footer = vec![text::encounter_footer(
        species.id,
        visit.session.encounter_no,
    )];
    if sheet.chain.len() > 1 {
        footer.extend(sheet::legend(&sheet.chain).into_iter().map(str::to_owned));
    }
    let image = MediaGallery {
        id: None,
        items: vec![MediaGalleryItem {
            description: None,
            media: media(species.sprite_url(encounter.shiny, encounter.form.as_deref())),
            spoiler: None,
        }],
    };
    ContainerBuilder::new()
        .accent_color(Some(display::color(species, encounter.shiny)))
        .component(TextDisplayBuilder::new(head).build())
        .component(Component::MediaGallery(image))
        .component(TextDisplayBuilder::new(lines.join("\n")).build())
        .component(TextDisplayBuilder::new(format!("-# {}", footer.join("\n-# "))).build())
        .build()
        .into()
}

/// Les trois gestes, et le direct tant que rien n'est publié. `actions_left` voyage dans les boutons :
/// il décroît à chaque action, et un second clic sur le même écran n'a plus de correspondance.
fn action_row(config: &Pokemon, visit: &Visit, encounter: &Encounter) -> Component {
    let safari = &config.safari;
    let session = visit.session.id;
    let token = visit.session.actions_left;
    let mut ball = ButtonBuilder::new(ButtonStyle::Primary)
        .custom_id(Button::Ball { session, token }.encode())
        .label(&safari.ball.label);
    if let Some(emoji) = ui::emoji(&safari.ball.emoji) {
        ball = ball.emoji(emoji);
    }
    let mut row = ActionRowBuilder::new()
        .component(ball.build())
        .component(
            ButtonBuilder::new(ButtonStyle::Secondary)
                .custom_id(Button::Bait { session, token }.encode())
                .label(text::BAIT_LABEL)
                .emoji(unicode("🍎"))
                // Au plafond, mieux vaut fermer le bouton que de laisser brûler une action.
                .disabled(rules::bait_capped(safari, encounter.bait))
                .build(),
        )
        .component(
            ButtonBuilder::new(ButtonStyle::Secondary)
                .custom_id(Button::Flee { session, token }.encode())
                .label(text::FLEE_LABEL)
                .emoji(unicode("🏃"))
                .build(),
        );
    if visit.shareable {
        row = row.component(
            ButtonBuilder::new(ButtonStyle::Secondary)
                .custom_id(Button::Live { session }.encode())
                .label(text::LIVE_LABEL)
                .emoji(unicode("📡"))
                .build(),
        );
    }
    row.build().into()
}

/// Ce que l'entrée payante consomme.
pub(super) fn cost_line(offer: &Offer) -> String {
    text::cost_line(offer.tickets, offer.price, offer.balance)
}

/// Le bouton qui paie, avec ce qu'il consomme, à côté de celui qui renonce.
fn paid_buttons(offer: &Offer, go: &Button) -> Component {
    let label = if offer.tickets > 0 {
        text::TICKET_LABEL.to_owned()
    } else {
        text::pay_label(offer.price)
    };
    ActionRowBuilder::new()
        .component(
            ButtonBuilder::new(ButtonStyle::Success)
                .custom_id(go.encode())
                .label(label)
                .emoji(unicode("🌿"))
                .build(),
        )
        .component(
            ButtonBuilder::new(ButtonStyle::Secondary)
                .custom_id(Button::Cancel.encode())
                .label(text::CANCEL_LABEL)
                .build(),
        )
        .build()
        .into()
}

/// Le choix des générations visées : un menu, toutes cochées au départ, et le bouton qui entre. Le
/// bouton porte le choix (« 1,2 ») : le menu réécrit le message, rien n'est gardé en mémoire.
/// `offer` : l'entrée payante, dont le bouton est la confirmation.
pub(super) fn picker(
    mode: Mode,
    choices: &[GenerationChoice],
    selected: &[u8],
    offer: Option<&Offer>,
) -> Vec<Component> {
    let all: Vec<u8> = choices.iter().map(|choice| choice.generation).collect();
    let valid: Vec<u8> = selected
        .iter()
        .copied()
        .filter(|generation| all.contains(generation))
        .collect();
    let chosen = if valid.is_empty() { all } else { valid };
    let mut menu =
        SelectMenuBuilder::new(Button::Generations { mode }.encode(), SelectMenuType::Text)
            .placeholder(text::PICKER_PLACEHOLDER)
            .min_values(1)
            .max_values(u8::try_from(choices.len()).unwrap_or(u8::MAX));
    for choice in choices {
        menu = menu.option(
            SelectMenuOptionBuilder::new(
                text::generation_label(&generation::ordinal(choice.generation)),
                choice.generation.to_string(),
            )
            .description(text::generation_species(choice.species))
            .default(chosen.contains(&choice.generation))
            .build(),
        );
    }
    let go = Button::Go {
        mode,
        generations: rules::encode_generations(&chosen),
    };
    let enter = match offer {
        Some(offer) => paid_buttons(offer, &go),
        None => ActionRowBuilder::new()
            .component(
                ButtonBuilder::new(ButtonStyle::Success)
                    .custom_id(go.encode())
                    .label(text::ENTER_LABEL)
                    .emoji(unicode("🌿"))
                    .build(),
            )
            .build()
            .into(),
    };
    let cost = offer.map(cost_line);
    vec![
        TextDisplayBuilder::new(text::picker(cost.as_deref()))
            .build()
            .into(),
        ActionRowBuilder::new()
            .component(menu.build())
            .build()
            .into(),
        enter,
    ]
}

/// Ce que le bouton du Centre répond, avant tout débit : la visite en cours, le parc offert, le refus
/// prévisible avec ses chiffres, ou la confirmation (le choix des générations dès la 2ᵉ).
pub(super) fn offer(
    config: &Pokemon,
    offer: &Offer,
    selected: &[u8],
    now_ms: i64,
) -> Vec<Component> {
    if let Some(ongoing) = &offer.ongoing {
        return visit(config, ongoing, Some(text::RESUMED), now_ms);
    }
    let notice = |line: String| vec![TextDisplayBuilder::new(line).build().into()];
    if !offer.enabled {
        return notice(text::DISABLED.to_owned());
    }
    if offer.free_park.is_some() {
        return notice(text::free_park(&config.safari));
    }
    if let Some(refusal) = &offer.refusal {
        return notice(refusal.clone());
    }
    match offer.choices.as_slice() {
        [only] => vec![
            TextDisplayBuilder::new(text::confirm(
                config.safari.actions_per_session,
                &cost_line(offer),
            ))
            .build()
            .into(),
            paid_buttons(
                offer,
                &Button::Go {
                    mode: Mode::Paid,
                    generations: only.generation.to_string(),
                },
            ),
        ],
        choices => picker(Mode::Paid, choices, selected, Some(offer)),
    }
}
