//! La boîte d'un dresseur et la fiche de chacun de ses Pokémon : ce qui distingue un individu (ball
//! ou origine, date d'arrivée, fertilité, verrou, vitrine, surnom), le verrou et le surnom, avec les
//! textes de la v1 (`/pk boite`, `/pk verrou`, `/pk renommer`), et les boutons des panneaux `pk:box…`.
//!
//! Le Pokédex compte des espèces ; la boîte regarde des individus. Le surnom suit les règles du site
//! (`renamePokemon` en v1) : une seule fonction le nettoie, pour Discord comme pour le site.

use jiff::Timestamp;

use super::{species::Species, throw};
use crate::{clock, config::Pokemon};

mod button;
pub mod layout;
pub mod many;
pub use button::Button;

/// Le surnom saisi, nettoyé : `None` le retire. `cut` : la limite a rogné la saisie, et la réponse le
/// dit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nickname {
    pub value: Option<String>,
    pub cut: bool,
}

/// Les blancs de JavaScript (`\s`) : ceux de Unicode, plus l'indicateur d'ordre des octets qu'un
/// copier-coller traîne parfois.
fn is_blank(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

/// Un surnom propre : les caractères de contrôle deviennent des espaces, les blancs se résument à un
/// espace, rien devant ni derrière, et pas plus de `max` caractères. Vide, il vaut « pas de surnom ».
pub fn clean_nickname(input: &str, max: u32) -> Nickname {
    let mut text = String::with_capacity(input.len());
    for c in input.chars() {
        let c = if c.is_control() { ' ' } else { c };
        if is_blank(c) {
            if !text.is_empty() && !text.ends_with(' ') {
                text.push(' ');
            }
        } else {
            text.push(c);
        }
    }
    let text = text.trim_end();
    let max = usize::try_from(max.max(1)).unwrap_or(usize::MAX);
    let kept: String = text.chars().take(max).collect();
    Nickname {
        cut: text.chars().count() > max,
        value: (!kept.is_empty()).then_some(kept),
    }
}

/// D'où vient un individu quand sa ball ne suffit pas à le dire.
fn origin_label(origin: &str) -> Option<&'static str> {
    match origin {
        "oeuf" => Some("éclos d'un œuf"),
        "evolution" => Some("obtenu par évolution"),
        "starter" => Some("starter de génération"),
        "migration" => Some("ball inconnue"),
        _ => None,
    }
}

/// La ball d'un individu telle qu'on la montre (« 🔴 Poké Ball »), d'après la config : changer
/// l'emoji d'une ball suffit ici aussi. Une ball de la boutique s'affiche même si sa génération a
/// été refermée depuis : c'est bien avec elle qu'il a été attrapé.
pub fn ball(config: &Pokemon, key: &str) -> Option<(String, String)> {
    if key == "safari" {
        let ball = &config.safari.ball;
        return Some((ball.emoji.clone(), ball.label.clone()));
    }
    throw::ball(config, u8::MAX, key).map(|ball| (ball.emoji.to_owned(), ball.label.to_owned()))
}

/// D'où vient un individu : sa ball, ou à défaut son origine (« — » si rien ne le dit).
pub fn provenance(config: &Pokemon, ball_key: Option<&str>, origin: &str) -> String {
    match ball_key.and_then(|key| ball(config, key)) {
        Some((emoji, label)) => format!("{emoji} {label}"),
        None => origin_label(origin).unwrap_or("—").to_owned(),
    }
}

/// La date d'arrivée, jour de Paris : « 05/11/2026 ».
pub fn short_date(obtained_ms: i64) -> String {
    let Ok(at) = Timestamp::from_millisecond(obtained_ms) else {
        return "—".to_owned();
    };
    let date = clock::paris_date(at);
    format!("{:02}/{:02}/{}", date.day(), date.month(), date.year())
}

/// Un individu reçu en échange (origine `echange`).
pub const TRADED: &str = "echange";

/// Le nom d'un individu dans les réponses : « #123 Roucool ♂ ».
pub fn label(id: i64, name: &str) -> String {
    format!("#{id} {name}")
}

/// `/pk verrou` : le verrou posé ou retiré.
pub fn lock_text(label: &str, locked: bool) -> String {
    if locked {
        format!(
            "🛡️ **{label}** est verrouillé : il ne sera ni revendu, ni échangé, ni sacrifié. Il peut \
             encore évoluer, après confirmation, et pondre."
        )
    } else {
        format!("🔓 **{label}** est déverrouillé : il peut être revendu, échangé ou sacrifié.")
    }
}

/// Le verrou d'un Pokémon qui a quitté la boîte entre-temps.
pub fn lock_gone(id: i64) -> String {
    format!("❌ Le Pokémon #{id} n'est plus dans ta boîte.")
}

/// Le surnom d'un Pokémon qui n'est pas (ou plus) à celui qui le renomme.
pub fn rename_refused(id: i64) -> String {
    format!("❌ Le Pokémon #{id} n'est pas à toi.")
}

/// La fiche d'un Pokémon qui n'est pas dans la boîte regardée.
pub fn not_in_box(id: i64) -> String {
    format!("❌ Le Pokémon #{id} n'est pas dans cette boîte.")
}

/// `/pk renommer` : le nouveau surnom, ou son retrait, avec l'ancien pour pouvoir le remettre.
/// `nickname` et `before` arrivent échappés : ils sont saisis par les dresseurs.
pub fn rename_text(
    label: &str,
    nickname: Option<&str>,
    before: Option<&str>,
    cut_at: Option<u32>,
) -> String {
    let before = before.map_or_else(String::new, |old| format!(" (avant : **{old}**)"));
    match nickname {
        Some(nickname) => {
            let cut =
                cut_at.map_or_else(String::new, |max| format!(" ✂️ Rogné à {max} caractères."));
            format!("✅ **{label}** s'appelle désormais **{nickname}**.{before}{cut}")
        }
        None => format!("✅ **{label}** n'a plus de surnom.{before}"),
    }
}

/// L'espèce qui filtre une boîte, lue dans un `custom_id` (0 : toutes).
pub fn filter_species(id: u16) -> Option<&'static Species> {
    (id != 0).then(|| super::species::get(id)).flatten()
}

#[cfg(test)]
mod tests;
