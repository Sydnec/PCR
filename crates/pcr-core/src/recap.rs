//! Le récap annuel : le bilan de l'année écoulée, publié le 1er janvier dans le salon du récap
//! (propre à la v2). Ce module en dit le texte ; les chiffres viennent de `stats-<ANNÉE>.db`. Une
//! rubrique sans rien à dire n'apparaît pas, et une année muette ne publie rien.

pub mod mine;

use std::fmt::Write as _;

use crate::{format::number, pokemon::species};

/// Un membre et sa valeur dans un classement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ranked {
    pub user: i64,
    pub value: i64,
}

/// Ce que le récap dit d'une année.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Year {
    pub year: i16,
    pub messages: i64,
    pub top_messages: Vec<Ranked>,
    /// `(emoji, fois)`.
    pub top_emoji: Vec<(String, i64)>,
    pub top_reactors: Vec<Ranked>,
    /// Les réactions du message le plus réagi.
    pub most_reactions: i64,
    /// En millisecondes.
    pub top_voice: Vec<Ranked>,
    pub longest_voice: Option<Ranked>,
    pub wagered: i64,
    pub top_win: Option<Ranked>,
    pub throws: i64,
    pub catches: i64,
    pub shinies: i64,
    pub legendaries: i64,
    pub top_catchers: Vec<Ranked>,
    /// `(membre, captures de plus que prévu)`.
    pub luckiest: Option<(i64, f64)>,
    /// `(espèce, captures)`.
    pub top_species: Vec<(i64, i64)>,
    /// Les membres du ship le plus réagi, et ses réactions.
    pub best_ship: Option<(Vec<i64>, i64)>,
}

/// Le titre : jamais de mention ni d'emoji serveur dans un titre.
pub fn title(year: i16) -> String {
    format!("🎆 Le récap de l'année {year}")
}

/// La couleur de l'encadré.
pub const COLOR: u32 = 0xF1_C4_0F;

/// Le texte du récap ; `None` quand l'année n'a rien à raconter.
pub fn body(year: &Year) -> Option<String> {
    let blocks: Vec<String> = [
        messages(year),
        emoji(year),
        reactions(year),
        voice(year),
        bets(year),
        pokemon(year),
        ship(year),
    ]
    .into_iter()
    .flatten()
    .collect();
    if blocks.is_empty() {
        return None;
    }
    Some(format!(
        "{}\n\n🎉 Merci à tous pour cette année, et bonne année {} !",
        blocks.join("\n\n"),
        year.year.saturating_add(1)
    ))
}

const MEDALS: [&str; 3] = ["🥇", "🥈", "🥉"];

/// « 🥇 <@1> (12) · 🥈 <@2> (8) · 4. <@3> (5) » : les mentions d'un encadré n'appellent personne.
fn podium<T>(rows: &[T], line: impl Fn(&T) -> String) -> String {
    rows.iter()
        .enumerate()
        .map(|(index, row)| {
            let rank = MEDALS
                .get(index)
                .map_or_else(|| format!("{}.", index + 1), |medal| (*medal).to_owned());
            format!("{rank} {}", line(row))
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

fn mention(user: i64) -> String {
    format!("<@{user}>")
}

fn plural(n: i64, word: &str) -> String {
    format!("{} {word}{}", number(n), if n > 1 { "s" } else { "" })
}

/// « 12 h 3 min », « 45 min » : le temps en vocal.
pub fn hours(ms: i64) -> String {
    let minutes = ms.max(0) / 60_000;
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{} h", number(h)),
        (h, m) => format!("{} h {m} min", number(h)),
    }
}

fn messages(year: &Year) -> Option<String> {
    (year.messages > 0).then(|| {
        format!(
            "💬 **Messages** : {} cette année.\n{}",
            plural(year.messages, "message"),
            podium(&year.top_messages, |r| format!(
                "{} ({})",
                mention(r.user),
                number(r.value)
            ))
        )
    })
}

fn emoji(year: &Year) -> Option<String> {
    (!year.top_emoji.is_empty()).then(|| {
        format!(
            "😀 **Emoji préférés** : {}",
            podium(&year.top_emoji, |(emoji, n)| format!(
                "{emoji} ({})",
                number(*n)
            ))
        )
    })
}

fn reactions(year: &Year) -> Option<String> {
    (!year.top_reactors.is_empty()).then(|| {
        let mut text = format!(
            "👍 **Réactions** : {}",
            podium(&year.top_reactors, |r| format!(
                "{} ({})",
                mention(r.user),
                number(r.value)
            ))
        );
        if year.most_reactions > 0 {
            let _ = write!(
                text,
                "\nLe message le plus réagi en a reçu {}.",
                number(year.most_reactions)
            );
        }
        text
    })
}

fn voice(year: &Year) -> Option<String> {
    (!year.top_voice.is_empty()).then(|| {
        let mut text = format!(
            "🎙️ **Vocal** : {}",
            podium(&year.top_voice, |r| format!(
                "{} ({})",
                mention(r.user),
                hours(r.value)
            ))
        );
        if let Some(longest) = year.longest_voice {
            let _ = write!(
                text,
                "\nPlus longue session : {} ({}).",
                mention(longest.user),
                hours(longest.value)
            );
        }
        text
    })
}

fn bets(year: &Year) -> Option<String> {
    (year.wagered > 0).then(|| {
        let mut text = format!("🎲 **Paris** : {} misés.", plural(year.wagered, "point"));
        if let Some(win) = year.top_win {
            let _ = write!(
                text,
                "\nPlus gros gain : {} ({}).",
                mention(win.user),
                plural(win.value, "point")
            );
        }
        text
    })
}

fn pokemon(year: &Year) -> Option<String> {
    (year.throws > 0).then(|| {
        let mut text = format!(
            "🔴 **Pokémon** : {} pour {}",
            plural(year.catches, "capture"),
            plural(year.throws, "lancer")
        );
        let rare: Vec<String> = [
            (year.shinies > 0).then(|| {
                let word = if year.shinies > 1 { "shinies" } else { "shiny" };
                format!("{} {word}", number(year.shinies))
            }),
            (year.legendaries > 0).then(|| plural(year.legendaries, "légendaire")),
        ]
        .into_iter()
        .flatten()
        .collect();
        if !rare.is_empty() {
            let _ = write!(text, ", dont {}", rare.join(" et "));
        }
        text.push('.');
        if !year.top_catchers.is_empty() {
            text.push('\n');
            text.push_str(&podium(&year.top_catchers, |r| {
                format!("{} ({})", mention(r.user), number(r.value))
            }));
        }
        if let Some((user, luck)) = year.luckiest {
            let _ = write!(
                text,
                "\n🍀 Le plus chanceux : {} ({} capture{} de plus que prévu).",
                mention(user),
                crate::format::max_decimals(luck, 1),
                // Le pluriel commence à 2 : « 1,5 capture ».
                if luck >= 2.0 { "s" } else { "" }
            );
        }
        let species: Vec<String> = year
            .top_species
            .iter()
            .filter_map(|(id, n)| {
                let found = u16::try_from(*id).ok().and_then(species::get)?;
                Some(format!("{} ({})", found.name, number(*n)))
            })
            .collect();
        if !species.is_empty() {
            let _ = write!(text, "\nLes plus capturés : {}.", species.join(", "));
        }
        text
    })
}

fn ship(year: &Year) -> Option<String> {
    year.best_ship.as_ref().map(|(members, reactions)| {
        let members: Vec<String> = members.iter().map(|user| mention(*user)).collect();
        format!(
            "💘 **Ship de l'année** : {} ({}).",
            members.join(" × "),
            plural(*reactions, "réaction")
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_silent_year_says_nothing() {
        assert_eq!(
            body(&Year {
                year: 2026,
                ..Year::default()
            }),
            None
        );
    }

    #[test]
    fn hours_read_like_a_clock() {
        assert_eq!(hours(45 * 60_000), "45 min");
        assert_eq!(hours(3_600_000), "1 h");
        assert_eq!(hours(12 * 3_600_000 + 3 * 60_000), "12 h 3 min");
    }

    #[test]
    fn only_rubrics_with_something_to_say_are_written() {
        let year = Year {
            year: 2026,
            messages: 12_345,
            top_messages: vec![
                Ranked {
                    user: 1,
                    value: 9000,
                },
                Ranked {
                    user: 2,
                    value: 3000,
                },
                Ranked {
                    user: 3,
                    value: 1000,
                },
                Ranked {
                    user: 4,
                    value: 345,
                },
            ],
            throws: 10,
            catches: 1,
            top_catchers: vec![Ranked { user: 2, value: 1 }],
            top_species: vec![(16, 1)],
            ..Year::default()
        };
        let text = body(&year).expect("something to say");
        assert_eq!(
            text,
            "💬 **Messages** : 12\u{202f}345 messages cette année.\n\
             🥇 <@1> (9\u{202f}000) · 🥈 <@2> (3\u{202f}000) · 🥉 <@3> (1\u{202f}000) · 4. <@4> (345)\n\n\
             🔴 **Pokémon** : 1 capture pour 10 lancers.\n🥇 <@2> (1)\n\
             Les plus capturés : Roucool (1).\n\n\
             🎉 Merci à tous pour cette année, et bonne année 2027 !"
        );
    }

    #[test]
    fn luck_takes_the_plural_from_two() {
        let year = |luck| Year {
            year: 2026,
            throws: 40,
            luckiest: Some((7, luck)),
            ..Year::default()
        };
        assert!(
            body(&year(1.5))
                .expect("text")
                .contains("(1,5 capture de plus")
        );
        assert!(
            body(&year(2.0))
                .expect("text")
                .contains("(2 captures de plus")
        );
    }

    #[test]
    fn the_fullest_year_fits_in_one_text_block() {
        // `annualRecap.topSize` est borné à 10 : le pire cas (des compteurs à dix chiffres) tient sous
        // les 4 000 caractères d'un bloc de texte Discord.
        const BIG: i64 = 9_999_999_999;
        let ten = |value| {
            (0..10)
                .map(|i| Ranked {
                    user: 999_999_999_999_999_999 - i,
                    value,
                })
                .collect::<Vec<_>>()
        };
        let year = Year {
            year: 2026,
            messages: BIG,
            top_messages: ten(BIG),
            top_emoji: (0..10)
                .map(|i| (format!("<:emoji_au_nom_long_{i}:999999999999999999>"), BIG))
                .collect(),
            top_reactors: ten(BIG),
            most_reactions: BIG,
            top_voice: ten(BIG * 3_600_000),
            longest_voice: Some(Ranked {
                user: 1,
                value: BIG * 3_600_000,
            }),
            wagered: BIG,
            top_win: Some(Ranked {
                user: 1,
                value: BIG,
            }),
            throws: BIG,
            catches: BIG,
            shinies: BIG,
            legendaries: BIG,
            top_catchers: ten(BIG),
            luckiest: Some((1, 1e12)),
            top_species: (1..=10).map(|id| (id, BIG)).collect(),
            best_ship: Some((vec![1, 2, 3], BIG)),
        };
        let text = body(&year).expect("text");
        assert!(
            text.chars().count() + title(year.year).chars().count() < 4000,
            "{}",
            text.len()
        );
    }
}
