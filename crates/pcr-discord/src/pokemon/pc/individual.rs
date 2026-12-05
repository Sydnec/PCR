//! La fiche d'un Pokémon de la boîte, ouverte depuis le menu de la page : son image, son surnom, sa
//! provenance, sa date d'arrivée et ce qui le distingue. Son propriétaire y trouve le verrou
//! (`/pk verrou` en v1) et le surnom (`/pk renommer`, dans une modale) ; la réponse de la v1 part à
//! la suite de la fiche redessinée. Un bouton ramène à la page de la boîte d'où l'on vient.

use pcr_app::{
    error::UseCaseError,
    pokemon::{
        generation,
        pc::{self as cases, Individual},
    },
};
use pcr_core::{
    config::GameConfig,
    links::translation::escape_inline,
    pokemon::{
        dex::Nav,
        display, eggs,
        evolution::{self, Button as Evolution},
        pc::{self as rules, Button},
        sell, species,
    },
};
use twilight_model::channel::message::{Component, component::ButtonStyle};
use twilight_util::builder::message::{
    ButtonBuilder, ContainerBuilder, SectionBuilder, TextDisplayBuilder,
};

use super::{BLUE, READ_FAILED, name_of, thumbnail};
use crate::{
    Ctx,
    interactions::{Edit, Reply},
    ui,
};

/// Le champ du surnom dans sa modale.
pub(in crate::pokemon) const NICKNAME_FIELD: &str = "surnom";

/// Où revenir : la page de la boîte d'où la fiche est ouverte.
#[derive(Debug, Clone, Copy)]
pub(crate) struct From {
    pub species: u16,
    pub page: usize,
}

/// Le Pokémon `pokemon` de la boîte de `owner`, à la place de la page.
pub(crate) fn open(ctx: &Ctx, viewer: i64, owner: i64, pokemon: i64, from: From) -> Reply {
    let ctx = ctx.clone();
    Reply::later_update(async move {
        Ok(match cases::individual(&ctx.app, owner, pokemon).await {
            Ok(found) => {
                let config = ctx.app.game_config();
                let generation = generation(&ctx.app);
                Edit::Panel(vec![panel(
                    &config,
                    generation,
                    &found,
                    viewer == owner,
                    from,
                )])
            }
            Err(error) => notice(error),
        })
    })
}

/// Verrouille ou déverrouille un Pokémon de celui qui clique : la fiche redessinée, puis la réponse
/// de la v1.
pub(crate) fn lock(ctx: &Ctx, user: i64, pokemon: i64, from: From) -> Reply {
    let ctx = ctx.clone();
    Reply::later_update(async move {
        Ok(match cases::toggle_lock(&ctx.app, user, pokemon).await {
            Ok(found) => {
                let config = ctx.app.game_config();
                let label = rules::label(found.id, &name_of(&found));
                let said = rules::lock_text(&label, found.locked);
                Edit::Panels(vec![
                    vec![panel(&config, generation(&ctx.app), &found, true, from)],
                    vec![TextDisplayBuilder::new(said).build().into()],
                ])
            }
            Err(error) => notice(error),
        })
    })
}

/// La modale du surnom, remplie du surnom actuel. Elle ne se diffère pas : la lecture est courte.
pub(crate) async fn rename_form(ctx: &Ctx, user: i64, pokemon: i64, from: From) -> Reply {
    let found = match cases::individual(&ctx.app, user, pokemon).await {
        Ok(found) => found,
        Err(UseCaseError::Refused(_)) => {
            return ui::ephemeral_text(rules::rename_refused(pokemon)).into();
        }
        Err(UseCaseError::Db(error)) => {
            tracing::error!(?error, "reading a pokemon to rename failed");
            return ui::ephemeral_text(READ_FAILED).into();
        }
    };
    let max = ctx.app.game_config().pokemon.pc.nickname_length;
    ui::modal(
        Button::RenameForm {
            pokemon,
            species: from.species,
            page: from.page,
        }
        .encode(),
        &format!("Renommer {}", rules::label(found.id, &name_of(&found))),
        vec![ui::text_field(
            NICKNAME_FIELD,
            "Surnom",
            Some("Vide : il perd son surnom".to_owned()),
            // Un surnom plus long que la limite (baissée depuis, ou donné sur le site) ferait refuser
            // la modale par Discord : il s'y présente rogné.
            found
                .nickname
                .map(|nickname| nickname.chars().take(max_chars(max)).collect()),
            false,
            u16::try_from(max).ok(),
        )],
    )
}

fn max_chars(max: u32) -> usize {
    usize::try_from(max).unwrap_or(usize::MAX)
}

/// Le surnom envoyé : la fiche redessinée, puis la réponse de la v1, avec l'ancien surnom.
pub(crate) fn renamed(ctx: &Ctx, user: i64, pokemon: i64, from: From, typed: String) -> Reply {
    let ctx = ctx.clone();
    Reply::later_update(async move {
        Ok(match cases::rename(&ctx.app, user, pokemon, &typed).await {
            Ok(renamed) => {
                let config = ctx.app.game_config();
                let found = &renamed.individual;
                let label = rules::label(found.id, &name_of(found));
                let nickname = found.nickname.as_deref().map(escape_inline);
                let before = renamed.before.as_deref().map(escape_inline);
                let said = rules::rename_text(
                    &label,
                    nickname.as_deref(),
                    before.as_deref(),
                    renamed.cut_at,
                );
                Edit::Panels(vec![
                    vec![panel(&config, generation(&ctx.app), found, true, from)],
                    vec![TextDisplayBuilder::new(said).build().into()],
                ])
            }
            Err(error) => notice(error),
        })
    })
}

/// La fiche du Pokémon `pokemon` de `owner`, vue par lui, redessinée après une action (une
/// évolution) ; `None` : la relecture a échoué, l'appelant dit seulement ce qui s'est passé.
pub(crate) async fn redraw(ctx: &Ctx, owner: i64, pokemon: i64, from: From) -> Option<Component> {
    let found = cases::individual(&ctx.app, owner, pokemon).await.ok()?;
    let config = ctx.app.game_config();
    Some(panel(&config, generation(&ctx.app), &found, true, from))
}

/// Un refus ou une lecture ratée laisse le panneau en place, et se dit à sa suite.
fn notice(error: UseCaseError) -> Edit {
    match error {
        UseCaseError::Refused(refusal) => Edit::Notice(refusal.text().to_owned()),
        UseCaseError::Db(error) => {
            tracing::error!(?error, "reading a pokemon failed");
            Edit::Notice(READ_FAILED.to_owned())
        }
    }
}

/// La fiche ; `mine` : celui qui la lit en est le propriétaire, et peut verrouiller ou renommer.
fn panel(
    config: &GameConfig,
    generation: u8,
    individual: &Individual,
    mine: bool,
    from: From,
) -> Component {
    let species = u16::try_from(individual.species)
        .ok()
        .and_then(species::get);
    let title = format!("### {}", rules::label(individual.id, &name_of(individual)));
    let mut lines = vec![title];
    if let Some(nickname) = &individual.nickname {
        lines.push(format!("**Surnom** {}", escape_inline(nickname)));
    }
    let mut provenance = rules::provenance(
        &config.pokemon,
        individual.ball.as_deref(),
        &individual.origin,
    );
    if individual.origin == rules::TRADED {
        provenance.push_str(" · reçu en échange");
    }
    lines.push(format!("**Provenance** {provenance}"));
    lines.push(format!(
        "**Arrivée** {}",
        rules::short_date(individual.obtained_at)
    ));
    let mut marks = Vec::new();
    if individual.locked {
        marks.push("🛡️ verrouillé : il ne part jamais");
    }
    if individual.showcase {
        marks.push("🏆 en vitrine");
    }
    if individual.sterile {
        marks.push("stérile : il a déjà pondu");
    }
    if !marks.is_empty() {
        lines.push(marks.join(" · "));
    }
    let text = TextDisplayBuilder::new(lines.join("\n")).build();
    let mut container = ContainerBuilder::new().accent_color(Some(
        species.map_or(BLUE, |species| display::color(species, individual.shiny)),
    ));
    container = match species {
        Some(species) => container.component(
            SectionBuilder::new(thumbnail(
                species.sprite_url(individual.shiny, individual.form.as_deref()),
            ))
            .component(text)
            .build(),
        ),
        None => container.component(text),
    };

    let mut buttons = if mine {
        owner_buttons(config, generation, individual, species, from)
    } else {
        Vec::new()
    };
    buttons.push(
        ButtonBuilder::new(ButtonStyle::Secondary)
            .custom_id(
                Button::Page {
                    user: individual.user,
                    species: from.species,
                    page: from.page,
                    nav: Nav::Back,
                }
                .encode(),
            )
            .label("◀ Boîte")
            .build(),
    );
    // Verrou, surnom, revente, évolution, ponte et retour : plus de cinq, sur deux rangées.
    for row in ui::rows(buttons) {
        container = container.component(row);
    }
    container.build().into()
}

/// La fiche, pour les tests de limites de la boîte.
#[cfg(test)]
pub(super) fn tests_panel(
    config: &GameConfig,
    generation: u8,
    individual: &Individual,
    mine: bool,
    from: From,
) -> Component {
    panel(config, generation, individual, mine, from)
}

/// Ce que le propriétaire fait de son Pokémon : le verrou, le surnom, la revente s'il en a une,
/// l'évolution si son espèce en a une, et la ponte s'il est fertile et d'une famille qui pond.
fn owner_buttons(
    config: &GameConfig,
    generation: u8,
    individual: &Individual,
    species: Option<&'static species::Species>,
    from: From,
) -> Vec<twilight_model::channel::message::component::Button> {
    let (label, style) = if individual.locked {
        ("🔓 Déverrouiller", ButtonStyle::Secondary)
    } else {
        ("🛡️ Verrouiller", ButtonStyle::Primary)
    };
    let mut buttons = vec![
        ButtonBuilder::new(style)
            .custom_id(
                Button::Lock {
                    pokemon: individual.id,
                    species: from.species,
                    page: from.page,
                }
                .encode(),
            )
            .label(label)
            .build(),
        ButtonBuilder::new(ButtonStyle::Secondary)
            .custom_id(
                Button::Rename {
                    pokemon: individual.id,
                    species: from.species,
                    page: from.page,
                }
                .encode(),
            )
            .label("✏️ Renommer")
            .build(),
    ];
    // Un verrouillé ne part jamais : pas de prix à lui proposer.
    let price = species.filter(|_| !individual.locked).map_or(0, |species| {
        sell::pokemon_price(&config.pokemon, species, individual.shiny)
    });
    buttons.extend(super::super::sell::sheet_button(price, individual.id, from));
    buttons.push(super::super::showcase::sheet_button(
        individual.id,
        individual.showcase,
        from,
    ));
    if let Some(species) = species.filter(|species| evolution::evolves(generation, species)) {
        buttons.push(
            ButtonBuilder::new(ButtonStyle::Success)
                .custom_id(
                    Evolution::Open {
                        pokemon: individual.id,
                        species: species.id,
                        filter: from.species,
                        page: from.page,
                    }
                    .encode(),
                )
                .label("✨ Évoluer")
                .build(),
        );
    }
    let lays = config.pokemon.enabled
        && eggs::open(&config.pokemon, generation)
        && !individual.sterile
        && species.is_some_and(|species| eggs::can_breed(&eggs::families(generation), species));
    if lays {
        buttons.push(super::super::eggs::lay_button(individual.id, from));
    }
    // Un verrouillé ne part jamais : pas d'échange à lui proposer.
    if config.pokemon.enabled && !individual.locked {
        buttons.push(
            ButtonBuilder::new(ButtonStyle::Secondary)
                .custom_id(
                    pcr_core::pokemon::trades::draft::Button::FromPokemon {
                        pokemon: individual.id,
                    }
                    .encode(),
                )
                .label("🤝 Échanger")
                .build(),
        );
    }
    buttons
}
