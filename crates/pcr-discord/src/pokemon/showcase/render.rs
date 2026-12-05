//! Ce que montre une vitrine : son titre, l'image de ses Pokémon (jointe, `vitrine.png`), une ligne
//! par Pokémon, et pour sa propre vitrine le menu qui en choisit un, ses flèches, son retrait et
//! l'envoi dans le salon.

use pcr_app::pokemon::showcase::{self as cases, Showcase};
use pcr_core::{
    config::Pokemon,
    links::translation::escape_inline,
    pokemon::showcase::{self as rules, Button, Shown},
};
use twilight_model::channel::message::{
    Component,
    component::{ButtonStyle, MediaGallery, MediaGalleryItem, SelectMenuType},
};
use twilight_util::builder::message::{
    ActionRowBuilder, ButtonBuilder, ContainerBuilder, SelectMenuBuilder, SelectMenuOptionBuilder,
    TextDisplayBuilder,
};

use super::super::{pc::name_of, spawn::media};

/// Le nom de l'image jointe.
pub(super) const IMAGE: &str = "vitrine.png";
/// La couleur d'une vitrine vide.
const GOLD: u32 = 0xf1_c4_0f;
/// La description d'une image tient en 1 024 caractères.
const DESCRIPTION: usize = 1024;
/// Le libellé d'une option de menu tient en 100 caractères.
const OPTION_LABEL: usize = 100;

/// Pour qui se dessine la vitrine.
#[derive(Debug, Clone, Copy)]
pub(super) enum Audience<'a> {
    /// Son propriétaire, avec ses commandes ; `selected` : le Pokémon choisi dans le menu.
    Owner { selected: Option<i64> },
    /// Un autre dresseur (`name` échappé).
    Visitor { name: &'a str },
    /// Le salon, où elle est montrée (`name` échappé) : rien d'autre que la vitrine.
    Public { name: &'a str },
}

/// La vitrine en composants : `intro` la précède (ce qui vient de changer), `image` dit si l'image
/// jointe existe ; `back` : le bouton qui ramène à l'aventure.
pub(super) fn panel(
    config: &Pokemon,
    showcase: &Showcase,
    audience: Audience<'_>,
    intro: Option<&str>,
    image: bool,
    back: Option<twilight_model::channel::message::component::Button>,
) -> Vec<Component> {
    let known = cases::known(showcase);
    let mut components: Vec<Component> = Vec::new();
    if let Some(intro) = intro {
        components.push(TextDisplayBuilder::new(intro).build().into());
    }
    let title = match audience {
        Audience::Owner { .. } => rules::own_title(known.len(), showcase.slots),
        Audience::Visitor { name } | Audience::Public { name } => rules::title_of(name),
    };
    let mut container = ContainerBuilder::new();
    if known.is_empty() {
        let empty = match audience {
            Audience::Owner { .. } => rules::own_empty(showcase.slots),
            Audience::Visitor { name } | Audience::Public { name } => rules::empty_of(name),
        };
        container = container
            .accent_color(Some(GOLD))
            .component(TextDisplayBuilder::new(empty).build());
    } else {
        let (first, species) = known[0];
        container = container
            .accent_color(Some(rules::color(species, first.shiny)))
            .component(TextDisplayBuilder::new(format!("### 🏆 {title}")).build());
        let names: Vec<String> = known.iter().map(|(found, _)| name_of(found)).collect();
        if image {
            let description: String = names.join(", ").chars().take(DESCRIPTION).collect();
            container = container.component(Component::MediaGallery(MediaGallery {
                id: None,
                items: vec![MediaGalleryItem {
                    description: Some(description),
                    media: media(format!("attachment://{IMAGE}")),
                    spoiler: None,
                }],
            }));
        }
        let lines: Vec<String> = known
            .iter()
            .zip(&names)
            .enumerate()
            .map(|(index, ((found, species), name))| {
                let nickname = found.nickname.as_deref().map(escape_inline);
                rules::line(
                    config,
                    index,
                    &Shown {
                        id: found.id,
                        species,
                        name,
                        nickname: nickname.as_deref(),
                        ball: found.ball.as_deref(),
                        origin: &found.origin,
                    },
                )
            })
            .collect();
        container = container.component(TextDisplayBuilder::new(lines.join("\n")).build());
        if let Audience::Owner { selected } = audience {
            container = container.component(picker(&known, &names, selected));
            let order: Vec<i64> = known.iter().map(|(found, _)| found.id).collect();
            if let Some(row) = selected.and_then(|id| moves(&order, id)) {
                container = container.component(row);
            }
        }
    }
    let mut buttons = Vec::new();
    if matches!(audience, Audience::Owner { .. }) && !known.is_empty() {
        buttons.push(
            ButtonBuilder::new(ButtonStyle::Secondary)
                .custom_id(Button::Share.encode())
                .label("📤 Montrer à tout le monde")
                .build(),
        );
    }
    buttons.extend(back);
    if !buttons.is_empty() {
        let mut row = ActionRowBuilder::new();
        for button in buttons {
            row = row.component(button);
        }
        container = container.component(row.build());
    }
    components.push(container.build().into());
    components
}

/// Le menu de sa vitrine : choisir un Pokémon montre ses flèches et son retrait.
fn picker(
    known: &[(
        &cases::Individual,
        &'static pcr_core::pokemon::species::Species,
    )],
    names: &[String],
    selected: Option<i64>,
) -> Component {
    let mut menu = SelectMenuBuilder::new(Button::Pick.encode(), SelectMenuType::Text)
        .placeholder("Déplacer ou retirer un Pokémon");
    for (index, ((found, _), name)) in known.iter().zip(names).enumerate() {
        let label = format!("{}. #{} {name}", index + 1, found.id);
        let option = SelectMenuOptionBuilder::new(
            label.chars().take(OPTION_LABEL).collect::<String>(),
            found.id.to_string(),
        )
        .default(selected == Some(found.id));
        menu = menu.option(option.build());
    }
    ActionRowBuilder::new()
        .component(menu.build())
        .build()
        .into()
}

/// Les flèches et le retrait du Pokémon choisi, d'après l'ordre de la liste (`order`) ; `None` s'il
/// n'est plus exposé.
fn moves(order: &[i64], id: i64) -> Option<Component> {
    let index = order.iter().position(|found| *found == id)?;
    let arrow = |label: &str, place: usize, disabled: bool| {
        ButtonBuilder::new(ButtonStyle::Secondary)
            .custom_id(Button::Move { pokemon: id, place }.encode())
            .label(label)
            .disabled(disabled)
            .build()
    };
    Some(
        ActionRowBuilder::new()
            .component(arrow("⬅️ Avancer", index.max(1), index == 0))
            .component(arrow("➡️ Reculer", index + 2, index + 1 >= order.len()))
            .component(
                ButtonBuilder::new(ButtonStyle::Danger)
                    .custom_id(Button::Remove { pokemon: id }.encode())
                    .label("↩️ Retirer")
                    .build(),
            )
            .build()
            .into(),
    )
}
