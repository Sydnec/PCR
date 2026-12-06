//! `/zarbi` : un message écrit en Zarbi, une illustration par lettre, dessiné dans une image publique.
//! Il faut avoir le Zarbi de chaque lettre pour l'écrire. Seules les lettres s'écrivent et se
//! vérifient : chiffres, ponctuation, emojis et mentions n'ont pas de Zarbi, et séparent les mots.

use std::{collections::BTreeSet, sync::LazyLock};

use regex::Regex;
use unicode_normalization::{UnicodeNormalization as _, char::is_combining_mark};

use super::species::Species;
use crate::{config::UnownText, format};

/// Ce que Discord écrit entre chevrons (emojis du serveur, mentions, salons, dates, commandes, pages
/// du serveur) n'est pas du texte : « <:pikachu:123> » ne demande ni P ni K.
static DISCORD_TOKEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)<(?:a?:\w+:\d+|@[!&]?\d+|#\d+|t:-?\d+(?::[a-z])?|/[^<>]+:\d+|id:\w+)>")
        .expect("valid regex")
});

/// Les mots du message, en lettres de Zarbi (les clés de leurs formes, « a » à « z ») : « é »
/// s'écrit avec le Zarbi E, l'accent part et la lettre reste. La décomposition de compatibilité
/// ramène aussi les lettres pleine chasse (« Ａ ») et les ligatures typographiques (« ﬁ ») à leurs
/// lettres ; elle passe avant les minuscules, « ᴬ » ne devenant « A » qu'en se décomposant. Les
/// ligatures du français, que la décomposition laisse entières, s'écrivent en deux lettres.
pub fn words(text: &str) -> Vec<String> {
    let text = DISCORD_TOKEN.replace_all(text, " ");
    let folded: String = text
        .nfkd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .flat_map(|c| match c {
            'œ' => "oe".chars().collect::<Vec<_>>(),
            'æ' => "ae".chars().collect(),
            c => vec![c],
        })
        .collect();
    folded
        .split(|c: char| !c.is_ascii_lowercase())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Les mots rangés en lignes de `per_line` cases au plus, une case vide (`None`) entre deux mots. Un
/// mot qui ne tient pas sur la ligne passe à la suivante, un mot plus long qu'une ligne se coupe.
pub fn lines(words: &[String], per_line: usize) -> Vec<Vec<Option<char>>> {
    let per_line = per_line.max(1);
    let mut lines = Vec::new();
    let mut line: Vec<Option<char>> = Vec::new();
    for word in words {
        let letters: Vec<Option<char>> = word.chars().map(Some).collect();
        if !line.is_empty() && line.len() + 1 + letters.len() <= per_line {
            line.push(None);
            line.extend(letters);
            continue;
        }
        if !line.is_empty() {
            lines.push(std::mem::take(&mut line));
        }
        let mut rest = letters.as_slice();
        while rest.len() > per_line {
            lines.push(rest[..per_line].to_vec());
            rest = &rest[per_line..];
        }
        line = rest.to_vec();
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// Le blanc entre deux mots écrits en emojis : deux cadratins, à peu près la largeur d'un Zarbi
/// (Discord resserre les espaces ordinaires).
const WORD_GAP: &str = "\u{2003}\u{2003}";

/// Les lignes d'un message en emojis : chaque case renvoie à `emojis` (`None` : un blanc entre
/// deux mots), collés les uns aux autres comme sur la pierre.
pub fn emoji_lines(lines: &[Vec<Option<usize>>], emojis: &[&str]) -> String {
    lines
        .iter()
        .map(|line| {
            line.iter()
                .map(|cell| {
                    cell.and_then(|at| emojis.get(at).copied())
                        .unwrap_or(WORD_GAP)
                })
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Les lettres que demande un message, triées.
pub fn needed(words: &[String]) -> BTreeSet<char> {
    words.iter().flat_map(|word| word.chars()).collect()
}

/// Combien de lettres compte un message.
pub fn length(words: &[String]) -> usize {
    words.iter().map(|word| word.chars().count()).sum()
}

/// Ce qui empêche d'écrire le message, avant de lire la collection.
pub fn check(config: &UnownText, words: &[String]) -> Result<(), String> {
    let length = length(words);
    if length == 0 {
        return Err(NO_LETTER.to_owned());
    }
    let max = usize::try_from(config.max_letters).unwrap_or(usize::MAX);
    if length > max {
        return Err(format!(
            "❌ Ton message a {} lettres : {} au plus.",
            format::number(i64::try_from(length).unwrap_or(i64::MAX)),
            format::number(i64::from(config.max_letters))
        ));
    }
    Ok(())
}

pub const NO_LETTER: &str = "❌ Ton message n'a aucune lettre à écrire en Zarbi.";
pub const READ_FAILED: &str = "❌ Impossible de lire ta collection.";
pub const UNREACHABLE: &str = "❌ Les Zarbi ne répondent pas, réessaie dans un instant.";

/// Les lettres qui manquent (`missing`, triées), sur les `needed` du message.
pub fn missing(unown: &Species, missing: &[char], needed: usize) -> String {
    let names: Vec<String> = missing
        .iter()
        .map(|key| {
            let key = key.to_string();
            let name = unown
                .form(&key)
                .map_or_else(|| key.to_uppercase(), |form| form.name.to_owned());
            format!("**{name}**")
        })
        .collect();
    let count = |n: usize| format::number(i64::try_from(n).unwrap_or(i64::MAX));
    format!(
        "❌ Il te manque {} lettre{} de Zarbi pour ce message : {} (tu en as {} sur {}).",
        count(missing.len()),
        if missing.len() > 1 { "s" } else { "" },
        names.join(", "),
        count(needed - missing.len()),
        count(needed)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pokemon::species;

    fn shown(text: &str, per_line: usize) -> Vec<String> {
        lines(&words(text), per_line)
            .into_iter()
            .map(|line| line.into_iter().map(|c| c.unwrap_or('_')).collect())
            .collect()
    }

    #[test]
    fn a_word_that_does_not_fit_moves_down_and_a_long_one_is_cut() {
        assert_eq!(shown("ab cd ef", 5), ["ab_cd", "ef"]);
        assert_eq!(shown("a abcdefghij b", 4), ["a", "abcd", "efgh", "ij_b"]);
        assert_eq!(shown("abcd", 4), ["abcd"]);
        assert_eq!(shown("Ab cab", 4), ["ab", "cab"]);
    }

    #[test]
    fn emoji_lines_keep_the_layout() {
        let lines = vec![vec![Some(0), None, Some(1)], vec![Some(1)]];
        assert_eq!(
            emoji_lines(&lines, &["<:zarbi_a:1>", "<:zarbi_b:2>"]),
            "<:zarbi_a:1>\u{2003}\u{2003}<:zarbi_b:2>\n<:zarbi_b:2>"
        );
    }

    #[test]
    fn only_letters_count() {
        assert_eq!(words("  J'ai -- 3 POMMES!!  "), ["j", "ai", "pommes"]);
        assert_eq!(words("Ça, c'est Œdipe"), ["ca", "c", "est", "oedipe"]);
        assert!(
            words("Σ ж 😂").is_empty(),
            "pas de Zarbi pour les autres alphabets"
        );
        assert_eq!(words("ＡＢ ﬁn ᴬ"), ["ab", "fin", "a"]);
        assert_eq!(
            needed(&words(
                "J'adore manger du pain 😂 <:pikachu:123> <a:danse:456> <@42> <@!43> <@&44> <#7> \
                 <t:1700000000:R> </pk zarbis:8> <id:customize> 2026 !"
            )),
            "jadoremngupi".chars().collect()
        );
        assert_eq!(needed(&words("Cœur été")), "cotreu".chars().collect());
    }

    #[test]
    fn the_v1_refusals() {
        let config = UnownText {
            max_letters: 3,
            ..UnownText::default()
        };
        assert_eq!(check(&config, &words("😂 42 !")), Err(NO_LETTER.to_owned()));
        assert_eq!(
            check(&config, &words("aa aa")),
            Err("❌ Ton message a 4 lettres : 3 au plus.".to_owned())
        );
        let unown = species::unown().expect("Zarbi");
        assert_eq!(
            missing(unown, &['b', 'c', 'e', 'l', 's'], 6),
            "❌ Il te manque 5 lettres de Zarbi pour ce message : **B**, **C**, **E**, **L**, **S** \
             (tu en as 1 sur 6)."
        );
        assert_eq!(
            missing(unown, &['b'], 2),
            "❌ Il te manque 1 lettre de Zarbi pour ce message : **B** (tu en as 1 sur 2)."
        );
    }
}
