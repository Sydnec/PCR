//! Les textes des œufs, repris de la v1 (`eggs.js`, `commands/pk/oeuf.js`). Le jour d'un quota est
//! celui de Paris, comme partout en v2 : le refus donne l'heure où il revient plutôt que « minuit
//! UTC ».

use std::fmt::Write as _;

use crate::format;

pub const DISABLED: &str = "❌ Les œufs sont désactivés.";
pub const TWO_DITTOS: &str =
    "❌ Deux Métamorph ne pondent rien : il faut un parent de la famille du bébé.";
pub const MALE_AND_FEMALE: &str =
    "❌ Il faut un mâle et une femelle — ou un Métamorph à la place de l'un des deux.";
pub const ALREADY: &str =
    "❌ Tu couves déjà un œuf : il faut qu'il éclose avant d'en pondre un autre.";
pub const LAID: &str = "🥚 Un œuf ! Les deux parents ne pourront plus pondre.";
pub const FAILED: &str = "❌ Erreur base de données, aucun œuf n'a été pondu.";
pub const READ_FAILED: &str = "❌ Erreur base de données.";
/// Mon aventure › Œuf, sans œuf : comment en avoir un, en v2.
pub const NONE: &str = "Tu ne couves aucun œuf. Fais pondre un mâle et une femelle fertiles d'une \
                        famille qui a un bébé, ou l'un des deux et un Métamorph : bouton 🥚 Pondre \
                        de la fiche de l'un d'eux (`/pokemon` › Boîte).";
/// La fiche d'un parent sans partenaire possible dans la boîte.
pub const NO_PARTNER: &str = "❌ Aucun partenaire fertile pour ce parent.";

pub fn no_baby(name: &str, babies: &[&str]) -> String {
    let families = if babies.is_empty() {
        " Aucun bébé n'existe encore : les œufs arrivent avec la génération 2.".to_owned()
    } else {
        format!(" Seules les familles de {} pondent.", babies.join(", "))
    };
    format!("❌ **{name}** n'a pas de bébé, il ne pond pas.{families}")
}

pub fn not_same_family(father: &str, mother: &str) -> String {
    format!(
        "❌ **{father}** et **{mother}** ne sont pas de la même famille. Métamorph peut remplacer \
         l'un des deux."
    )
}

/// Le quota du jour atteint ; `next_day_s` : le prochain minuit de Paris, en secondes.
pub fn per_day_reached(laid: u32, per_day: u32, next_day_s: i64) -> String {
    let plural = if laid > 1 { "s" } else { "" };
    format!(
        "❌ Tu as déjà pondu {laid} œuf{plural} aujourd'hui sur {per_day} : reviens <t:{next_day_s}:R>."
    )
}

/// Un individu désigné qui a déjà pondu (ou n'est plus là).
pub fn sterile(id: i64) -> String {
    format!(
        "❌ Le Pokémon #{id} ne peut plus pondre : chaque Pokémon ne pond qu'une fois dans sa vie."
    )
}

/// Un groupe sans individu fertile.
pub fn no_fertile(name: &str) -> String {
    format!(
        "❌ Tu n'as pas de **{name}** fertile : chaque Pokémon ne pond qu'une fois dans sa vie."
    )
}

fn times(factor: f64) -> String {
    // Un facteur entier s'écrit sans décimales (« ×4 ») ; sinon à la française.
    if factor.fract() == 0.0 && factor < 1e15 {
        #[allow(clippy::cast_possible_truncation)] // Entier, et borné juste au-dessus.
        let whole = factor as i64;
        format!("×{}", format::number(whole))
    } else {
        format!("×{}", format!("{factor:.2}").replace('.', ","))
    }
}

/// Ce que montre un œuf en couvaison : le bébé, ses parents (noms affichés), l'échéance, les
/// messages qui restent, et les chances de shiny des parents et du charme.
#[derive(Debug, Clone, Copy)]
pub struct EggText<'a> {
    pub baby: &'a str,
    pub father: &'a str,
    pub mother: &'a str,
    pub hatch_at_ms: i64,
    pub messages_left: i64,
    pub shiny_parents: u8,
    pub parent_factor: f64,
    pub charm: f64,
}

pub fn egg(text: &EggText<'_>) -> String {
    let left = text.messages_left.max(0);
    let plural = if left > 1 { "s" } else { "" };
    let mut out = format!(
        "### 🥚 Ton œuf\nUn œuf de **{}**, pondu par **{}** et **{}**.\n\nIl éclora <t:{}:R>, ou \
         dans **{}** message{plural} de ta part — au premier des deux.",
        text.baby,
        text.father,
        text.mother,
        text.hatch_at_ms.div_euclid(1000),
        format::number(left),
    );
    if text.shiny_parents > 0 {
        let who = if text.shiny_parents > 1 {
            "Ses deux parents sont shiny"
        } else {
            "Un parent shiny"
        };
        let _ = write!(
            out,
            "\n\n✨ {who} : chances de shiny {}.",
            times(text.parent_factor)
        );
    }
    if text.charm > 1.0 {
        let _ = write!(
            out,
            "\n\n🌟 Ton Charme Chroma : chances de shiny {}",
            times(text.charm)
        );
        if text.shiny_parents > 0 {
            let _ = write!(out, ", {} en tout.", times(text.parent_factor * text.charm));
        } else {
            out.push('.');
        }
    }
    out
}

/// L'annonce d'une éclosion dans le salon des apparitions : la mention n'est pas dans le titre.
pub fn hatched(user: i64, name: &str, shiny: bool) -> String {
    let shiny = if shiny { "\nEt il brille… ✨" } else { "" };
    format!("### 🐣 Un œuf a éclos !\n<@{user}> accueille **{name}** !{shiny}")
}

/// Une option du menu des partenaires : « Raichu ♀ ×2 — donne Pichu ».
pub fn partner_option(name: &str, count: i64, baby: Option<&str>) -> String {
    let gives = baby.map_or_else(
        || "remplace n'importe quel parent".to_owned(),
        |baby| format!("donne {baby}"),
    );
    format!("{name} ×{} — {gives}", format::number(count))
}

/// Le choix du partenaire, sous la fiche d'un parent (propre à la v2 : la v1 nommait les deux parents
/// dans `/pk oeuf pondre`).
pub fn partner_prompt(label: &str) -> String {
    format!(
        "### 🥚 Pondre\nAvec qui **{label}** pondra-t-il ? Le plus récent du groupe choisi pondra, \
         et les deux parents deviendront stériles."
    )
}
