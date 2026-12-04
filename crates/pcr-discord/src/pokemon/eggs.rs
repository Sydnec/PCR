//! Les œufs (`/pk oeuf` en v1) : l'œuf en cours depuis Mon aventure (`pk:egg`), et la ponte depuis la
//! fiche d'un parent (`pk:lay`) : un menu des partenaires fertiles compatibles de sa boîte (`pk:layp`),
//! dont le choix pond tout de suite. L'éclosion s'annonce dans le salon des apparitions, côté
//! `pcr_app::pokemon::eggs`.

use pcr_app::{
    error::UseCaseError,
    pokemon::eggs::{self as cases, EggView},
};
use pcr_core::{
    config::GameConfig,
    pokemon::{
        eggs::{self as rules, Button, Choice, EggText},
        pc::{self, Button as Pc},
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

use super::{adventure, pc::individual::From};
use crate::{
    Ctx,
    interactions::{Edit, Reply},
};

/// La couleur des œufs.
const CREAM: u32 = 0xf5_e6_c8;
/// Le plus d'options qu'un menu Discord accepte.
const MENU_OPTIONS: usize = 25;

/// Un bouton ou le menu des œufs, pour celui qui clique (son œuf, ses parents).
pub(crate) fn component(ctx: &Ctx, user: i64, button: Button, values: &[String]) -> Reply {
    let ctx = ctx.clone();
    match button {
        Button::View => Reply::later_update(async move { Ok(view(&ctx, user).await) }),
        Button::Lay {
            pokemon,
            filter,
            page,
        } => {
            let from = From {
                species: filter,
                page,
            };
            Reply::later_update(async move { Ok(partners(&ctx, user, pokemon, from).await) })
        }
        Button::Partner {
            pokemon,
            filter: _,
            page: _,
        } => {
            // Une valeur illisible vient d'un menu périmé : aucun groupe ne lui correspond.
            let choice = values.first().and_then(|value| Choice::parse(value));
            Reply::later_update(async move {
                Ok(match choice {
                    Some(choice) => lay(&ctx, user, pokemon, choice).await,
                    None => Edit::Notice(rules::NO_PARTNER.to_owned()),
                })
            })
        }
    }
}

async fn view(ctx: &Ctx, user: i64) -> Edit {
    let config = ctx.app.game_config();
    let text = match cases::view(&ctx.app, user).await {
        Ok(Some(egg)) => egg_text(&config, &egg),
        Ok(None) => rules::NONE.to_owned(),
        Err(error) => {
            tracing::error!(?error, "reading an egg failed");
            return Edit::Notice(rules::READ_FAILED.to_owned());
        }
    };
    Edit::Panel(vec![panel(text, adventure::back(user))])
}

async fn partners(ctx: &Ctx, user: i64, pokemon: i64, from: From) -> Edit {
    let found = match cases::partners(&ctx.app, user, pokemon).await {
        Ok(found) => found,
        Err(error) => return notice(error),
    };
    if found.partners.is_empty() {
        return Edit::Notice(rules::NO_PARTNER.to_owned());
    }
    let label = pc::label(found.first.id, found.species.name);
    let mut menu = SelectMenuBuilder::new(
        Button::Partner {
            pokemon,
            filter: from.species,
            page: from.page,
        }
        .encode(),
        SelectMenuType::Text,
    )
    .placeholder("Choisis le partenaire");
    for partner in found.partners.iter().take(MENU_OPTIONS) {
        let name = pcr_core::pokemon::display::display_name(
            partner.species,
            partner.choice.shiny,
            partner.choice.sex,
            None,
        );
        let text = rules::partner_option(&name, partner.count, partner.baby.map(|baby| baby.name));
        menu = menu.option(SelectMenuOptionBuilder::new(text, partner.choice.encode()).build());
    }
    let back = ButtonBuilder::new(ButtonStyle::Secondary)
        .custom_id(
            Pc::Individual {
                user,
                pokemon,
                species: from.species,
                page: from.page,
            }
            .encode(),
        )
        .label("◀ Fiche")
        .build();
    let container = ContainerBuilder::new()
        .accent_color(Some(CREAM))
        .component(TextDisplayBuilder::new(rules::partner_prompt(&label)).build())
        .component(ActionRowBuilder::new().component(menu.build()).build())
        .component(ActionRowBuilder::new().component(back).build());
    Edit::Panel(vec![container.build().into()])
}

async fn lay(ctx: &Ctx, user: i64, pokemon: i64, choice: Choice) -> Edit {
    match cases::lay(&ctx.app, user, pokemon, choice).await {
        Ok(egg) => {
            let config = ctx.app.game_config();
            Edit::Panels(vec![
                vec![panel(egg_text(&config, &egg), adventure::back(user))],
                vec![TextDisplayBuilder::new(rules::LAID).build().into()],
            ])
        }
        Err(UseCaseError::Db(error)) => {
            tracing::error!(?error, "laying an egg failed");
            Edit::Notice(rules::FAILED.to_owned())
        }
        Err(error) => notice(error),
    }
}

/// L'œuf affiché avec les mêmes facteurs que ceux de l'éclosion.
fn egg_text(config: &GameConfig, view: &EggView) -> String {
    let shiny_parents = u8::try_from(view.egg.shiny_parents).unwrap_or(u8::MAX);
    rules::egg(&EggText {
        baby: view.baby.name,
        father: view.father.name,
        mother: view.mother.name,
        hatch_at_ms: view.egg.hatch_at,
        messages_left: view.egg.hatch_messages - view.egg.messages,
        shiny_parents,
        parent_factor: rules::shiny_factor(&config.pokemon, shiny_parents),
        charm: view.charm,
    })
}

fn panel(text: String, back: twilight_model::channel::message::component::Button) -> Component {
    ContainerBuilder::new()
        .accent_color(Some(CREAM))
        .component(TextDisplayBuilder::new(text).build())
        .component(ActionRowBuilder::new().component(back).build())
        .build()
        .into()
}

fn notice(error: UseCaseError) -> Edit {
    match error {
        UseCaseError::Refused(refusal) => Edit::Notice(refusal.text().to_owned()),
        UseCaseError::Db(error) => {
            tracing::error!(?error, "reading egg parents failed");
            Edit::Notice(rules::READ_FAILED.to_owned())
        }
    }
}

/// Le bouton de la fiche qui ouvre le choix du partenaire.
pub(crate) fn lay_button(
    pokemon: i64,
    from: From,
) -> twilight_model::channel::message::component::Button {
    ButtonBuilder::new(ButtonStyle::Secondary)
        .custom_id(
            Button::Lay {
                pokemon,
                filter: from.species,
                page: from.page,
            }
            .encode(),
        )
        .label("🥚 Pondre")
        .build()
}

/// Le bouton de Mon aventure qui montre son œuf.
pub(crate) fn view_button() -> twilight_model::channel::message::component::Button {
    ButtonBuilder::new(ButtonStyle::Secondary)
        .custom_id(Button::View.encode())
        .label("🥚 Œuf")
        .build()
}
