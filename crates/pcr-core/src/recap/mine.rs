//! « Mon récap » : le bouton sous le récap annuel montre à chacun, en privé, ses propres chiffres
//! de l'année (propre à la v2). Mêmes rubriques que le récap du serveur, au tutoiement, et une
//! rubrique sans rien à dire n'apparaît pas.

use std::fmt::Write as _;

use super::{hours, plural};
use crate::{
    format::{max_decimals, number, percent},
    ids::Parsed,
    pokemon::species,
};

/// L'action du bouton ; l'année suit en argument, pour qu'un vieux récap montre toujours la sienne.
pub const ACTION: &str = "recap";
const MINE: &str = "mine";

/// Le libellé du bouton.
pub const LABEL: &str = "Mon récap";

/// Le `custom_id` du bouton sous le récap de `year`.
pub fn custom_id(year: i16) -> String {
    format!("{ACTION}|{MINE}|{year}")
}

/// L'année d'un `custom_id` de « Mon récap », s'il en est un.
pub fn year_of(custom_id: &str) -> Option<i16> {
    let parsed = Parsed::new(custom_id);
    (parsed.action == ACTION && parsed.arg(0) == Some(MINE))
        .then(|| parsed.arg(1)?.parse().ok())
        .flatten()
}

/// Sous ce seuil, la chance s'écrirait « 0 » à une décimale : rien à dire. Un seuil d'écriture, pas
/// une règle de jeu, d'où sa place ici plutôt que dans `GameConfig`.
const SHOWN_LUCK: f64 = 0.05;

/// Un bouton dont l'identifiant ne se lit pas (trafiqué, ou d'un format abandonné).
pub const INVALID: &str = "❌ Ce bouton n'est plus valide.";

/// Ce que le récap personnel dit d'un membre.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mine {
    pub year: i16,
    pub messages: i64,
    pub messages_rank: Option<i64>,
    /// `(mot, fois)`.
    pub word: Option<(String, i64)>,
    /// `(emoji, fois)`.
    pub emoji: Option<(String, i64)>,
    pub reactions: i64,
    /// En millisecondes.
    pub voice: i64,
    pub longest_voice: i64,
    pub wagered: i64,
    pub max_win: i64,
    pub throws: i64,
    pub catches: i64,
    pub catches_rank: Option<i64>,
    /// Captures de plus (ou de moins) que prévu ; `None` sous le seuil de lancers du récap.
    pub luck: Option<f64>,
    pub shinies: i64,
    pub legendaries: i64,
    pub evolutions: i64,
    pub trades: i64,
    /// `(espèce, chance de capture)`.
    pub best_catch: Option<(i64, f64)>,
    pub ships: i64,
}

/// Le titre ; jamais de mention dans un titre.
pub fn title(year: i16) -> String {
    format!("🎆 Ton année {year}")
}

/// Rien à raconter : pas une erreur, le membre n'a juste rien fait de compté cette année-là.
pub fn nothing(year: i16) -> String {
    format!("📭 Je n'ai aucune statistique à ton nom pour {year}.")
}

/// Le fichier de l'année n'existe pas (le bot n'a pas tourné, ou il a été supprimé).
pub fn missing(year: i16) -> String {
    format!("📭 Les statistiques de {year} ne sont plus disponibles.")
}

/// Le texte du récap personnel ; `None` si le membre n'a rien fait de compté.
pub fn body(mine: &Mine) -> Option<String> {
    let blocks: Vec<String> = [
        messages(mine),
        emoji(mine),
        reactions(mine),
        voice(mine),
        bets(mine),
        pokemon(mine),
        ships(mine),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!blocks.is_empty()).then(|| blocks.join("\n\n"))
}

/// « 1er », « 2e » : le rang dans un classement du serveur.
fn rank(n: i64) -> String {
    if n == 1 {
        "1er".to_owned()
    } else {
        format!("{}e", number(n))
    }
}

fn times(n: i64) -> String {
    format!("{} fois", number(n))
}

fn messages(mine: &Mine) -> Option<String> {
    (mine.messages > 0).then(|| {
        let mut text = format!("💬 **Messages** : {}", plural(mine.messages, "message"));
        if let Some(n) = mine.messages_rank {
            let _ = write!(text, ", {} du serveur", rank(n));
        }
        text.push('.');
        if let Some((word, n)) = &mine.word {
            let _ = write!(text, "\nTon mot préféré : « {word} » ({}).", times(*n));
        }
        text
    })
}

fn emoji(mine: &Mine) -> Option<String> {
    mine.emoji
        .as_ref()
        .map(|(emoji, n)| format!("😀 **Ton emoji** : {emoji} ({}).", times(*n)))
}

fn reactions(mine: &Mine) -> Option<String> {
    (mine.reactions > 0).then(|| {
        format!(
            "👍 **Réactions** : {} posée{}.",
            number(mine.reactions),
            if mine.reactions > 1 { "s" } else { "" }
        )
    })
}

fn voice(mine: &Mine) -> Option<String> {
    (mine.voice > 0).then(|| {
        let mut text = format!("🎙️ **Vocal** : {}", hours(mine.voice));
        if mine.longest_voice > 0 {
            let _ = write!(text, ", dont une session de {}", hours(mine.longest_voice));
        }
        text.push('.');
        text
    })
}

fn bets(mine: &Mine) -> Option<String> {
    (mine.wagered > 0).then(|| {
        let mut text = format!("🎲 **Paris** : {} misés", plural(mine.wagered, "point"));
        if mine.max_win > 0 {
            let _ = write!(text, ", plus gros gain {}", plural(mine.max_win, "point"));
        }
        text.push('.');
        text
    })
}

fn pokemon(mine: &Mine) -> Option<String> {
    (mine.throws > 0).then(|| {
        let mut text = format!(
            "🔴 **Pokémon** : {} pour {}",
            plural(mine.catches, "capture"),
            plural(mine.throws, "lancer")
        );
        if let Some(n) = mine.catches_rank {
            let _ = write!(text, ", {} du serveur", rank(n));
        }
        let rare: Vec<String> = [
            (mine.shinies > 0).then(|| {
                let word = if mine.shinies > 1 { "shinies" } else { "shiny" };
                format!("{} {word}", number(mine.shinies))
            }),
            (mine.legendaries > 0).then(|| plural(mine.legendaries, "légendaire")),
        ]
        .into_iter()
        .flatten()
        .collect();
        if !rare.is_empty() {
            let _ = write!(text, ", dont {}", rare.join(" et "));
        }
        text.push('.');
        if let Some(luck) = mine.luck.filter(|luck| luck.abs() >= SHOWN_LUCK) {
            let (icon, way) = if luck > 0.0 {
                ("🍀", "de plus")
            } else {
                ("🍂", "de moins")
            };
            let _ = write!(
                text,
                "\n{icon} {} capture{} {way} que prévu.",
                max_decimals(luck.abs(), 1),
                // Le pluriel commence à 2 : « 1,5 capture ».
                if luck.abs() >= 2.0 { "s" } else { "" }
            );
        }
        if let Some((id, chance)) = mine.best_catch
            && let Some(found) = u16::try_from(id).ok().and_then(species::get)
        {
            let _ = write!(
                text,
                "\nTa plus belle prise : {} ({} de chances).",
                found.name,
                percent(chance, 1)
            );
        }
        let more: Vec<String> = [
            (mine.evolutions > 0).then(|| plural(mine.evolutions, "évolution")),
            (mine.trades > 0).then(|| plural(mine.trades, "échange")),
        ]
        .into_iter()
        .flatten()
        .collect();
        if !more.is_empty() {
            let _ = write!(text, "\n{}.", more.join(" et "));
        }
        text
    })
}

fn ships(mine: &Mine) -> Option<String> {
    (mine.ships > 0).then(|| {
        format!(
            "💘 **Ships** : tiré au sort {} au /randomizabaise.",
            times(mine.ships)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full() -> Mine {
        Mine {
            year: 2026,
            messages: 1234,
            messages_rank: Some(1),
            word: Some(("pokémon".to_owned(), 80)),
            emoji: Some(("🎉".to_owned(), 42)),
            reactions: 1,
            voice: 3 * 3_600_000 + 60_000,
            longest_voice: 3_600_000,
            wagered: 1500,
            max_win: 400,
            throws: 40,
            catches: 12,
            catches_rank: Some(2),
            luck: Some(-1.5),
            shinies: 1,
            legendaries: 2,
            evolutions: 3,
            trades: 1,
            best_catch: Some((150, 0.0512)),
            ships: 2,
        }
    }

    #[test]
    fn the_custom_id_carries_the_year() {
        assert_eq!(custom_id(2026), "recap|mine|2026");
        assert_eq!(year_of(&custom_id(2026)), Some(2026));
        assert_eq!(year_of("recap|other|2026"), None);
        assert_eq!(year_of("recap|mine|x"), None);
        assert_eq!(year_of("rappel|mine|2026"), None);
    }

    #[test]
    fn a_full_year_reads_back_every_section() {
        let text = body(&full()).expect("body");
        assert_eq!(
            text,
            "💬 **Messages** : 1\u{202f}234 messages, 1er du serveur.\n\
             Ton mot préféré : « pokémon » (80 fois).\n\n\
             😀 **Ton emoji** : 🎉 (42 fois).\n\n\
             👍 **Réactions** : 1 posée.\n\n\
             🎙️ **Vocal** : 3 h 1 min, dont une session de 1 h.\n\n\
             🎲 **Paris** : 1\u{202f}500 points misés, plus gros gain 400 points.\n\n\
             🔴 **Pokémon** : 12 captures pour 40 lancers, 2e du serveur, dont 1 shiny et 2 légendaires.\n\
             🍂 1,5 capture de moins que prévu.\n\
             Ta plus belle prise : Mewtwo (5,1 % de chances).\n\
             3 évolutions et 1 échange.\n\n\
             💘 **Ships** : tiré au sort 2 fois au /randomizabaise."
        );
    }

    #[test]
    fn a_silent_year_says_nothing() {
        assert_eq!(
            body(&Mine {
                year: 2026,
                ..Mine::default()
            }),
            None
        );
    }

    #[test]
    fn negligible_luck_is_left_out() {
        let mine = Mine {
            luck: Some(0.01),
            ..full()
        };
        assert!(!body(&mine).expect("body").contains("prévu"));
    }
}
