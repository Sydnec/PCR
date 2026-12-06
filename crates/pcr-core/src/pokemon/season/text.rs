//! La mise en forme de la v1 : le bilan en deux blocs (les Pokémon, les dresseurs), une rubrique
//! par chiffre, et l'annonce d'une génération qui s'ouvre. Une rubrique sans donnée n'y figure pas,
//! un bloc sans rubrique non plus. Les embeds de la v1 deviennent des conteneurs (composants v2) :
//! un message n'y tient que 4 000 caractères de texte en tout, que `fit` fait respecter.

mod sections;

use super::Stats;
use crate::{
    config::Pokemon,
    format,
    pokemon::{display, generation, items, pc, species},
};
use sections::{pokemon_sections, trainer_sections};

/// Le texte qu'un message en composants v2 accepte en tout.
pub const TEXT_LIMIT: usize = 4000;

/// Une rubrique : un titre et ses lignes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub name: String,
    pub lines: Vec<String>,
}

/// Un bloc du bilan (un embed en v1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub title: &'static str,
    pub color: u32,
    pub sections: Vec<Section>,
}

impl Block {
    /// Le texte du bloc, tel qu'il s'affiche.
    pub fn text(&self) -> String {
        let mut parts = vec![format!("### {}", self.title)];
        parts.extend(
            self.sections
                .iter()
                .map(|s| format!("**{}**\n{}", s.name, s.lines.join("\n"))),
        );
        parts.join("\n\n")
    }
}

fn n(value: i64) -> String {
    format::number(value)
}

fn plural(count: i64, one: &str, many: &str) -> String {
    format!("{} {}", n(count), if count > 1 { many } else { one })
}

fn plural_s(count: i64, one: &str) -> String {
    plural(count, one, &format!("{one}s"))
}

fn mention(user: Option<i64>) -> String {
    user.map_or_else(|| "un dresseur inconnu".to_owned(), |id| format!("<@{id}>"))
}

fn medal(index: usize) -> String {
    ["🥇", "🥈", "🥉"]
        .get(index)
        .map_or_else(|| format!("{}.", index + 1), |m| (*m).to_owned())
}

/// `(probability * 100).toLocaleString("fr-FR", { maximumFractionDigits })` suivi de « % ».
fn percent(probability: f64, digits: usize) -> String {
    format!("{} %", format::max_decimals(probability * 100.0, digits))
}

/// « 1 sur 2,2 » mais « 1 sur 346 » : une décimale tant que le nombre est petit, sinon l'entier.
fn one_in(value: f64) -> String {
    if value < 10.0 {
        format::max_decimals(value, 1)
    } else {
        format::max_decimals(value.round(), 0)
    }
}

fn species_name(id: u16, shiny: bool) -> String {
    species::get(id).map_or_else(
        || format!("#{id}"),
        |s| display::display_name(s, shiny, None, None),
    )
}

fn item_name(config: &Pokemon, key: &str) -> String {
    items::get(config, key).map_or_else(|| key.to_owned(), |i| format!("{} {}", i.emoji, i.label))
}

fn ball_name(config: &Pokemon, key: &str) -> String {
    pc::ball(config, key).map_or_else(
        || key.to_owned(),
        |(emoji, label)| format!("{emoji} {label}").trim().to_owned(),
    )
}

fn section(name: &str, lines: Vec<String>) -> Option<Section> {
    (!lines.is_empty()).then(|| Section {
        name: name.to_owned(),
        lines,
    })
}

fn species_list<T>(
    entries: Option<&Vec<T>>,
    species: impl Fn(&T) -> u16,
    describe: impl Fn(&T) -> String,
) -> Vec<String> {
    entries.map_or_else(Vec::new, |list| {
        list.iter()
            .enumerate()
            .map(|(i, e)| {
                format!(
                    "{}. **{}** — {}",
                    i + 1,
                    species_name(species(e), false),
                    describe(e)
                )
            })
            .collect()
    })
}

fn podium<T>(
    entries: Option<&Vec<T>>,
    user: impl Fn(&T) -> i64,
    describe: impl Fn(&T) -> String,
) -> Vec<String> {
    entries.map_or_else(Vec::new, |list| {
        list.iter()
            .enumerate()
            .map(|(i, e)| format!("{} {} — {}", medal(i), mention(Some(user(e))), describe(e)))
            .collect()
    })
}

/// Les blocs du bilan, ajustés pour tenir avec `header` dans un message.
pub fn blocks(config: &Pokemon, stats: &Stats, header: &str) -> Vec<Block> {
    let mut blocks: Vec<Block> = [
        (
            "Les Pokémon",
            0xf1_c4_0f,
            pokemon_sections(config, &stats.pokemon),
        ),
        (
            "Les dresseurs",
            0x34_98_db,
            trainer_sections(config, &stats.trainers),
        ),
    ]
    .into_iter()
    .filter(|(_, _, sections)| !sections.is_empty())
    .map(|(title, color, sections)| Block {
        title,
        color,
        sections,
    })
    .collect();
    fit(
        &mut blocks,
        TEXT_LIMIT.saturating_sub(header.chars().count()),
    );
    blocks
}

/// Fait tenir les blocs dans `limit` caractères. Un classement s'écourte par le bas, une ligne à la
/// fois, en commençant par la rubrique la plus longue (le haut d'un podium est ce qui compte), et
/// une rubrique garde toujours sa première ligne ; si cela ne suffit pas, la dernière rubrique du
/// bloc le plus lourd s'en va.
pub fn fit(blocks: &mut Vec<Block>, limit: usize) {
    let total =
        |blocks: &Vec<Block>| -> usize { blocks.iter().map(|b| b.text().chars().count()).sum() };
    while total(blocks) > limit {
        let longest = blocks
            .iter_mut()
            .flat_map(|b| b.sections.iter_mut())
            .filter(|s| s.lines.len() > 1)
            .max_by_key(|s| s.lines.join("\n").chars().count());
        if let Some(section) = longest {
            section.lines.pop();
            continue;
        }
        let Some(heaviest) = blocks.iter_mut().max_by_key(|b| b.text().chars().count()) else {
            break;
        };
        if heaviest.sections.pop().is_none() {
            break;
        }
        blocks.retain(|b| !b.sections.is_empty());
    }
}

/// `<t:…:D>` : une date que Discord affiche dans le fuseau de chacun.
fn stamp(ms: i64) -> String {
    format!("<t:{}:D>", ms.div_euclid(1000))
}

/// L'en-tête du bilan publié.
pub fn header(stats: &Stats) -> String {
    let period = if stats.start > 0 {
        format!("Du {} au {}.", stamp(stats.start), stamp(stats.end))
    } else {
        format!("Depuis le début, jusqu'au {}.", stamp(stats.end))
    };
    format!("📊 **Bilan de la saison {}**\n{period}", stats.season)
}

/// L'en-tête de l'aperçu (`/admin saison`) : il dit ce qu'il n'a pas pu lire, pour qu'une rubrique
/// illisible ne passe pas pour une rubrique vide ; `empty` : rien à raconter.
pub fn preview_header(stats: &Stats, empty: bool) -> String {
    let period = if stats.start > 0 {
        format!("Du {} à maintenant.", stamp(stats.start))
    } else {
        "Depuis le début, jusqu'à maintenant.".to_owned()
    };
    let missing = if stats.failures.is_empty() {
        String::new()
    } else {
        format!(
            "\n⚠️ Lecture impossible, rubriques absentes : {}.",
            stats.failures.join(", ")
        )
    };
    let nothing = if empty && missing.is_empty() {
        "\nRien à raconter pour l'instant."
    } else {
        ""
    };
    format!(
        "🔎 **Aperçu de la saison {}** — rien n'est publié ni enregistré.\n{period}{missing}{nothing}",
        stats.season
    )
}

/// L'ouverture de la génération de la saison en cours n'est pas encore enregistrée.
pub fn preview_unknown(season: u8) -> String {
    format!(
        "❌ L'ouverture de la {} génération n'est pas encore enregistrée : réessaie dans une minute.",
        generation::ordinal(season)
    )
}
