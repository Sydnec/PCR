//! Le sac (`/pk inventaire` en v1, Mon aventure › Sac) : les objets en poche, dans l'ordre du
//! catalogue, avec ce qu'ils font et ce qu'ils rapportent revendus, puis les balls de la boutique.
//! Textes de la v1, dont l'embed devient un conteneur.

use std::fmt::Write as _;

use pcr_app::{
    error::UseCaseError,
    pokemon::bag::{self as cases, Bag},
};
use pcr_core::format;
use twilight_model::channel::message::Component;
use twilight_util::builder::message::{ActionRowBuilder, ContainerBuilder, TextDisplayBuilder};

use super::{adventure, dex::trainer_name};
use crate::{
    Ctx,
    interactions::{Edit, Reply},
};

/// La couleur du sac en v1.
const OCHRE: u32 = 0xc2_7c_0e;
/// Ce que Discord accepte dans un seul bloc de texte : le sac plein le dépasse depuis les objets de
/// la 3ᵉ génération, il s'écrit donc en plusieurs blocs.
const BLOCK_MAX: usize = 2000;
const READ_FAILED: &str = "❌ Erreur base de données.";

/// Le sac de `owner` à la place de l'aventure ; un refus ou une lecture ratée la laisse en place.
pub(crate) fn show(ctx: &Ctx, viewer: i64, owner: i64) -> Reply {
    let ctx = ctx.clone();
    Reply::later_update(async move { Ok(edit(&ctx, viewer, owner).await) })
}

/// Le sac, prêt à remplacer le panneau.
pub(super) async fn edit(ctx: &Ctx, viewer: i64, owner: i64) -> Edit {
    match cases::view(&ctx.app, owner).await {
        Ok(bag) => {
            let name = (viewer != owner).then_some(trainer_name(ctx, owner).await);
            Edit::Panel(vec![panel(&bag, owner, name.as_deref())])
        }
        Err(UseCaseError::Refused(refusal)) => Edit::Notice(refusal.text().to_owned()),
        Err(UseCaseError::Db(error)) => {
            tracing::error!(?error, "reading a bag failed");
            Edit::Notice(READ_FAILED.to_owned())
        }
    }
}

/// Le sac : `name` est celui d'un autre dresseur (échappé), `None` pour le sien, qu'il tutoie et où
/// il revend.
pub(crate) fn panel(bag: &Bag, owner: i64, name: Option<&str>) -> Component {
    let mut container = ContainerBuilder::new().accent_color(Some(OCHRE));
    for block in blocks(&entries(bag, name)) {
        container = container.component(TextDisplayBuilder::new(block).build());
    }
    if name.is_none()
        && let Some(menu) = super::sell::item_menu(bag, owner)
    {
        container = container.component(menu);
    }
    container
        .component(
            ActionRowBuilder::new()
                .component(adventure::back(owner))
                .build(),
        )
        .build()
        .into()
}

/// Les blocs de texte du sac : ses entrées mises bout à bout, un saut de ligne entre deux, et un
/// nouveau bloc quand la suivante ferait déborder le courant. Une entrée n'est jamais coupée.
fn blocks(entries: &[String]) -> Vec<String> {
    let mut blocks: Vec<String> = Vec::new();
    for entry in entries {
        match blocks.last_mut() {
            Some(block) if block.chars().count() + 1 + entry.chars().count() <= BLOCK_MAX => {
                block.push('\n');
                block.push_str(entry);
            }
            _ => blocks.push(entry.clone()),
        }
    }
    blocks
}

/// Les entrées du sac, dans l'ordre : le titre et le compte, chaque objet, les balls spéciales.
fn entries(bag: &Bag, name: Option<&str>) -> Vec<String> {
    let mut text = name.map_or_else(
        || "### 🎒 Ton inventaire".to_owned(),
        |name| format!("### 🎒 Inventaire de {name}"),
    );
    let specials = bag.specials.as_deref().unwrap_or_default();
    if bag.items.is_empty() && specials.is_empty() {
        text.push('\n');
        text.push_str(if name.is_some() {
            "*Son inventaire est vide.*"
        } else {
            "*Ton inventaire est vide.* Les objets se trouvent, ils ne s'achètent pas."
        });
        return vec![text];
    }
    let total: i64 = bag.items.iter().map(|item| item.count).sum();
    if bag.items.is_empty() {
        text.push_str("\n*Aucun objet, seulement des balls de la boutique.*");
    } else {
        let plural = if total > 1 { "s" } else { "" };
        let _ = write!(
            text,
            "\n**{}** objet{plural} en poche.",
            format::number(total)
        );
    }
    let mut entries = vec![text];
    for item in &bag.items {
        let count = format::number(item.count);
        let entry = match &item.known {
            Some(known) => {
                let mut entry = format!("**{} {} ×{count}**", known.emoji, known.label);
                if let Some(description) = &known.description {
                    let _ = write!(entry, "\n{description}");
                }
                // La valeur de revente n'est écrite qu'une fois, là où elle est décidée.
                if known.sell_value > 0 {
                    let _ = write!(
                        entry,
                        "\n*Se revend **{}** points pièce.*",
                        format::number(i64::from(known.sell_value))
                    );
                }
                entry
            }
            None => format!(
                "**❔ `{}` ×{count}**\n*Objet retiré du catalogue.*",
                item.key
            ),
        };
        entries.push(entry);
    }
    // Les balls de la boutique, à part : ce ne sont pas des objets du catalogue, et leur date
    // d'achat décide de leur usage.
    if !specials.is_empty() {
        let mut entry = "**Balls spéciales**".to_owned();
        for ball in specials {
            let _ = write!(
                entry,
                "\n{} {} ×{}",
                ball.emoji,
                ball.label,
                format::number(ball.held)
            );
        }
        entries.push(entry);
    }
    entries
}

#[cfg(test)]
mod tests {
    use pcr_app::pokemon::bag::{Item, Known, Special};
    use pcr_core::{config::Pokemon, pokemon::items};

    use super::*;

    /// Le sac le plus chargé que permet le catalogue par défaut tient dans un message.
    #[test]
    fn a_bag_holding_the_whole_catalogue_fits_in_a_message() {
        let config = Pokemon::default();
        let bag = Bag {
            items: items::all(&config)
                .map(|item| Item {
                    key: item.key.to_owned(),
                    count: 99_999,
                    known: Some(Known {
                        label: item.label.to_owned(),
                        emoji: item.emoji.to_owned(),
                        description: item.item.description.clone(),
                        sell_value: item.sell_value(),
                    }),
                })
                .collect(),
            specials: Some(
                config
                    .capture
                    .special_balls
                    .entries()
                    .into_iter()
                    .map(|(_, ball)| Special {
                        label: ball.label.clone(),
                        emoji: ball.emoji.clone(),
                        held: 99_999,
                    })
                    .collect(),
            ),
        };
        let Component::Container(container) = panel(&bag, 1, Some(&"W".repeat(32))) else {
            panic!("a container");
        };
        let text: usize = container
            .components
            .iter()
            .map(|component| match component {
                Component::TextDisplay(display) => display.content.chars().count(),
                _ => 0,
            })
            .sum();
        assert!(text <= 4000, "{text} caractères");
        for component in &container.components {
            if let Component::TextDisplay(display) = component {
                assert!(display.content.chars().count() <= BLOCK_MAX);
            }
        }
    }
}
