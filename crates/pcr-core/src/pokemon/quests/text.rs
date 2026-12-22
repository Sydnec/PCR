//! Les textes des quêtes, les mêmes sur Discord et sur le site.

use super::{super::items, Kind, Quest, Reward};
use crate::{config::Pokemon, format};

/// La quête en une phrase : « Capture 2 Pokémon ».
pub fn text(quest: &Quest) -> String {
    let n = format::number(i64::from(quest.target));
    let s = if quest.target > 1 { "s" } else { "" };
    match quest.kind {
        Kind::Throws => format!("Lance {n} ball{s} sur les Pokémon du salon"),
        Kind::Lottery => "Tente ta chance à la loterie".to_owned(),
        Kind::Fishing => format!("Lance ta ligne {n} fois à la pêche"),
        Kind::Captures => format!("Capture {n} Pokémon"),
        Kind::Typed => format!(
            "Capture {n} Pokémon de type {}",
            quest.param.as_deref().unwrap_or("?")
        ),
        Kind::Evolution => format!("Fais évoluer {n} Pokémon"),
        Kind::Lay if quest.target > 1 => format!("Fais pondre {n} œufs"),
        Kind::Lay => "Fais pondre un œuf".to_owned(),
        Kind::DailyQuests => format!("Termine {n} quête{s} du jour"),
        Kind::Safari => format!("Capture {n} Pokémon au parc safari"),
        Kind::NewSpecies => {
            let noun = if quest.target > 1 {
                "nouvelles espèces"
            } else {
                "nouvelle espèce"
            };
            format!("Capture {n} {noun}, ou un shiny")
        }
        Kind::Rare => format!("Capture {n} Pokémon rare{s} ou mieux"),
        Kind::Hatch if quest.target > 1 => format!("Fais éclore {n} œufs"),
        Kind::Hatch => "Fais éclore un œuf".to_owned(),
        Kind::Bonus => "Bonus : termine toutes les quêtes".to_owned(),
    }
}

/// Une récompense en toutes lettres : « 2× <emoji> Poké Ball + 1× … ». Un objet retiré du catalogue
/// depuis le tirage est omis : il ne serait pas donné.
pub fn reward_text(config: &Pokemon, reward: &Reward) -> String {
    reward
        .iter()
        .filter_map(|(key, quantity)| {
            let (emoji, label) = items::get(config, key)
                .map(|item| (item.emoji, item.label))
                .or_else(|| {
                    config
                        .capture
                        .special_balls
                        .entries()
                        .into_iter()
                        .find(|(ball, _)| ball == key)
                        .map(|(_, ball)| (ball.emoji.as_str(), ball.label.as_str()))
                })?;
            Some(format!("{quantity}× {emoji} {label}"))
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

pub const TITLE: &str = "📜 Quêtes";
pub const CLOSED: &str = "❌ Les quêtes sont fermées.";
pub const NOTHING: &str = "❌ Tu n'as aucune récompense de quête à réclamer pour l'instant.";
/// Une panne : la transaction a été annulée.
pub const FAILED: &str = "❌ Erreur base de données, tes récompenses t'attendent toujours.";
pub const LATE: &str = "À réclamer de la période précédente";
/// Le bouton de l'annonce, qui ouvre en privé les quêtes de celui qui clique.
pub const OPEN: &str = "📜 Mes quêtes";

/// L'annonce des quêtes d'une période, les mêmes pour tous : chacune et sa récompense, puis le temps
/// qui reste (`ends_at`, en secondes Unix).
pub fn announcement(config: &Pokemon, quests: &[Quest], ends_at: i64) -> String {
    let mut lines: Vec<String> = quests
        .iter()
        .map(|quest| {
            format!(
                "▫️ {}\n-# {}",
                text(quest),
                reward_text(config, &quest.reward)
            )
        })
        .collect();
    lines.push(format!("\nFin <t:{ends_at}:R>"));
    lines.join("\n")
}

/// Le rappel de `/solde`, à soi seulement.
pub fn reminder(count: usize) -> String {
    if count > 1 {
        format!("📜 {count} récompenses de quêtes t'attendent : `/pokemon` › Quêtes")
    } else {
        "📜 Une récompense de quête t'attend : `/pokemon` › Quêtes".to_owned()
    }
}
