//! Le brouillon d'un échange côté Discord : ouvert du Centre (ouvert à tous), d'une fiche (ce Pokémon
//! donné), d'un clic droit › Échanger (vers ce membre) ou d'une contre-offre ; ses boutons, menus et
//! fenêtres (`pk:td…`) réécrivent le même message privé.

use pcr_app::{
    error::UseCaseError,
    pokemon::trades::draft::{self as cases, Proposed, View},
};
use pcr_core::pokemon::trades::draft::{self as rules, Button, Choice, Kind, Which, parse_amount};
use twilight_model::application::interaction::{
    message_component::MessageComponentInteractionData, modal::ModalInteractionData,
};

use super::screens::{self, AMOUNT, AUTO, QUANTITY, QUERY};
use crate::{
    Ctx,
    interactions::{EXPIRED, Edit, Reply},
    ui,
};

fn failed(error: &impl std::fmt::Debug) -> Edit {
    tracing::error!(?error, "a trade draft failed");
    Edit::Notice(pcr_core::pokemon::trades::READ_FAILED.to_owned())
}

/// Un écran de brouillon, ou le refus qui le remplace (brouillon fermé, pas à lui).
fn shown(result: Result<View, UseCaseError>) -> Edit {
    match result {
        Ok(view) => Edit::Panel(screens::draft(&view)),
        Err(UseCaseError::Refused(refusal)) => Edit::Text(refusal.text().to_owned()),
        Err(UseCaseError::Db(error)) => failed(&error),
    }
}

/// L'écran du brouillon avec un avis, sans rien changer.
async fn noted(ctx: &Ctx, user: i64, draft: i64, note: &str) -> Edit {
    shown(cases::show(&ctx.app, user, draft).await.map(|view| View {
        note: Some(note.to_owned()),
        ..view
    }))
}

/// Ouvre un brouillon, en privé : vers `to` (personne : ouvert à tous).
pub(crate) fn open(ctx: &Ctx, user: i64, to: Option<i64>, channel: Option<i64>) -> Reply {
    let ctx = ctx.clone();
    Reply::later(true, async move {
        Ok(shown(cases::open(&ctx.app, user, to, channel, None).await))
    })
}

/// Fiche › Échanger : un brouillon ouvert à tous qui donne ce Pokémon.
fn giving(ctx: &Ctx, user: i64, pokemon: i64, channel: Option<i64>) -> Reply {
    let ctx = ctx.clone();
    Reply::later(true, async move {
        Ok(shown(
            cases::open_giving(&ctx.app, user, pokemon, channel).await,
        ))
    })
}

/// « Contre-offre » ou « Faire une proposition » : le brouillon de la contre-offre, en privé.
pub(crate) fn counter(ctx: &Ctx, user: i64, trade: i64, channel: Option<i64>) -> Reply {
    let ctx = ctx.clone();
    Reply::later(true, async move {
        Ok(shown(
            cases::open_counter(&ctx.app, user, trade, channel).await,
        ))
    })
}

/// Un bouton ou un menu du brouillon, ou fiche › Échanger ; `channel` : où l'offre sera publiée.
pub(crate) fn component(
    ctx: &Ctx,
    user: i64,
    button: Button,
    data: &MessageComponentInteractionData,
    channel: Option<i64>,
) -> Reply {
    if let Button::FromPokemon { pokemon } = button {
        return giving(ctx, user, pokemon, channel);
    }
    let value = data.values.first().cloned().unwrap_or_default();
    // Les fenêtres s'ouvrent tout de suite : une modale ne se diffère pas.
    if let Button::Kind { draft, which } = button {
        match Kind::from_code(&value) {
            Some(Kind::Points) => return screens::points_form(draft, which),
            Some(kind @ (Kind::Pokemon | Kind::Item)) => {
                return screens::find_form(draft, which, kind);
            }
            _ => {}
        }
    }
    let bot = data
        .resolved
        .as_ref()
        .is_some_and(|resolved| resolved.users.values().any(|user| user.bot));
    let ctx = ctx.clone();
    Reply::later_update(async move {
        Ok(match button {
            Button::Side { draft, which } => match cases::show(&ctx.app, user, draft).await {
                Ok(view) => Edit::Panel(screens::kinds(draft, which, view.draft.to, None)),
                Err(error) => shown(Err(error)),
            },
            Button::Back { draft } => shown(cases::show(&ctx.app, user, draft).await),
            Button::Go { draft } => propose(&ctx, user, draft).await,
            Button::Cancel { draft } => match cases::cancel(&ctx.app, user, draft).await {
                Ok(()) => Edit::Text(rules::CANCELLED.to_owned()),
                Err(error) => shown(Err(error)),
            },
            Button::Kind { draft, which } => {
                let choice = match Kind::from_code(&value) {
                    Some(Kind::Nothing) => Choice::Points(0),
                    Some(Kind::Open) => Choice::Open,
                    _ => return Ok(noted(&ctx, user, draft, rules::BAD_CHOICE).await),
                };
                shown(cases::choose(&ctx.app, user, draft, which, choice).await)
            }
            Button::Pick {
                draft,
                which,
                kind,
                quantity,
            } => picked(&ctx, user, (draft, which, kind, quantity), &value).await,
            Button::Individual { draft } => individual(&ctx, user, draft, &value).await,
            Button::Target { draft } => {
                if bot {
                    return Ok(noted(&ctx, user, draft, rules::BOT).await);
                }
                let to = value.parse::<i64>().ok();
                shown(cases::retarget(&ctx.app, user, draft, to).await)
            }
            Button::PointsForm { .. } | Button::FindForm { .. } | Button::FromPokemon { .. } => {
                Edit::Notice(EXPIRED.to_owned())
            }
        })
    })
}

async fn propose(ctx: &Ctx, user: i64, draft: i64) -> Edit {
    match cases::propose(&ctx.app, user, draft).await {
        Ok(Proposed::Sent {
            to: Some(to),
            counter,
        }) => Edit::Text(rules::sent(to, counter)),
        Ok(Proposed::Sent { to: None, .. }) => Edit::Text(rules::PUBLISHED_ANYONE.to_owned()),
        Ok(Proposed::Refused(view)) => Edit::Panel(screens::draft(&view)),
        Ok(Proposed::CounterGone) => Edit::Text(rules::COUNTER_GONE.to_owned()),
        Err(error) => shown(Err(error)),
    }
}

/// Une espèce ou un objet choisi dans les résultats. Une espèce qu'on donne mène au choix de
/// l'individu, « le moins précieux » retenu en attendant.
async fn picked(
    ctx: &Ctx,
    user: i64,
    (draft, which, kind, quantity): (i64, Which, Kind, i64),
    value: &str,
) -> Edit {
    let choice = match kind {
        Kind::Item if !value.is_empty() => Choice::Item {
            key: value.to_owned(),
            quantity: quantity.max(1),
        },
        Kind::Pokemon => match value.parse() {
            Ok(species) => Choice::Pokemon {
                species,
                individual: None,
            },
            Err(_) => return noted(ctx, user, draft, rules::BAD_CHOICE).await,
        },
        _ => return noted(ctx, user, draft, rules::BAD_CHOICE).await,
    };
    let giving = kind == Kind::Pokemon && which == Which::Give;
    match cases::choose(&ctx.app, user, draft, which, choice).await {
        Ok(view) if giving && view.note.is_none() => {
            match cases::individuals(&ctx.app, user, draft).await {
                Ok(creatures) => Edit::Panel(screens::individuals(draft, &creatures)),
                Err(error) => shown(Err(error)),
            }
        }
        chosen => shown(chosen),
    }
}

/// L'individu qu'on donne, ou « le moins précieux » (le défaut).
async fn individual(ctx: &Ctx, user: i64, draft: i64, value: &str) -> Edit {
    let view = match cases::show(&ctx.app, user, draft).await {
        Ok(view) => view,
        Err(error) => return shown(Err(error)),
    };
    let Some(Choice::Pokemon { species, .. }) = view.draft.give else {
        return Edit::Panel(screens::draft(&view));
    };
    let individual = if value == AUTO {
        None
    } else {
        match value.parse() {
            Ok(id) => Some(id),
            Err(_) => return noted(ctx, user, draft, rules::BAD_CHOICE).await,
        }
    };
    let choice = Choice::Pokemon {
        species,
        individual,
    };
    shown(cases::choose(&ctx.app, user, draft, Which::Give, choice).await)
}

/// Une fenêtre du brouillon envoyée : un montant, ou une recherche.
pub(crate) fn modal(ctx: &Ctx, user: i64, button: Button, data: &ModalInteractionData) -> Reply {
    let field = |id| ui::modal_field(&data.components, id).trim().to_owned();
    let (amount, query, quantity) = (field(AMOUNT), field(QUERY), field(QUANTITY));
    let ctx = ctx.clone();
    Reply::later_update(async move {
        Ok(match button {
            Button::PointsForm { draft, which } => match parse_amount(&amount) {
                Some(amount) => {
                    shown(cases::choose(&ctx.app, user, draft, which, Choice::Points(amount)).await)
                }
                None => noted(&ctx, user, draft, rules::BAD_AMOUNT).await,
            },
            Button::FindForm { draft, which, kind } => {
                find(&ctx, user, (draft, which, kind), &query, &quantity).await
            }
            _ => Edit::Text(EXPIRED.to_owned()),
        })
    })
}

async fn find(
    ctx: &Ctx,
    user: i64,
    (draft, which, kind): (i64, Which, Kind),
    query: &str,
    quantity: &str,
) -> Edit {
    let to = match cases::show(&ctx.app, user, draft).await {
        Ok(view) => view.draft.to,
        Err(error) => return shown(Err(error)),
    };
    let again = |note: &str| Edit::Panel(screens::kinds(draft, which, to, Some(note)));
    if kind == Kind::Pokemon {
        return match cases::find_species(&ctx.app, user, draft, which, query).await {
            Ok(found) if found.is_empty() => again(&rules::no_species(query)),
            Ok(found) => Edit::Panel(screens::results(draft, which, kind, 0, &found)),
            Err(error) => shown(Err(error)),
        };
    }
    let count = if quantity.is_empty() {
        Some(1)
    } else {
        pcr_core::bets::whole_number(quantity).filter(|count| *count >= 1)
    };
    let Some(count) = count else {
        return again(rules::BAD_QUANTITY);
    };
    match cases::find_items(&ctx.app, user, draft, which, query, count).await {
        Ok(found) if found.is_empty() => again(rules::NO_ITEM),
        Ok(found) => Edit::Panel(screens::results(draft, which, kind, count, &found)),
        Err(error) => shown(Err(error)),
    }
}
