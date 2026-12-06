//! Aides de réponse. Les panneaux utilisent les composants v2 de Discord (conteneurs, sections,
//! vignettes), et naviguer dans un panneau édite le même message éphémère au lieu d'en poster un autre.

use twilight_model::{
    application::{command::CommandOptionChoice, interaction::modal::ModalInteractionComponent},
    channel::message::{
        Component, EmojiReactionType, MessageFlags,
        component::{Button, TextInput, TextInputStyle},
    },
    http::interaction::InteractionResponse,
    id::Id,
    user::User,
};
use twilight_util::builder::{
    interaction_response::{
        AutocompleteBuilder, ChannelMessageBuilder, ModalBuilder, UpdateMessageBuilder,
    },
    message::{ActionRowBuilder, LabelBuilder},
};

use crate::{bets::render::clip, interactions::Reply};

/// Le titre d'une modale, au plus (limite Discord).
const MODAL_TITLE: usize = 45;

/// Un nouveau panneau personnel, visible du seul utilisateur qui a cliqué ou tapé.
pub fn ephemeral_panel(components: Vec<Component>) -> InteractionResponse {
    ChannelMessageBuilder::new()
        .components(components)
        .flags(MessageFlags::EPHEMERAL | MessageFlags::IS_COMPONENTS_V2)
        .build()
}

/// Remplace le panneau auquel appartient le composant cliqué.
pub fn update_panel(components: Vec<Component>) -> InteractionResponse {
    UpdateMessageBuilder::new().components(components).build()
}

/// Une simple réponse texte éphémère (refus, erreurs).
pub fn ephemeral_text(text: impl Into<String>) -> InteractionResponse {
    ChannelMessageBuilder::new()
        .content(text)
        .flags(MessageFlags::EPHEMERAL)
        .build()
}

/// Une modale : son titre est rogné à ce que Discord accepte.
pub fn modal(custom_id: String, title: &str, fields: Vec<Component>) -> Reply {
    ModalBuilder::new(custom_id, clip(title, MODAL_TITLE), fields)
        .build()
        .into()
}

/// Un champ de saisie d'une ligne, sous son libellé.
pub fn text_field(
    custom_id: &str,
    label: &str,
    placeholder: Option<String>,
    value: Option<String>,
    required: bool,
    max_length: Option<u16>,
) -> Component {
    // `label` du champ est déprécié : c'est le composant `Label` qui le porte désormais.
    #[allow(deprecated)]
    let input = TextInput {
        custom_id: custom_id.to_owned(),
        id: None,
        label: None,
        max_length,
        min_length: None,
        placeholder,
        required: Some(required),
        style: TextInputStyle::Short,
        value,
    };
    LabelBuilder::new(label, Component::TextInput(input))
        .build()
        .into()
}

/// La valeur saisie dans le champ `custom_id` d'une modale (vide s'il manque) : dans un `Label`
/// (modales actuelles) ou une rangée (celles de la v1).
pub fn modal_field(components: &[ModalInteractionComponent], custom_id: &str) -> String {
    for component in components {
        let found = match component {
            ModalInteractionComponent::TextInput(input) if input.custom_id == custom_id => {
                Some(input.value.clone())
            }
            ModalInteractionComponent::Label(label) => Some(modal_field(
                std::slice::from_ref(&label.component),
                custom_id,
            ))
            .filter(|value| !value.is_empty()),
            ModalInteractionComponent::ActionRow(row) => {
                Some(modal_field(&row.components, custom_id)).filter(|value| !value.is_empty())
            }
            _ => None,
        };
        if let Some(value) = found {
            return value;
        }
    }
    String::new()
}

/// Les propositions d'une autocomplétion.
pub fn autocomplete(choices: Vec<CommandOptionChoice>) -> InteractionResponse {
    AutocompleteBuilder::new(choices).build()
}

/// Le nom d'affichage d'un utilisateur Discord (son nom global, à défaut son identifiant de compte),
/// comme `User.displayName` en v1.
pub fn display_name(user: &User) -> &str {
    user.global_name.as_deref().unwrap_or(&user.name)
}

/// L'avatar d'un utilisateur, ou l'avatar par défaut que Discord lui attribue.
pub fn avatar_url(user: &User) -> String {
    if let Some(hash) = user.avatar {
        let extension = if hash.is_animated() { "gif" } else { "png" };
        return format!(
            "https://cdn.discordapp.com/avatars/{}/{hash}.{extension}",
            user.id
        );
    }
    // Les anciens comptes à discriminant gardent leur règle, les nouveaux dérivent de l'id.
    let index = if user.discriminator == 0 {
        (user.id.get() >> 22) % 6
    } else {
        u64::from(user.discriminator % 5)
    };
    format!("https://cdn.discordapp.com/embed/avatars/{index}.png")
}

/// Les mentions d'un texte écrit par un membre et relayé par le bot (sondages, pile ou face) : ses
/// mentions de membres et de rôles appellent, comme en v1, jamais `@everyone` ni `@here`.
pub fn relayed() -> twilight_model::channel::message::AllowedMentions {
    use twilight_model::channel::message::{AllowedMentions, MentionType};
    AllowedMentions {
        parse: vec![MentionType::Users, MentionType::Roles],
        ..AllowedMentions::default()
    }
}

/// Des boutons en rangées de cinq, le plus que Discord en accepte par rangée ; aucune rangée vide, que
/// Discord refuserait aussi (une config qui ne laisse rien à proposer).
pub fn rows(buttons: impl IntoIterator<Item = Button>) -> Vec<Component> {
    let buttons: Vec<Button> = buttons.into_iter().collect();
    buttons
        .chunks(5)
        .map(|chunk| {
            chunk
                .iter()
                .cloned()
                .fold(ActionRowBuilder::new(), ActionRowBuilder::component)
                .build()
                .into()
        })
        .collect()
}

/// Un emoji de la config (`<:pokeball:155…>`, `<a:nom:id>` ou un emoji Unicode) tel qu'un bouton le
/// porte ; `None` s'il est vide ou illisible : le bouton part alors sans icône plutôt que refusé.
pub fn emoji(text: &str) -> Option<EmojiReactionType> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let Some(inner) = text.strip_prefix('<').and_then(|t| t.strip_suffix('>')) else {
        return Some(EmojiReactionType::Unicode {
            name: text.to_owned(),
        });
    };
    let (animated, rest) = match inner.strip_prefix("a:") {
        Some(rest) => (true, rest),
        None => (false, inner.strip_prefix(':')?),
    };
    let (name, id) = rest.rsplit_once(':')?;
    Some(EmojiReactionType::Custom {
        animated,
        id: Id::new_checked(id.parse().ok()?)?,
        name: Some(name.to_owned()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_emoji_become_button_emoji() {
        assert_eq!(
            emoji("<:pokeball:1551325915160514690>"),
            Some(EmojiReactionType::Custom {
                animated: false,
                id: Id::new(1_551_325_915_160_514_690),
                name: Some("pokeball".to_owned()),
            })
        );
        assert!(matches!(
            emoji("<a:dance:12>"),
            Some(EmojiReactionType::Custom { animated: true, .. })
        ));
        assert_eq!(
            emoji("🎣"),
            Some(EmojiReactionType::Unicode {
                name: "🎣".to_owned()
            })
        );
        assert_eq!(emoji(""), None);
        assert_eq!(emoji("<:cassé:0>"), None);
    }
}
