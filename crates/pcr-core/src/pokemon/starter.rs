//! Le starter de génération (`/pk starter` en v1, Mon aventure › Starter en v2). À l'ouverture d'une
//! génération qui en prévoit (`pokemon.starters.choices`), chaque dresseur en choisit un parmi trois,
//! une fois, définitivement : il reçoit tout de suite son stade 1. Compléter ensuite le Pokédex de la
//! génération, hors légendaires comme pour le Charme Chroma, lui donne les évolutions de son starter
//! par paliers, puis le stade 1 en shiny.
//!
//! Ici les règles : paliers nettoyés, starters proposés, lignée, progression, paliers dus, textes de
//! la v1 et boutons du panneau.

use std::{collections::BTreeSet, fmt::Write as _};

use super::{
    charms, generation,
    species::{self, Species},
};
use crate::{config::Pokemon, format, ids};

/// Un palier de Pokédex et ce qu'il donne : le stade `stage` de la lignée du starter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tier {
    pub percent: u32,
    pub stage: u8,
    pub shiny: bool,
}

/// Les paliers de la config, triés et nettoyés : un réglage à chaud ne passe pas par des bornes. Un
/// palier sans stade donnerait une seconde copie du stade 1 par erreur, un pourcentage nul ou
/// au-delà de 100 serait dû tout de suite ou jamais, et deux paliers au même pourcentage ne se
/// revendiquent qu'une fois (le premier l'emporte).
pub fn tiers(config: &Pokemon) -> Vec<Tier> {
    let mut seen = BTreeSet::new();
    let mut tiers: Vec<Tier> = config
        .starters
        .rewards
        .iter()
        .filter(|tier| tier.stage >= 1 && (1..=100).contains(&tier.percent))
        .filter(|tier| seen.insert(tier.percent))
        .map(|tier| Tier {
            percent: tier.percent,
            stage: tier.stage,
            shiny: tier.shiny,
        })
        .collect();
    tiers.sort_by_key(|tier| tier.percent);
    tiers
}

/// Les starters proposés pour une génération, ceux de la config qui existent dans les données.
/// Vide : la génération n'a pas de choix.
pub fn choices(config: &Pokemon, generation: u8) -> Vec<&'static Species> {
    config
        .starters
        .choices
        .get(&generation)
        .map(|ids| ids.iter().filter_map(|id| species::get(*id)).collect())
        .unwrap_or_default()
}

/// Les générations ouvertes qui proposent un choix, dans l'ordre.
pub fn generations(config: &Pokemon, active: u8) -> Vec<u8> {
    config
        .starters
        .choices
        .keys()
        .copied()
        .filter(|generation| (1..=active).contains(generation))
        .filter(|generation| !choices(config, *generation).is_empty())
        .collect()
}

/// La prochaine génération, encore fermée, qui proposera un starter : pour dire quand le choix arrive.
pub fn next_generation(config: &Pokemon, active: u8) -> Option<u8> {
    config
        .starters
        .choices
        .keys()
        .copied()
        .find(|generation| *generation > active && !choices(config, *generation).is_empty())
}

/// La génération ouverte dont `species` est un des starters proposés : le choix se retrouve depuis
/// l'espèce seule, que porte le bouton de confirmation.
pub fn generation_of(config: &Pokemon, active: u8, species: u16) -> Option<u8> {
    generations(config, active).into_iter().find(|generation| {
        choices(config, *generation)
            .iter()
            .any(|choice| choice.id == species)
    })
}

/// L'espèce de la lignée d'un starter au stade `stage` (1 : lui-même), lue sur les données brutes :
/// le rang dans une lignée ne dépend pas de l'ouverture du jeu. `None` si la lignée est plus courte.
pub fn lineage_at(starter: &'static Species, stage: u8) -> Option<&'static Species> {
    let mut current = starter;
    for _ in 1..stage {
        current = species::get(*current.evolves_into.first()?)?;
    }
    Some(current)
}

/// Où en est le Pokédex d'une génération : les espèces possédées sur celles qui comptent (hors
/// légendaires), la mesure du Charme Chroma.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub have: usize,
    pub total: usize,
}

impl Progress {
    pub fn of(generation: u8, owned: &BTreeSet<u16>) -> Self {
        let mut progress = Self { have: 0, total: 0 };
        for species in charms::required(generation) {
            progress.total += 1;
            if owned.contains(&species.id) {
                progress.have += 1;
            }
        }
        progress
    }

    /// Un palier est atteint quand `percent` % du Pokédex est possédé. Sans espèce à compter, rien ne
    /// l'est : un Pokédex vide de sens ne récompense personne.
    pub fn reached(self, percent: u32) -> bool {
        let have = u64::try_from(self.have).unwrap_or(u64::MAX);
        let total = u64::try_from(self.total).unwrap_or(u64::MAX);
        total > 0 && have.saturating_mul(100) >= u64::from(percent).saturating_mul(total)
    }

    /// Le pourcentage affiché, arrondi par défaut.
    pub fn percent(self) -> usize {
        (self.have * 100).checked_div(self.total).unwrap_or(0)
    }
}

/// Les paliers atteints et pas encore donnés.
pub fn due(tiers: &[Tier], progress: Progress, given: &BTreeSet<u32>) -> Vec<Tier> {
    tiers
        .iter()
        .filter(|tier| !given.contains(&tier.percent) && progress.reached(tier.percent))
        .copied()
        .collect()
}

/// L'état d'un palier dans le panneau : reçu, atteint (en route), à venir.
pub fn tier_mark(given: bool, reached: bool) -> &'static str {
    if given {
        "✅"
    } else if reached {
        "⏳"
    } else {
        "·"
    }
}

/// Le nom d'une récompense, avec sa marque shiny.
pub fn reward_name(species: &Species, shiny: bool) -> String {
    if shiny {
        format!("{} ✨", species.name)
    } else {
        species.name.to_owned()
    }
}

/// Aucune génération ouverte ne propose de starter.
pub fn none_open(config: &Pokemon, active: u8) -> String {
    match next_generation(config, active) {
        Some(generation) => format!(
            "Aucune génération ouverte ne propose de starter pour l'instant : le choix arrive avec \
             la {} génération.",
            generation::ordinal(generation)
        ),
        None => "Aucune génération ouverte ne propose de starter pour l'instant.".to_owned(),
    }
}

pub const NOT_OFFERED: &str = "❌ Ce starter n'est plus proposé.";
/// Une panne : la transaction a été annulée, rien n'est parti.
pub const FAILED: &str = "❌ Erreur base de données : rien n'a été donné, tu peux réessayer.";
pub const READ_FAILED: &str = "❌ Erreur base de données.";

/// Le choix est déjà fait pour cette génération.
pub fn already_chosen(name: &str, generation: u8) -> String {
    format!(
        "❌ Tu as déjà choisi **{name}** pour la {} génération : le choix est définitif.",
        generation::ordinal(generation)
    )
}

/// La question de la confirmation.
pub fn confirm(name: &str, generation: u8) -> String {
    format!(
        "Tu choisis **{name}** comme starter de la {} génération ? Tu le reçois tout de suite, et \
         **le choix est définitif**.",
        generation::ordinal(generation)
    )
}

/// Le choix fait, avec les paliers que le Pokédex avait déjà atteints (`(nom, shiny, %)`).
pub fn chosen(name: &str, generation: u8, rewards: &[(&str, bool, u32)]) -> String {
    let mut text = format!(
        "✅ **{name}** rejoint ta boîte : c'est ton starter de la {} génération.",
        generation::ordinal(generation)
    );
    if !rewards.is_empty() {
        let list: Vec<String> = rewards
            .iter()
            .map(|(name, shiny, percent)| {
                format!(
                    "**{}{}** ({percent} %)",
                    name,
                    if *shiny { " ✨" } else { "" }
                )
            })
            .collect();
        let _ = write!(
            text,
            "\n🎁 Ton Pokédex avait déjà atteint des paliers : {}.",
            list.join(", ")
        );
    }
    text
}

/// L'annonce d'un palier dans le salon des apparitions : le dresseur y est mentionné.
pub fn announcement(user: i64, generation: u8, percent: u32, name: &str, shiny: bool) -> String {
    format!(
        "🌱 <@{user}> atteint **{percent} %** du Pokédex de la {} génération, hors légendaires, et \
         reçoit **{name}{}**, de la lignée de son starter !",
        generation::ordinal(generation),
        if shiny { " ✨ shiny" } else { "" }
    )
}

/// La ligne de progression d'un starter choisi.
pub fn progress_line(progress: Progress) -> String {
    let count = |n: usize| format::number(i64::try_from(n).unwrap_or(i64::MAX));
    format!(
        "Pokédex de la génération, hors légendaires : **{}** / {} ({} %)",
        count(progress.have),
        count(progress.total),
        progress.percent()
    )
}

/// Les boutons du panneau du starter. Ils agissent pour celui qui clique, et l'espèce se revalide
/// (le panneau a pu rester ouvert, la génération se refermer, le choix se faire ailleurs).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// `pk:st` : où en est le dresseur (et l'annulation d'une confirmation).
    Status,
    /// `pk:stp|<espèce>` : la confirmation d'un choix.
    Pick { species: u16 },
    /// `pk:sto|<espèce>` : le choix confirmé (`poke_starter_ok` en v1).
    Confirm { species: u16 },
}

impl Button {
    pub fn parse(custom_id: &str) -> Option<Self> {
        let parsed = ids::Parsed::new(custom_id);
        let species = || parsed.id(0).and_then(|id| u16::try_from(id).ok());
        match parsed.action {
            "pk:st" => Some(Self::Status),
            "pk:stp" => Some(Self::Pick {
                species: species()?,
            }),
            "pk:sto" => Some(Self::Confirm {
                species: species()?,
            }),
            _ => None,
        }
    }

    pub fn encode(self) -> String {
        match self {
            Self::Status => "pk:st".to_owned(),
            Self::Pick { species } => ids::encode("pk:stp", &[&species]),
            Self::Confirm { species } => ids::encode("pk:sto", &[&species]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::StarterReward;

    fn named(name: &str) -> &'static Species {
        species::all_data()
            .iter()
            .find(|s| s.name == name)
            .expect("species")
    }

    #[test]
    fn tiers_are_cleaned_and_sorted() {
        let mut config = Pokemon::default();
        assert_eq!(
            tiers(&config)
                .iter()
                .map(|t| (t.percent, t.stage, t.shiny))
                .collect::<Vec<_>>(),
            [(33, 2, false), (66, 3, false), (100, 1, true)]
        );
        config.starters.rewards = vec![
            StarterReward {
                percent: 50,
                stage: 3,
                shiny: false,
            },
            StarterReward {
                percent: 0,
                stage: 2,
                shiny: false,
            },
            StarterReward {
                percent: 101,
                stage: 2,
                shiny: false,
            },
            StarterReward {
                percent: 20,
                stage: 0,
                shiny: false,
            },
            StarterReward {
                percent: 10,
                stage: 2,
                shiny: false,
            },
            StarterReward {
                percent: 50,
                stage: 2,
                shiny: true,
            },
        ];
        assert_eq!(
            tiers(&config)
                .iter()
                .map(|t| (t.percent, t.stage, t.shiny))
                .collect::<Vec<_>>(),
            [(10, 2, false), (50, 3, false)]
        );
    }

    #[test]
    fn the_second_generation_offers_its_three_starters_once_open() {
        let config = Pokemon::default();
        assert!(generations(&config, 1).is_empty());
        assert_eq!(generations(&config, 2), [2]);
        let names: Vec<&str> = choices(&config, 2).iter().map(|s| s.name).collect();
        assert_eq!(names, ["Germignon", "Héricendre", "Kaiminus"]);
        assert_eq!(generation_of(&config, 2, 155), Some(2));
        assert_eq!(generation_of(&config, 1, 155), None, "génération fermée");
        assert_eq!(
            generation_of(&config, 2, 1),
            None,
            "Bulbizarre n'est pas proposé"
        );
        assert_eq!(next_generation(&config, 1), Some(2));
        assert_eq!(next_generation(&config, 2), Some(3));
        assert_eq!(
            none_open(&config, 1),
            "Aucune génération ouverte ne propose de starter pour l'instant : le choix arrive avec \
             la 2e génération."
        );
    }

    #[test]
    fn the_third_generation_offers_its_own_starters_next_to_the_second() {
        let config = Pokemon::default();
        assert_eq!(generations(&config, 3), [2, 3]);
        let names: Vec<&str> = choices(&config, 3).iter().map(|s| s.name).collect();
        assert_eq!(names, ["Arcko", "Poussifeu", "Gobou"]);
        assert_eq!(generation_of(&config, 3, 255), Some(3));
        assert_eq!(generation_of(&config, 2, 255), None, "génération fermée");
        assert_eq!(next_generation(&config, 3), None);
    }

    #[test]
    fn the_lineage_gives_each_stage() {
        let chikorita = named("Germignon");
        assert_eq!(lineage_at(chikorita, 1).map(|s| s.name), Some("Germignon"));
        assert_eq!(lineage_at(chikorita, 2).map(|s| s.name), Some("Macronium"));
        assert_eq!(lineage_at(chikorita, 3).map(|s| s.name), Some("Méganium"));
        assert_eq!(lineage_at(chikorita, 4), None);
    }

    #[test]
    fn a_tier_is_due_once_reached_and_not_yet_given() {
        // 94 espèces à compter en 2e génération : 33 % en demandent 32 (31,02), 66 % 63 (62,04).
        let required: Vec<u16> = charms::required(2).map(|s| s.id).collect();
        let owned = |n: usize| required.iter().take(n).copied().collect::<BTreeSet<u16>>();
        let tiers = tiers(&Pokemon::default());
        let percents = |progress, given: &BTreeSet<u32>| {
            due(&tiers, progress, given)
                .iter()
                .map(|t| t.percent)
                .collect::<Vec<_>>()
        };
        let none = BTreeSet::new();
        assert_eq!(Progress::of(2, &owned(31)).total, 94);
        assert!(percents(Progress::of(2, &owned(31)), &none).is_empty());
        assert_eq!(percents(Progress::of(2, &owned(32)), &none), [33]);
        assert_eq!(percents(Progress::of(2, &owned(63)), &none), [33, 66]);
        assert_eq!(
            percents(Progress::of(2, &owned(94)), &BTreeSet::from([33])),
            [66, 100]
        );
        assert_eq!(Progress::of(2, &owned(63)).percent(), 67);
        let empty = Progress { have: 0, total: 0 };
        assert!(!empty.reached(1));
        assert_eq!(empty.percent(), 0);
    }

    #[test]
    fn texts_follow_the_v1() {
        assert_eq!(
            chosen(
                "Héricendre",
                2,
                &[("Feurisson", false, 33), ("Héricendre", true, 100)]
            ),
            "✅ **Héricendre** rejoint ta boîte : c'est ton starter de la 2e génération.\n🎁 Ton \
             Pokédex avait déjà atteint des paliers : **Feurisson** (33 %), **Héricendre ✨** (100 %)."
        );
        assert_eq!(
            announcement(42, 2, 100, "Kaiminus", true),
            "🌱 <@42> atteint **100 %** du Pokédex de la 2e génération, hors légendaires, et \
             reçoit **Kaiminus ✨ shiny**, de la lignée de son starter !"
        );
        assert_eq!(
            progress_line(Progress {
                have: 32,
                total: 94
            }),
            "Pokédex de la génération, hors légendaires : **32** / 94 (34 %)"
        );
    }

    #[test]
    fn buttons_read_back_as_written() {
        for button in [
            Button::Status,
            Button::Pick { species: 152 },
            Button::Confirm { species: 158 },
        ] {
            assert_eq!(Button::parse(&button.encode()), Some(button));
        }
        assert_eq!(Button::parse("pk:sto|0"), None);
        assert_eq!(Button::parse("pk:stp|99999"), None);
    }
}
