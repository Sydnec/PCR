//! Les écrans du brouillon (`trade-draft.js` en v1) : le brouillon et ses deux côtés, le menu des
//! sortes, les résultats d'une recherche, les individus qu'on donne, et les fenêtres de saisie.
//! Rien n'y décide : les côtés se contrôlent dans `pcr-app`.

use std::fmt::Write as _;

use pcr_app::pokemon::trades::draft::{Found, View};
use pcr_core::pokemon::trades::{
    Creature,
    draft::{self as rules, Button, Kind, Which},
    pick_option,
};
use twilight_model::{
    channel::message::{
        Component,
        component::{Button as DiscordButton, ButtonStyle, SelectDefaultValue, SelectMenuType},
    },
    id::Id,
};
use twilight_util::builder::message::{
    ActionRowBuilder, ButtonBuilder, ContainerBuilder, SelectMenuBuilder, SelectMenuOptionBuilder,
    TextDisplayBuilder,
};

use crate::{interactions::Reply, ui};

/// La couleur de la v1.
const COLOR: u32 = 0x58_65_f2;
/// Un menu Discord n'a pas plus de vingt-cinq options.
pub(super) const MENU: usize = 25;
pub(super) const AMOUNT: &str = "amount";
pub(super) const QUERY: &str = "query";
pub(super) const QUANTITY: &str = "quantity";

fn button(id: String, label: &str, style: ButtonStyle, disabled: bool) -> DiscordButton {
    ButtonBuilder::new(style)
        .custom_id(id)
        .label(label)
        .disabled(disabled)
        .build()
}

fn row(buttons: impl IntoIterator<Item = DiscordButton>) -> Component {
    buttons
        .into_iter()
        .fold(ActionRowBuilder::new(), ActionRowBuilder::component)
        .build()
        .into()
}

fn panel(text: String, rows: Vec<Component>) -> Vec<Component> {
    let mut container = ContainerBuilder::new()
        .accent_color(Some(COLOR))
        .component(TextDisplayBuilder::new(text).build());
    for row in rows {
        container = container.component(row);
    }
    vec![container.build().into()]
}

/// L'écran du brouillon : les deux côtés, le destinataire (sauf une contre-offre : il est l'auteur
/// de l'offre), et de quoi remplir, proposer ou annuler.
pub(super) fn draft(view: &View) -> Vec<Component> {
    let draft = &view.draft;
    let title = if draft.counter_of.is_some() {
        rules::COUNTER_TITLE
    } else {
        rules::DRAFT_TITLE
    };
    let mut text = view
        .note
        .as_ref()
        .map(|note| format!("{note}\n\n"))
        .unwrap_or_default();
    let _ = write!(
        text,
        "### {title}\n{}\n\n**{}**\n{}\n\n**{}**\n{}",
        rules::intro(draft.to, draft.counter_of, view.original_open),
        rules::GIVE_LABEL,
        view.give,
        rules::GET_LABEL,
        view.get
    );
    let mut rows = Vec::new();
    if draft.counter_of.is_none() {
        let target = Button::Target { draft: draft.id }.encode();
        let mut menu = SelectMenuBuilder::new(target, SelectMenuType::User)
            .placeholder(rules::TARGET_PLACEHOLDER)
            .min_values(0)
            .max_values(1);
        if let Some(to) = draft
            .to
            .and_then(|to| u64::try_from(to).ok())
            .and_then(Id::new_checked)
        {
            menu = menu.default_values(vec![SelectDefaultValue::User(to)]);
        }
        rows.push(
            ActionRowBuilder::new()
                .component(menu.build())
                .build()
                .into(),
        );
    }
    let id = draft.id;
    let ready = draft.give.is_some() && draft.get.is_some();
    rows.push(row([
        button(
            Button::Side {
                draft: id,
                which: Which::Give,
            }
            .encode(),
            rules::GIVE_BUTTON,
            ButtonStyle::Secondary,
            false,
        ),
        button(
            Button::Side {
                draft: id,
                which: Which::Get,
            }
            .encode(),
            rules::GET_BUTTON,
            ButtonStyle::Secondary,
            false,
        ),
        button(
            Button::Go { draft: id }.encode(),
            rules::GO_BUTTON,
            ButtonStyle::Success,
            !ready,
        ),
        button(
            Button::Cancel { draft: id }.encode(),
            rules::CANCEL_BUTTON,
            ButtonStyle::Danger,
            false,
        ),
    ]));
    panel(text, rows)
}

fn back(draft: i64) -> DiscordButton {
    button(
        Button::Back { draft }.encode(),
        rules::BACK_BUTTON,
        ButtonStyle::Secondary,
        false,
    )
}

/// Le menu des sortes de contenu d'un côté.
pub(super) fn kinds(
    draft: i64,
    which: Which,
    to: Option<i64>,
    note: Option<&str>,
) -> Vec<Component> {
    let question = rules::kind_question(which, to);
    let text = note.map_or_else(|| question.clone(), |note| format!("{note}\n{question}"));
    let mut menu =
        SelectMenuBuilder::new(Button::Kind { draft, which }.encode(), SelectMenuType::Text)
            .placeholder(rules::KIND_PLACEHOLDER);
    for kind in Kind::offered(which) {
        menu = menu
            .option(SelectMenuOptionBuilder::new(rules::kind_label(*kind), kind.code()).build());
    }
    panel(
        text,
        vec![
            ActionRowBuilder::new()
                .component(menu.build())
                .build()
                .into(),
            row([back(draft)]),
        ],
    )
}

/// Les résultats d'une recherche, en menu : vingt-cinq au plus, le reste se trouve en affinant.
pub(super) fn results(
    draft: i64,
    which: Which,
    kind: Kind,
    quantity: i64,
    found: &[Found],
) -> Vec<Component> {
    let shown = &found[..found.len().min(MENU)];
    let mut text = String::new();
    if found.len() > shown.len() {
        text.push_str(&rules::too_many(found.len(), shown.len()));
        text.push('\n');
    }
    text.push_str(rules::PICK_PROMPT);
    let id = Button::Pick {
        draft,
        which,
        kind,
        quantity,
    };
    let mut menu = SelectMenuBuilder::new(id.encode(), SelectMenuType::Text)
        .placeholder(rules::pick_placeholder(kind));
    for entry in shown {
        let label: String = entry.label.chars().take(100).collect();
        menu = menu.option(SelectMenuOptionBuilder::new(label, entry.value.clone()).build());
    }
    let again = button(
        Button::Side { draft, which }.encode(),
        rules::SEARCH_AGAIN,
        ButtonStyle::Secondary,
        false,
    );
    panel(
        text,
        vec![
            ActionRowBuilder::new()
                .component(menu.build())
                .build()
                .into(),
            row([again, back(draft)]),
        ],
    )
}

/// La valeur « le moins précieux » du menu des individus.
pub(super) const AUTO: &str = "auto";

/// Le menu des individus de l'espèce qu'on donne : jamais le dernier ni un verrouillé.
pub(super) fn individuals(draft: i64, creatures: &[Creature]) -> Vec<Component> {
    let mut menu =
        SelectMenuBuilder::new(Button::Individual { draft }.encode(), SelectMenuType::Text)
            .placeholder(rules::INDIVIDUAL_PLACEHOLDER)
            .option(SelectMenuOptionBuilder::new(rules::INDIVIDUAL_DEFAULT, AUTO).build());
    for creature in creatures.iter().take(MENU - 1) {
        let Some(id) = creature.pokemon else {
            continue;
        };
        let label: String = pick_option(creature).chars().take(100).collect();
        menu = menu.option(SelectMenuOptionBuilder::new(label, id.to_string()).build());
    }
    panel(
        rules::INDIVIDUAL_PROMPT.to_owned(),
        vec![
            ActionRowBuilder::new()
                .component(menu.build())
                .build()
                .into(),
            row([back(draft)]),
        ],
    )
}

/// La fenêtre du montant.
pub(super) fn points_form(draft: i64, which: Which) -> Reply {
    ui::modal(
        Button::PointsForm { draft, which }.encode(),
        rules::POINTS_TITLE,
        vec![ui::text_field(
            AMOUNT,
            rules::POINTS_FIELD,
            Some(rules::POINTS_EXAMPLE.to_owned()),
            None,
            true,
            None,
        )],
    )
}

/// La fenêtre de recherche d'une espèce, ou d'un objet et de sa quantité.
pub(super) fn find_form(draft: i64, which: Which, kind: Kind) -> Reply {
    let mut fields = vec![ui::text_field(
        QUERY,
        rules::find_field(kind),
        None,
        None,
        false,
        None,
    )];
    if kind == Kind::Item {
        fields.push(ui::text_field(
            QUANTITY,
            rules::QUANTITY_FIELD,
            Some("1".to_owned()),
            None,
            false,
            None,
        ));
    }
    ui::modal(
        Button::FindForm { draft, which, kind }.encode(),
        rules::find_title(kind),
        fields,
    )
}
