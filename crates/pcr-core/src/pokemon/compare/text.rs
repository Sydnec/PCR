//! Les textes de la comparaison, repris de la v1 (`buildCompareEmbed`, `buildPartnersEmbed`,
//! `buildNeedersEmbed`, `commands/pk/comparer.js`) : les renvois à `/pk comparer` et à l'option
//! `evolutions` deviennent ceux des boutons.

use std::fmt::Write as _;

use super::Match;
use crate::{format, pokemon::duplicates::Duplicate};

pub const SELF: &str = "❌ Tu ne peux pas te comparer à toi-même.";
pub const BOT: &str = "❌ Les bots ne collectionnent pas les Pokémon.";
pub const READ_FAILED: &str = "❌ Impossible de lire les collections.";
pub const RESERVE_NOTE: &str = "🧬 De chaque côté, ce qu'il faut garder pour les évolutions qui \
                                manquent au Pokédex est mis de côté. Ces Pokémon restent \
                                échangeables.";
pub const NOTHING_MORE: &str = "*Rien de plus sur cette page.*";
pub const FOOTER_KEYS: &str =
    "×n : combien peuvent partir · ✨ : un shiny fait partie de ceux qui peuvent partir";
pub const TO_CHOOSE: &str = "*à choisir*";
pub const PARTNERS_INTRO: &str = "Les dresseurs avec qui un échange **d'une espèce contre une \
                                  espèce** complète le Pokédex des deux. 🎁 : ce que tu peux leur \
                                  donner, 📥 : ce qu'ils peuvent te donner. Le détail : clic droit \
                                  › Comparer, ou le menu ci-dessous.";
pub const NOTHING_TO_OFFER: &str = "*Tu n'as aucun doublon à offrir pour l'instant : un échange \
                                    suppose d'avoir de quoi donner.*";
pub const NOBODY: &str = "*Personne n'a de quoi échanger avec toi pour l'instant.*";

fn plural(count: usize, one: &'static str, many: &'static str) -> &'static str {
    if count > 1 { many } else { one }
}

fn number(value: usize) -> String {
    format::number(i64::try_from(value).unwrap_or(i64::MAX))
}

/// Une ligne de ce qu'un dresseur peut céder : le numéro et le nom, combien peuvent partir, ✨ si un
/// shiny en fait partie — un shiny déverrouillé reste proposé, c'est le seul signal qu'il y en a un.
pub fn offer_line(number: &str, name: &str, entry: &Duplicate) -> String {
    let mut line = format!("`{number}` **{name}**");
    if entry.spare > 1 {
        let _ = write!(line, " ×{}", format::number(entry.spare));
    }
    let shiny = entry.free_shiny();
    if shiny > 0 {
        line.push_str(" ✨");
        if shiny > 1 {
            line.push_str(&format::number(shiny));
        }
    }
    line
}

/// Ce que dit une option d'un menu de la comparaison, sous le nom de l'espèce.
pub fn option_details(entry: &Duplicate) -> String {
    let spare = usize::try_from(entry.spare).unwrap_or(0);
    let mut text = format!(
        "{} peu{} partir",
        format::number(entry.spare),
        plural(spare, "t", "vent")
    );
    if entry.free_shiny() > 0 {
        text.push_str(" · ✨");
    }
    text
}

/// L'en-tête de la comparaison : combien d'échanges, ou pourquoi il n'y en a pas, dit sans désigner
/// personne par un pronom.
pub fn intro(found: &Match, partner: i64) -> String {
    if found.swaps > 0 {
        let s = plural(found.swaps, "", "s");
        return format!(
            "**{} échange{s} possible{s}** : une espèce contre une espèce, et les deux Pokédex y \
             gagnent.",
            number(found.swaps)
        );
    }
    if found.give.is_empty() && found.get.is_empty() {
        format!(
            "*Aucun échange possible : ni toi ni <@{partner}> n'avez de doublon qui manque à \
             l'autre.*"
        )
    } else if found.give.is_empty() {
        format!(
            "*Pas d'échange d'une espèce contre une espèce : <@{partner}> a de quoi compléter ton \
             Pokédex, mais tu n'as aucun doublon qui lui manque.*"
        )
    } else {
        format!(
            "*Pas d'échange d'une espèce contre une espèce : tu as de quoi compléter le Pokédex de \
             <@{partner}>, qui n'a aucun doublon qui te manque.*"
        )
    }
}

pub fn give_title(count: usize) -> String {
    format!("**🎁 Tu peux donner** ({})", number(count))
}

pub fn get_title(count: usize) -> String {
    format!("**📥 Tu peux recevoir** ({})", number(count))
}

pub fn nothing_to_give(partner: i64) -> String {
    format!("*Aucun de tes doublons ne manque à <@{partner}>.*")
}

pub fn nothing_to_get(partner: i64) -> String {
    format!("*<@{partner}> n'a aucun doublon qui te manque.*")
}

/// L'échange en cours de choix ; `None` d'un côté : à choisir.
pub fn chosen(mine: Option<&str>, theirs: Option<&str>) -> String {
    let name =
        |name: Option<&str>| name.map_or_else(|| TO_CHOOSE.to_owned(), |n| format!("**{n}**"));
    format!("**🤝 Échange choisi**\n{} ⇄ {}", name(mine), name(theirs))
}

pub fn compare_title(name: &str) -> String {
    format!("### 🔁 Échanges avec {name}")
}

pub fn page_footer(current: usize, pages: usize) -> String {
    format!("Page {}/{} · {FOOTER_KEYS}", current + 1, pages)
}

pub fn partner_line(user: i64, swaps: usize, give: usize, get: usize) -> String {
    format!(
        "<@{user}> · **{}** échange{} · 🎁 {} · 📥 {}",
        number(swaps),
        plural(swaps, "", "s"),
        number(give),
        number(get)
    )
}

pub fn list_footer(current: usize, pages: usize, total: usize) -> String {
    format!(
        "Page {}/{} · {} dresseur{}",
        current + 1,
        pages,
        number(total),
        plural(total, "", "s")
    )
}

pub fn needers_title(name: &str) -> String {
    format!("### 📥 Qui a besoin de {name}")
}

/// L'en-tête de « qui a besoin » : ce que je peux donner, ou rien.
pub fn needers_intro(name: &str, offer: Option<&Duplicate>) -> String {
    match offer {
        Some(offer) => {
            let shiny = offer.free_shiny() > 0;
            let mut text = format!(
                "Tu peux donner **{}** {name}{}. Voici ceux à qui il manque.",
                format::number(offer.spare),
                if shiny { " ✨" } else { "" }
            );
            if shiny {
                text.push_str("\n✨ : un shiny fait partie de ceux qui peuvent partir.");
            }
            text
        }
        None => format!(
            "Voici ceux à qui il manque un {name}. Tu n'en as pas en trop à leur donner : un \
             échange suppose d'avoir un doublon."
        ),
    }
}

pub fn everyone_has(name: &str) -> String {
    format!("*Tout le monde a déjà un {name}.*")
}

/// Une ligne de « qui a besoin » ; `back` : `None` sans rien à donner.
pub fn needer_line(user: i64, back: Option<usize>) -> String {
    match back {
        None => format!("<@{user}>"),
        Some(0) => format!("<@{user}> · rien à te donner en retour"),
        Some(back) => format!(
            "<@{user}> · peut te donner **{}** espèce{} en retour",
            number(back),
            plural(back, "", "s")
        ),
    }
}

pub const PROPOSE: &str = "Proposer cet échange";
pub const ONE_GONE: &str = "Un des deux Pokémon n'est plus disponible";
pub const NO_CHANNEL: &str = "❌ Salon introuvable.";

/// L'avis d'un choix qui n'est plus proposé, au-dessus de la comparaison réaffichée.
pub fn stale(what: &str) -> String {
    format!("⚠️ {what}. Choisis ton échange à nouveau.")
}

/// Le côté qui a cessé d'être proposé entre la comparaison et le clic.
pub fn stale_swap(mine: bool, theirs: bool, partner: i64) -> String {
    let what = match (mine, theirs) {
        (false, false) => "Ces deux Pokémon ne sont plus proposés".to_owned(),
        (true, _) => format!("<@{partner}> n'a plus ce Pokémon à donner"),
        (false, true) => "Tu n'as plus ce Pokémon à donner".to_owned(),
    };
    stale(&what)
}

pub fn duplicate_swap(partner: i64) -> String {
    format!("⏳ Tu as déjà proposé cet échange à <@{partner}> : il attend sa réponse.")
}

pub fn swap_sent(partner: i64, channel: u64) -> String {
    format!("✅ Offre envoyée à <@{partner}> dans <#{channel}>.")
}
