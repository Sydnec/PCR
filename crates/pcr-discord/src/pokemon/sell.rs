//! La revente (`/pk revendre` en v1) : un Pokémon depuis sa fiche, après une confirmation (un bouton
//! se clique plus vite qu'une commande ne se tape), et un objet depuis le Sac (menu, puis la quantité
//! dans une modale). La réponse de la v1 part à la suite de la boîte ou du sac redessinés ; un refus
//! laisse le panneau en place.

use pcr_app::{
    error::UseCaseError,
    pokemon::{
        bag::Bag,
        pc::{self as boxes},
        sell as cases,
    },
};
use pcr_core::{
    bets::whole_number,
    format,
    pokemon::{
        pc::{self as pc_rules, Button as Pc},
        sell::{self as rules, Button},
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

use super::{bag, pc};
use crate::{
    Ctx,
    interactions::{Edit, Reply},
    ui,
};

/// Le champ de la quantité dans la modale d'un objet.
pub(super) const QUANTITY_FIELD: &str = "quantite";
/// Ce qu'une option de menu affiche au plus (limite Discord).
const OPTION_LABEL: usize = 100;
const GOLD: u32 = 0xf1_c4_0f;

/// Le bouton de la fiche : le prix d'un Pokémon qui se revend, ou rien (shiny, légendaire,
/// verrouillé).
pub(super) fn sheet_button(
    price: u32,
    pokemon: i64,
    from: pc::individual::From,
) -> Option<twilight_model::channel::message::component::Button> {
    (price > 0).then(|| {
        ButtonBuilder::new(ButtonStyle::Secondary)
            .custom_id(
                Button::Ask {
                    pokemon,
                    species: from.species,
                    page: from.page,
                }
                .encode(),
            )
            .label(format!(
                "💰 Revendre ({} pts)",
                format::number(i64::from(price))
            ))
            .build()
    })
}

/// Un bouton ou un menu `pk:sell…` ; `values` : le choix d'un menu.
pub(crate) fn component(ctx: &Ctx, user: i64, button: Button<'_>, values: &[String]) -> Reply {
    let from = |species, page| pc::individual::From { species, page };
    match button {
        Button::Ask {
            pokemon,
            species,
            page,
        } => ask(ctx, user, pokemon, from(species, page)),
        Button::Confirm {
            pokemon,
            species,
            page,
        } => confirm(ctx, user, pokemon, from(species, page)),
        Button::Item { .. } => match values.first() {
            Some(key) => item_form(key),
            None => ui::ephemeral_text(super::EXPIRED).into(),
        },
        Button::ItemForm { .. } => ui::ephemeral_text(super::EXPIRED).into(),
    }
}

/// La confirmation, à la place de la fiche : ce qu'il rapporte, et qu'il ne reviendra pas.
pub(crate) fn ask(ctx: &Ctx, user: i64, pokemon: i64, from: pc::individual::From) -> Reply {
    let ctx = ctx.clone();
    Reply::later_update(async move {
        // Les refus de la vente se disent avant la confirmation : rien ne sert d'y passer pour
        // apprendre qu'il est le dernier de son espèce.
        let price = match cases::quote(&ctx.app, user, pokemon).await {
            Ok(price) => price,
            Err(error) => return Ok(notice(error)),
        };
        let found = match boxes::individual(&ctx.app, user, pokemon).await {
            Ok(found) => found,
            Err(error) => return Ok(notice(error)),
        };
        let label = pc_rules::label(found.id, &pc::name_of(&found));
        let text = format!(
            "### 💰 Revendre **{label}** ?\nIl te rapporte **{}** points et quitte ta boîte pour \
             de bon.",
            format::number(price)
        );
        let row = ActionRowBuilder::new()
            .component(
                ButtonBuilder::new(ButtonStyle::Danger)
                    .custom_id(
                        Button::Confirm {
                            pokemon,
                            species: from.species,
                            page: from.page,
                        }
                        .encode(),
                    )
                    .label("✅ Revendre")
                    .build(),
            )
            .component(
                ButtonBuilder::new(ButtonStyle::Secondary)
                    .custom_id(
                        Pc::Individual {
                            user,
                            pokemon,
                            species: from.species,
                            page: from.page,
                        }
                        .encode(),
                    )
                    .label("◀ Annuler")
                    .build(),
            )
            .build();
        Ok(Edit::Panel(vec![
            ContainerBuilder::new()
                .accent_color(Some(GOLD))
                .component(TextDisplayBuilder::new(text).build())
                .component(row)
                .build()
                .into(),
        ]))
    })
}

/// La vente confirmée : la page de la boîte d'où vient la fiche, puis la réponse de la v1.
pub(crate) fn confirm(ctx: &Ctx, user: i64, pokemon: i64, from: pc::individual::From) -> Reply {
    let ctx = ctx.clone();
    Reply::later_update(async move {
        let sold = match cases::individual(&ctx.app, user, pokemon).await {
            Ok(sold) => sold,
            Err(error) => return Ok(notice(error)),
        };
        let said = rules::sold(&sold.what, sold.points);
        let species = pc_rules::filter_species(from.species);
        Ok(followed(
            pc::page_of(&ctx, user, user, species, from.page).await,
            said,
        ))
    })
}

/// Le menu du sac : les objets qui se revendent, avec leur nombre et leur prix ; `None` s'il n'y en a
/// aucun.
pub(super) fn item_menu(bag: &Bag, user: i64) -> Option<Component> {
    let options: Vec<_> = bag
        .items
        .iter()
        .filter_map(|item| {
            let known = item.known.as_ref().filter(|known| known.sell_value > 0)?;
            let label = format!(
                "{} ×{} — {} pts pièce",
                known.label,
                format::number(item.count),
                format::number(i64::from(known.sell_value))
            );
            let mut option = SelectMenuOptionBuilder::new(
                label.chars().take(OPTION_LABEL).collect::<String>(),
                item.key.clone(),
            );
            if let Some(emoji) = ui::emoji(&known.emoji) {
                option = option.emoji(emoji);
            }
            Some(option.build())
        })
        .collect();
    if options.is_empty() {
        return None;
    }
    let mut menu = SelectMenuBuilder::new(Button::Item { user }.encode(), SelectMenuType::Text)
        .placeholder("💰 Revendre un objet");
    for option in options {
        menu = menu.option(option);
    }
    Some(
        ActionRowBuilder::new()
            .component(menu.build())
            .build()
            .into(),
    )
}

/// La modale de la quantité d'un objet choisi dans le menu.
pub(crate) fn item_form(key: &str) -> Reply {
    ui::modal(
        Button::ItemForm { key }.encode(),
        "Revendre un objet",
        vec![ui::text_field(
            QUANTITY_FIELD,
            "Combien en revendre ?",
            None,
            Some("1".to_owned()),
            true,
            None,
        )],
    )
}

/// La quantité envoyée : le sac redessiné, puis la réponse de la v1.
pub(crate) fn item_sold(ctx: &Ctx, user: i64, key: String, typed: &str) -> Reply {
    let ctx = ctx.clone();
    // Une saisie qui n'est pas un entier vaut zéro : le refus dit qu'il en faut au moins un.
    let quantity = whole_number(typed).unwrap_or(0);
    Reply::later_update(async move {
        let sold = match cases::item(&ctx.app, user, &key, quantity).await {
            Ok(sold) => sold,
            Err(error) => return Ok(notice(error)),
        };
        let said = rules::sold(&sold.what, sold.points);
        Ok(followed(bag::edit(&ctx, user, user).await, said))
    })
}

/// Le panneau redessiné, suivi de ce que dit la vente. Une relecture ratée laisse l'ancien panneau
/// et dit la vente quand même : elle a eu lieu.
pub(super) fn followed(edit: Edit, said: String) -> Edit {
    match edit {
        Edit::Panel(panel) => Edit::Panels(vec![
            panel,
            vec![TextDisplayBuilder::new(said).build().into()],
        ]),
        _ => Edit::Notice(said),
    }
}

/// Un refus ou une panne laisse le panneau en place, et se dit à sa suite.
pub(super) fn notice(error: UseCaseError) -> Edit {
    match error {
        UseCaseError::Refused(refusal) => Edit::Notice(refusal.text().to_owned()),
        UseCaseError::Db(error) => {
            tracing::error!(?error, "a sale failed");
            Edit::Notice(rules::FAILED.to_owned())
        }
    }
}
