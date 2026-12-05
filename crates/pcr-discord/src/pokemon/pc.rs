//! La boîte (`/pk boite` en v1, Mon aventure › Boîte) : les Pokémon d'un dresseur un par un, les plus
//! récents d'abord, page par page (`pokemon.box.pageSize`), avec ce qui les distingue. Une espèce se
//! choisit dans une modale ; un menu ouvre la fiche d'un Pokémon de la page (`individual`). Textes de
//! la v1, dont l'embed devient un conteneur. Tout se redessine depuis le `custom_id`.

pub(crate) mod individual;
pub(crate) mod many;

use std::fmt::Write as _;

use pcr_app::{
    error::UseCaseError,
    pokemon::pc::{self as cases, BoxPage, Individual},
};
use pcr_core::{
    config::GameConfig,
    format,
    links::translation::escape_inline,
    pokemon::{
        dex::{NOOP, Nav},
        display::{self, display_name},
        pc::{self as rules, Button},
        species::{self, Sex},
    },
};
use twilight_model::channel::message::{
    Component,
    component::{ButtonStyle, SelectMenuType, UnfurledMediaItem},
};
use twilight_util::builder::message::{
    ActionRowBuilder, ButtonBuilder, ContainerBuilder, SectionBuilder, SelectMenuBuilder,
    SelectMenuOptionBuilder, TextDisplayBuilder, ThumbnailBuilder,
};

use super::{adventure, dex::trainer_name};
use crate::{
    Ctx,
    interactions::{Edit, Reply},
    ui,
};

/// La couleur de la boîte en v1, sans espèce choisie.
const BLUE: u32 = 0x3b_88_c3;
const READ_FAILED: &str = "❌ Impossible de lire la boîte.";
/// La modale du filtre, et son champ.
const FILTER_TITLE: &str = "Filtrer la boîte";
pub(super) const SPECIES_FIELD: &str = "espece";
/// Ce qu'une option de menu affiche au plus (limite Discord).
const OPTION_LABEL: usize = 100;

/// Une page de la boîte de `owner`, à la place du panneau.
pub(crate) fn show(ctx: &Ctx, viewer: i64, owner: i64, species: u16, page: usize) -> Reply {
    let ctx = ctx.clone();
    Reply::later_update(async move {
        Ok(page_of(&ctx, viewer, owner, rules::filter_species(species), page).await)
    })
}

/// La modale qui choisit l'espèce : vide, toutes.
pub(crate) fn filter_form(owner: i64) -> Reply {
    ui::modal(
        Button::FilterForm { user: owner }.encode(),
        FILTER_TITLE,
        vec![ui::text_field(
            SPECIES_FIELD,
            "Espèce",
            Some("Nom ou numéro ; vide : toutes les espèces".to_owned()),
            None,
            false,
            None,
        )],
    )
}

/// L'espèce saisie : la boîte filtrée, à sa première page ; une saisie inconnue laisse la boîte.
pub(crate) fn filtered(ctx: &Ctx, viewer: i64, owner: i64, typed: String) -> Reply {
    let ctx = ctx.clone();
    Reply::later_update(async move {
        Ok(match cases::filter(&ctx.app, &typed) {
            Ok(species) => page_of(&ctx, viewer, owner, species, 0).await,
            Err(UseCaseError::Refused(refusal)) => Edit::Notice(refusal.text().to_owned()),
            Err(UseCaseError::Db(error)) => {
                tracing::error!(?error, "filtering a box failed");
                Edit::Notice(READ_FAILED.to_owned())
            }
        })
    })
}

/// Une page de la boîte, prête à remplacer le panneau ; une lecture ratée le laisse en place.
/// `viewer` : celui qui regarde, seul à pouvoir agir sur plusieurs Pokémon de sa propre boîte.
pub(super) async fn page_of(
    ctx: &Ctx,
    viewer: i64,
    owner: i64,
    species: Option<&'static species::Species>,
    page: usize,
) -> Edit {
    match cases::view(&ctx.app, owner, species, page).await {
        Ok(found) => {
            let name = trainer_name(ctx, owner).await;
            let config = ctx.app.game_config();
            Edit::Panel(vec![panel(&config, &found, &name, viewer == owner)])
        }
        // Au clic, le panneau reste : l'erreur part à sa suite.
        Err(error) => {
            tracing::error!(?error, "reading a box failed");
            Edit::Notice(READ_FAILED.to_owned())
        }
    }
}

/// La boîte : son titre (avec l'espèce et son image quand elle filtre), une ligne par Pokémon, les
/// pages, le filtre, le retour à l'aventure, et le menu des fiches. Chacun voit la même boîte : seule
/// la fiche d'un Pokémon et le menu des actions groupées (`mine`) distinguent son propriétaire.
pub(crate) fn panel(config: &GameConfig, found: &BoxPage, name: &str, mine: bool) -> Component {
    let mut title = format!("### 📦 Boîte de {name}");
    if let Some(species) = found.species {
        let _ = write!(title, " — {}", species.name);
    }
    let body = if found.individuals.is_empty() {
        match found.species {
            Some(species) => format!("*Aucun {} dans cette boîte.*", species.name),
            None => "*Cette boîte est vide.*".to_owned(),
        }
    } else {
        let lines: Vec<String> = found
            .individuals
            .iter()
            .map(|individual| line(config, individual))
            .collect();
        format!(
            "{}\n-# Page {}/{} · {} Pokémon · le dernier d'une espèce ne peut pas partir · 🛡️ \
             verrouillé",
            lines.join("\n"),
            found.page.current + 1,
            found.page.pages,
            format::number(found.total)
        )
    };
    let header = TextDisplayBuilder::new(title).build();
    let mut container = ContainerBuilder::new().accent_color(Some(
        found
            .species
            .map_or(BLUE, |species| display::color(species, false)),
    ));
    container = match found.species {
        Some(species) => container.component(
            SectionBuilder::new(thumbnail(species.sprite_url(false, None)))
                .component(header)
                .build(),
        ),
        None => container.component(header),
    };
    container = container
        .component(TextDisplayBuilder::new(body).build())
        .component(paging(found));
    if !found.individuals.is_empty() {
        container = container.component(picker(config, found));
        if mine {
            container = container.component(many::menu(found));
        }
    }
    container.build().into()
}

pub(super) fn thumbnail(url: String) -> twilight_model::channel::message::component::Thumbnail {
    ThumbnailBuilder::new(UnfurledMediaItem {
        url,
        proxy_url: None,
        height: None,
        width: None,
        content_type: None,
    })
    .build()
}

/// Le nom d'un Pokémon tel que l'affichent ses lignes : shiny, forme et sexe.
pub(super) fn name_of(individual: &Individual) -> String {
    let sex = match individual.sex.as_deref() {
        Some("M") => Some(Sex::Male),
        Some("F") => Some(Sex::Female),
        _ => None,
    };
    u16::try_from(individual.species)
        .ok()
        .and_then(species::get)
        .map_or_else(
            || "?".to_owned(),
            |species| display_name(species, individual.shiny, sex, individual.form.as_deref()),
        )
}

/// Une ligne par Pokémon : son numéro, son surnom devant l'espèce, sa provenance, sa date
/// d'arrivée, et ce qui le distingue — verrouillé (🛡️), exposé (🏆), ou qui a déjà pondu. Le dernier
/// de son espèce n'y est pas marqué : la règle garde un individu quelconque de l'espèce, et le pied
/// de page le dit.
fn line(config: &GameConfig, individual: &Individual) -> String {
    let name = name_of(individual);
    // Le surnom est saisi par le dresseur : échappé, du gras ou une mention n'y ont pas leur place.
    let mut text = match &individual.nickname {
        Some(nickname) => format!(
            "`#{}` **{}** · {name}",
            individual.id,
            escape_inline(nickname)
        ),
        None => format!("`#{}` **{name}**", individual.id),
    };
    let _ = write!(
        text,
        " · {}",
        rules::provenance(
            &config.pokemon,
            individual.ball.as_deref(),
            &individual.origin
        )
    );
    if individual.origin == rules::TRADED {
        text.push_str(" · reçu en échange");
    }
    let _ = write!(text, " · {}", rules::short_date(individual.obtained_at));
    if individual.locked {
        text.push_str(" · 🛡️");
    }
    if individual.showcase {
        text.push_str(" · 🏆");
    }
    if individual.sterile {
        text.push_str(" · stérile");
    }
    text
}

/// Les pages, le filtre et le retour à l'aventure. Le filtre se choisit dans une modale : une boîte
/// compte souvent plus d'espèces qu'un menu n'en propose.
fn paging(found: &BoxPage) -> Component {
    let species = found.species.map_or(0, |species| species.id);
    let turn = |page, nav| {
        Button::Page {
            user: found.user,
            species,
            page,
            nav,
        }
        .encode()
    };
    let single = found.page.pages <= 1;
    let mut filter = ButtonBuilder::new(if found.species.is_some() {
        ButtonStyle::Primary
    } else {
        ButtonStyle::Secondary
    })
    .custom_id(Button::Filter { user: found.user }.encode())
    .label("🔎 Espèce");
    if let Some(species) = found.species {
        filter = filter.label(format!("🔎 {}", species.name));
    }
    ActionRowBuilder::new()
        .component(
            ButtonBuilder::new(ButtonStyle::Secondary)
                .custom_id(turn(found.page.previous(), Nav::Previous))
                .label("◀")
                .disabled(single)
                .build(),
        )
        .component(
            ButtonBuilder::new(ButtonStyle::Secondary)
                .custom_id(NOOP)
                .label(format!("{}/{}", found.page.current + 1, found.page.pages))
                .disabled(true)
                .build(),
        )
        .component(
            ButtonBuilder::new(ButtonStyle::Secondary)
                .custom_id(turn(found.page.next(), Nav::Next))
                .label("▶")
                .disabled(single)
                .build(),
        )
        .component(filter.build())
        .component(adventure::back(found.user))
        .build()
        .into()
}

/// Le menu des Pokémon de la page (`pokemon.box.pageSize` est plafonné en deçà des 25 options qu'un
/// menu propose au plus) : choisir l'un d'eux ouvre sa fiche.
fn picker(config: &GameConfig, found: &BoxPage) -> Component {
    let species = found.species.map_or(0, |species| species.id);
    let mut menu = SelectMenuBuilder::new(
        Button::Pick {
            user: found.user,
            species,
            page: found.page.current,
        }
        .encode(),
        SelectMenuType::Text,
    )
    .placeholder("Voir la fiche d'un Pokémon");
    for individual in &found.individuals {
        let mut label = format!("#{} · {}", individual.id, name_of(individual));
        if let Some((_, ball)) = individual
            .ball
            .as_deref()
            .and_then(|key| rules::ball(&config.pokemon, key))
        {
            let _ = write!(label, " · {ball}");
        }
        if individual.sterile {
            label.push_str(" · stérile");
        }
        if individual.locked {
            label.push_str(" · 🛡️ verrouillé");
        }
        if individual.showcase {
            label.push_str(" · 🏆 en vitrine");
        }
        let mut option = SelectMenuOptionBuilder::new(
            label.chars().take(OPTION_LABEL).collect::<String>(),
            individual.id.to_string(),
        );
        if let Some(nickname) = &individual.nickname {
            let described = format!("« {nickname} »");
            option = option.description(described.chars().take(OPTION_LABEL).collect::<String>());
        }
        menu = menu.option(option.build());
    }
    ActionRowBuilder::new()
        .component(menu.build())
        .build()
        .into()
}

#[cfg(test)]
mod tests;
