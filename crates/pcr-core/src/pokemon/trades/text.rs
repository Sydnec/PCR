//! Les textes des échanges, repris de la v1 (`buildTradeEmbed`, `shortageReason`, `capReason`,
//! `handleTradeButton`) : l'embed devient un panneau, les renvois à `/pk` deviennent les boutons.

use super::{Creature, Side, Status, Trade, describe};
use crate::{config::Pokemon, format, pokemon::items};

pub const NOT_FOUND: &str = "❌ Échange introuvable.";
pub const ALREADY: &str = "❌ Cet échange a déjà été traité.";
pub const ONLY_AUTHOR: &str = "❌ Seul l'auteur de l'offre peut l'annuler.";
pub const OWN_OFFER: &str = "❌ C'est ta propre offre : tu peux seulement l'annuler.";
pub const NO_DECLINE: &str = "❌ Une offre ouverte à tous ne se refuse pas : laisse-la à d'autres.";
pub const NOT_FOR_YOU: &str = "❌ Cet échange ne t'est pas destiné.";
pub const OPEN_CHOICE: &str = "❌ Cette offre est à ton choix : propose d'abord ce que tu donnes \
                               (« Faire une proposition »).";
pub const PICK_LIST: &str = "❌ Choisis un Pokémon dans la liste.";
pub const READ_FAILED: &str = "❌ Erreur base de données.";
pub const DUPLICATE: &str = "❌ Tu as déjà proposé cet échange : il attend encore sa réponse.";
pub const DONE: &str = "✅ Échange effectué.";
pub const EXPIRED: &str = "⌛ Cette offre a expiré.";
pub const COUNTER_LABEL: &str = "Contre-offre";
pub const PROPOSAL_LABEL: &str = "Faire une proposition";
pub const FAILED_NOTE: &str = "Un des deux côtés n'était plus disponible.";

/// Titre et couleur d'un statut.
pub fn title(status: Status) -> (&'static str, u32) {
    match status {
        Status::Pending => ("🔄 Proposition d'échange", 0x58_65_f2),
        Status::Accepted => ("✅ Échange effectué", 0x57_f2_87),
        Status::Declined => ("❌ Échange refusé", 0xed_42_45),
        Status::Cancelled => ("🚫 Échange annulé", 0x4f_54_5c),
        Status::Expired => ("⌛ Échange expiré", 0x4f_54_5c),
        Status::Countered => ("↩️ Contre-offre", 0xfe_e7_5c),
        Status::Settled => ("🤝 Conclu par une contre-offre", 0x57_f2_87),
        Status::Failed => ("⚠️ Échange impossible", 0xed_42_45),
    }
}

fn plural(count: i64) -> &'static str {
    if count > 1 { "s" } else { "" }
}

/// Un côté tel qu'on le lit. Un Pokémon demandé sans individu est celui que le destinataire
/// choisira : « un Roucool ».
pub fn side_text(config: &Pokemon, side: &Side, requested: bool) -> String {
    match side {
        Side::Points(points) => format!("{} point{}", format::number(*points), plural(*points)),
        Side::Item { key, quantity } => {
            let name = items::get(config, key).map_or_else(
                || key.clone(),
                |item| format!("{} {}", item.emoji, item.label),
            );
            format!("{name} ×{}", format::number(*quantity))
        }
        Side::Pokemon(creature) if requested && creature.pokemon.is_none() => {
            crate::pokemon::species::get(creature.species)
                .map_or_else(|| "?".to_owned(), |species| format!("un {}", species.name))
        }
        Side::Pokemon(creature) => describe(creature),
        Side::Open => "ce qu'il voudra".to_owned(),
    }
}

/// La phrase de l'offre. Un côté à zéro point est un cadeau : on le dit comme tel. Une offre
/// ouverte à tous se lit sans destinataire tant que personne ne l'a prise, et encore conclue par
/// une contre-offre : ce n'est pas elle qui a été échangée.
pub fn sentence(config: &Pokemon, trade: &Trade) -> String {
    let from = trade.from;
    let given = side_text(config, &trade.offer, false);
    let asked = side_text(config, &trade.request, true);
    let open = matches!(trade.request, Side::Open);
    let anyone = trade.open_offer && (trade.to.is_none() || trade.status == Status::Settled);
    if anyone {
        return if open {
            format!("<@{from}> propose **{given}** à qui le veut, contre ce qu'on lui proposera.")
        } else if trade.request.is_nothing() {
            format!("<@{from}> offre **{given}** au premier qui le veut.")
        } else if trade.offer.is_nothing() {
            format!("<@{from}> demande **{asked}** à qui l'a, sans rien donner en retour.")
        } else {
            format!("<@{from}> propose **{given}**\ncontre **{asked}**, au premier qui accepte.")
        };
    }
    let to = trade.to.unwrap_or_default();
    let choice = if trade.needs_choice() {
        ", à son choix"
    } else {
        ""
    };
    if open {
        format!("<@{from}> propose **{given}** à <@{to}>, contre ce qu'il voudra.")
    } else if trade.request.is_nothing() {
        format!("<@{from}> offre **{given}** à <@{to}>.")
    } else if trade.offer.is_nothing() {
        format!("<@{from}> demande **{asked}** à <@{to}>{choice}, sans rien donner en retour.")
    } else {
        format!("<@{from}> propose **{given}**\ncontre **{asked}** de <@{to}>{choice}.")
    }
}

/// Ce qui suit la phrase selon le statut.
pub fn status_line(trade: &Trade) -> Option<String> {
    let to = trade.to.unwrap_or_default();
    match trade.status {
        Status::Countered => Some(format!("↩️ Contre-offre de <@{to}>.")),
        Status::Settled => Some(format!("🤝 Conclu avec <@{to}> par une contre-offre.")),
        Status::Failed => Some(format!("**Raison**\n{FAILED_NOTE}")),
        _ => None,
    }
}

/// L'évolution gratuite qu'un échange promet (« pourra évoluer gratuitement en … »).
pub fn free_evolution_line(source: &str, target: &str, receiver: Option<i64>) -> String {
    let at = receiver.map_or_else(
        || "chez qui le recevra".to_owned(),
        |to| format!("chez <@{to}>"),
    );
    format!(
        "**{source}** pourra évoluer gratuitement en **{target}** {at}, depuis sa fiche (✨ Évoluer)."
    )
}

/// Le pied d'une offre en cours.
pub fn footer(trade: &Trade) -> String {
    let mut text = trade
        .counter_of
        .map(|id| format!("Contre-offre à l'échange #{id}. "))
        .unwrap_or_default();
    text.push_str(if trade.is_open_to_all() {
        if matches!(trade.request, Side::Open) {
            "Ouverte à tous : chacun peut faire sa proposition."
        } else {
            "Ouverte à tous : le premier qui accepte l'emporte, chacun peut contre-proposer."
        }
    } else {
        "Seul le destinataire peut répondre."
    });
    text
}

/// Ce qui manque à un côté, avec les chiffres.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shortage {
    Points { have: i64, need: i64 },
    Item { label: String, have: i64, need: i64 },
    Pokemon,
}

/// Pourquoi un côté ne peut plus partir, dit à celui qui accepte ; `mine` : c'est son côté à lui.
pub fn shortage(shortage: &Shortage, mine: bool) -> String {
    let (who, verb, pronoun, has) = if mine {
        ("Tu", "as", "tu", "as")
    } else {
        ("L'initiateur", "a", "il", "a")
    };
    match shortage {
        Shortage::Points { have, need } => format!(
            "❌ {who} n'{verb} plus assez de points : {pronoun} en {has} {}, il en faut {}.",
            format::number(*have),
            format::number(*need)
        ),
        Shortage::Item { label, have, need } => format!(
            "❌ {who} n'{verb} plus assez de {label} : {pronoun} en {has} {}, il en faut {}.",
            format::number(*have),
            format::number(*need)
        ),
        Shortage::Pokemon if mine => "❌ Le Pokémon demandé n'est plus disponible : il est parti, \
                                      verrouillé, ou c'est ton dernier de son espèce."
            .to_owned(),
        Shortage::Pokemon => "❌ Le Pokémon proposé n'est plus disponible : il est parti, \
                              verrouillé, ou c'est le dernier de son espèce chez l'initiateur."
            .to_owned(),
    }
}

/// Un objet plafonné que l'échange ferait dépasser chez son receveur.
pub fn capped(mine: bool, held: i64, label: &str, cap: i64) -> String {
    format!(
        "❌ {} déjà {} {label}, et on n'en garde pas plus de {} : l'échange ne passe pas.",
        if mine { "Tu as" } else { "L'initiateur a" },
        format::number(held),
        format::number(cap)
    )
}

/// Le destinataire n'a aucun individu de l'espèce demandée à donner.
pub fn nothing_to_pick(name: &str) -> String {
    format!("❌ Tu n'as aucun {name} à donner : ils sont verrouillés, ou il ne t'en reste qu'un.")
}

pub fn pick_prompt(name: &str) -> String {
    format!("🎯 Quel **{name}** donnes-tu ?")
}

pub fn pick_placeholder(name: &str) -> String {
    format!("Choisis le {name} que tu donnes")
}

/// Une option du menu du destinataire.
pub fn pick_option(creature: &Creature) -> String {
    describe(creature)
}
