//! L'évolution (`/pk evolution` en v1), depuis la fiche d'un Pokémon : l'écran de ce qu'elle coûte et
//! des façons de la payer, le choix de la forme, la confirmation d'un verrouillé, puis la fiche
//! redessinée sous sa nouvelle forme, suivie du message de la v1. L'écran remplace la fiche, avec un
//! retour ; un refus laisse le panneau en place et se dit à sa suite.

use std::sync::Arc;

use pcr_app::{
    App,
    error::UseCaseError,
    pokemon::{
        charms,
        evolution::{self as cases, Evolved, Outcome, Request},
        starter,
    },
};
use pcr_core::pokemon::{
    display::display_name,
    evolution::{self as rules, Button, Path, Spent, Target},
    items, shed,
};
use twilight_model::channel::message::component::ButtonStyle;
use twilight_util::builder::message::{
    ActionRowBuilder, ButtonBuilder, ContainerBuilder, TextDisplayBuilder,
};

use super::pc::individual::{self, From as Back};
use crate::{
    Ctx,
    interactions::{Edit, Reply},
};

mod screen;

/// Le violet des évolutions.
const PURPLE: u32 = 0x9b_59_b6;

/// Ce qu'un bouton de l'évolution désigne : l'individu, son espèce attendue, et la boîte d'où vient
/// sa fiche.
#[derive(Debug, Clone, Copy)]
struct Subject {
    pokemon: i64,
    species: u16,
    from: Back,
}

/// Un bouton `pk:evo…`.
pub(crate) fn component(ctx: &Ctx, user: i64, button: Button<'_>) -> Reply {
    let subject = |pokemon, species, filter, page| Subject {
        pokemon,
        species,
        from: Back {
            species: filter,
            page,
        },
    };
    match button {
        Button::Open {
            pokemon,
            species,
            filter,
            page,
        } => open(ctx, user, subject(pokemon, species, filter, page)),
        Button::Run {
            pokemon,
            species,
            filter,
            page,
            target,
            path,
            confirmed,
        } => run(
            ctx,
            user,
            subject(pokemon, species, filter, page),
            target,
            path,
            confirmed,
        ),
        Button::Cancel {
            pokemon,
            species,
            filter,
            page,
        } => cancel(ctx, user, subject(pokemon, species, filter, page)),
    }
}

/// L'écran de l'évolution, à la place de la fiche.
fn open(ctx: &Ctx, user: i64, subject: Subject) -> Reply {
    let ctx = ctx.clone();
    Reply::later_update(async move {
        Ok(match cases::view(&ctx.app, user, subject.pokemon).await {
            Ok(view) => {
                let config = ctx.app.game_config();
                Edit::Panel(vec![screen::panel(&config.pokemon, &view, subject)])
            }
            Err(error) => notice(error),
        })
    })
}

/// L'écran ouvert par `/evolution`, sur un panneau neuf : la fiche du retour est celle de la boîte
/// entière. Un refus prend la place du panneau.
pub(crate) async fn command_screen(ctx: &Ctx, user: i64, pokemon: i64) -> Edit {
    match cases::view(&ctx.app, user, pokemon).await {
        Ok(view) => {
            let subject = Subject {
                pokemon,
                species: view.species.id,
                from: Back {
                    species: 0,
                    page: 0,
                },
            };
            let config = ctx.app.game_config();
            Edit::Panel(vec![screen::panel(&config.pokemon, &view, subject)])
        }
        Err(error) => text(error),
    }
}

/// Un refus ou une panne, en réponse à une commande.
pub(crate) fn text(error: UseCaseError) -> Edit {
    match error {
        UseCaseError::Refused(refusal) => Edit::Text(refusal.text().to_owned()),
        UseCaseError::Db(error) => {
            tracing::error!(?error, "an evolution command failed");
            Edit::Text(rules::READ_FAILED.to_owned())
        }
    }
}

/// Un bouton de l'écran : le choix de la forme, ou l'évolution.
fn run(
    ctx: &Ctx,
    user: i64,
    subject: Subject,
    target: Target,
    path: Path<'_>,
    confirmed: bool,
) -> Reply {
    let ctx = ctx.clone();
    let path = OwnedPath::from(path);
    if target == Target::Choose {
        return Reply::later_update(async move {
            let config = ctx.app.game_config();
            let generation = pcr_app::pokemon::generation(&ctx.app);
            Ok(screen::choices(
                &config.pokemon,
                generation,
                subject,
                path.path(),
            ))
        });
    }
    Reply::later_update(async move {
        let path = path.path();
        let request = Request {
            pokemon: subject.pokemon,
            species: subject.species,
            target: match target {
                Target::Form(id) => Some(id),
                _ => None,
            },
            path,
            confirmed,
        };
        let outcome = cases::evolve(&ctx.app, user, request, &mut App::rng()).await;
        Ok(match outcome {
            Ok(Outcome::Evolved(evolved)) => done(&ctx, user, subject, evolved).await,
            Ok(Outcome::Locked(question)) => ask(subject, target, path, question),
            Err(error) => notice(error),
        })
    })
}

/// Le chemin d'un bouton, possédé le temps de la réponse différée.
enum OwnedPath {
    Plain,
    Item(String),
    Ditto,
}

impl From<Path<'_>> for OwnedPath {
    fn from(path: Path<'_>) -> Self {
        match path {
            Path::Plain => Self::Plain,
            Path::Item(key) => Self::Item(key.to_owned()),
            Path::Ditto => Self::Ditto,
        }
    }
}

impl OwnedPath {
    fn path(&self) -> Path<'_> {
        match self {
            Self::Plain => Path::Plain,
            Self::Item(key) => Path::Item(key),
            Self::Ditto => Path::Ditto,
        }
    }
}

/// La confirmation d'un verrouillé refusée : la fiche, telle quelle, et le mot de la v1.
fn cancel(ctx: &Ctx, user: i64, subject: Subject) -> Reply {
    let ctx = ctx.clone();
    Reply::later_update(async move {
        Ok(
            match individual::redraw(&ctx, user, subject.pokemon, subject.from).await {
                Some(sheet) => Edit::Panels(vec![
                    vec![sheet],
                    vec![TextDisplayBuilder::new(rules::CANCELLED).build().into()],
                ]),
                None => Edit::Notice(rules::CANCELLED.to_owned()),
            },
        )
    })
}

/// La question d'un verrouillé : le même bouton, confirmé, ou l'annulation.
fn ask(subject: Subject, target: Target, path: Path<'_>, question: String) -> Edit {
    let Subject {
        pokemon,
        species,
        from,
    } = subject;
    let row = ActionRowBuilder::new()
        .component(
            ButtonBuilder::new(ButtonStyle::Danger)
                .custom_id(
                    Button::Run {
                        pokemon,
                        species,
                        filter: from.species,
                        page: from.page,
                        target,
                        path,
                        confirmed: true,
                    }
                    .encode(),
                )
                .label("Faire évoluer quand même")
                .build(),
        )
        .component(
            ButtonBuilder::new(ButtonStyle::Secondary)
                .custom_id(
                    Button::Cancel {
                        pokemon,
                        species,
                        filter: from.species,
                        page: from.page,
                    }
                    .encode(),
                )
                .label("Annuler")
                .build(),
        )
        .build();
    Edit::Panel(vec![
        ContainerBuilder::new()
            .accent_color(Some(PURPLE))
            .component(TextDisplayBuilder::new(question).build())
            .component(row)
            .build()
            .into(),
    ])
}

/// La réussite : la fiche sous sa nouvelle forme, puis le message de la v1. Les paliers de starter et
/// les Charmes Chroma qu'elle a complétés s'annoncent à part.
async fn done(ctx: &Ctx, user: i64, subject: Subject, evolved: Evolved) -> Edit {
    let config = ctx.app.game_config();
    let item = evolved.item.map(|(quantity, key)| {
        let label = items::get(&config.pokemon, key).map_or(key, |item| item.label);
        (quantity, label)
    });
    let said = rules::evolved(
        evolved.id,
        &display_name(evolved.from, evolved.shiny, evolved.sex, None),
        &display_name(evolved.to, evolved.shiny, evolved.sex, evolved.form),
        evolved.from.name,
        Spent {
            sacrifices: evolved.sacrifices,
            dittos: evolved.dittos,
            shinies: evolved.shinies,
            item,
            points: evolved.points,
        },
    );
    tracing::info!(
        user,
        pokemon = evolved.id,
        from = evolved.from.name,
        to = evolved.to.name,
        "evolution"
    );
    let app = ctx.app.clone();
    let outbox = Arc::clone(&ctx.outbox);
    let shed = match &evolved.shed {
        Some(touch) => {
            let intro = shed::appeared(evolved.from.name, touch.species.name);
            Some(super::fishing::bite(&ctx.app, user, touch, &intro).await)
        }
        None => None,
    };
    let (rewards, charm_generations) = (evolved.starters, evolved.charms);
    tokio::spawn(async move {
        starter::announce(&app, &*outbox, user, &rewards).await;
        charms::announce(&app, &*outbox, user, &charm_generations).await;
    });
    let edit = match individual::redraw(ctx, user, subject.pokemon, subject.from).await {
        Some(sheet) => Edit::Panels(vec![
            vec![sheet],
            vec![TextDisplayBuilder::new(said).build().into()],
        ]),
        None => Edit::Notice(said),
    };
    // La mue part à la suite, en message classique : ses lancers le réécrivent comme une touche.
    match shed {
        Some(Edit::Classic {
            content,
            components,
        }) => Edit::Followed {
            edit: Box::new(edit),
            content,
            components,
        },
        _ => edit,
    }
}

/// Un refus ou une panne laisse le panneau en place, et se dit à sa suite.
fn notice(error: UseCaseError) -> Edit {
    match error {
        UseCaseError::Refused(refusal) => Edit::Notice(refusal.text().to_owned()),
        UseCaseError::Db(error) => {
            tracing::error!(?error, "an evolution failed");
            Edit::Notice(rules::refused(rules::FAILED))
        }
    }
}
