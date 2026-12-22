//! Réglages des quêtes du jour et de la semaine (`pokemon::quests`), propres à la v2.
//!
//! Une quête a un objectif et un palier de difficulté ; le palier a des lots de même valeur, parmi
//! lesquels la récompense se tire. C'est le palier qui tient l'équilibre : varier la récompense ne
//! change jamais ce que la quête rapporte.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::section::section;

/// La difficulté d'une quête, qui décide de ses lots.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tier {
    #[serde(rename = "facile")]
    Easy,
    #[serde(rename = "moyen")]
    Medium,
    #[serde(rename = "hebdo")]
    Weekly,
    #[serde(rename = "difficile")]
    Hard,
    /// Le Ticket Safari : rarement, à la place du bonus de la semaine (`rareBonusChance`).
    #[serde(rename = "rare")]
    Rare,
}

/// Un lot : clé d'objet du catalogue ou de ball de la boutique → quantité. La clé « evolution » vaut
/// un objet d'évolution au hasard (`quests::EVOLUTION`). « catalyseur » nomme l'objet et la ball :
/// c'est l'objet qui est donné.
pub type Lot = BTreeMap<String, u32>;

fn lot(items: &[(&str, u32)]) -> Lot {
    items
        .iter()
        .map(|(key, quantity)| ((*key).to_owned(), *quantity))
        .collect()
}

section! {
    pub struct Quests {
        enabled "enabled": bool = true,
        /// La part des apparitions sous laquelle un type n'est jamais demandé : une quête du jour
        /// doit pouvoir se finir dans la journée.
        min_type_share "minTypeShare": f64 = 0.08,
        announce "announce": QuestAnnounce = QuestAnnounce::default(),
        daily "daily": DailyQuests = DailyQuests::default(),
        weekly "weekly": WeeklyQuests = WeeklyQuests::default(),
        lots "lots": QuestLots = QuestLots::default(),
    }
}

section! {
    /// L'annonce des quêtes dans le salon des apparitions, chaque jour et chaque lundi : l'heure du
    /// message, heure de Paris. Le matin, pas à leur sortie à minuit : on la verrait moins.
    pub struct QuestAnnounce {
        enabled "enabled": bool = true,
        hour "hour": u32 = 9,
    }
}

section! {
    /// L'objectif d'une quête (0 : elle ne sort jamais) et son palier.
    pub struct QuestRule {
        target "target": u32 = 0,
        tier "tier": Tier = Tier::Easy,
    }
}

impl QuestRule {
    fn new(target: u32, tier: Tier) -> Self {
        Self { target, tier }
    }
}

section! {
    pub struct DailyQuests {
        /// Combien de quêtes sortent chaque jour, les mêmes pour tous.
        count "count": u32 = 2,
        /// Le palier du bonus, quand toutes sont finies.
        bonus "bonus": Tier = Tier::Medium,
        throws "throws": QuestRule = QuestRule::new(5, Tier::Easy),
        lottery "lottery": QuestRule = QuestRule::new(1, Tier::Easy),
        fishing "fishing": QuestRule = QuestRule::new(2, Tier::Easy),
        captures "captures": QuestRule = QuestRule::new(2, Tier::Medium),
        typed "type": QuestRule = QuestRule::new(1, Tier::Medium),
        evolution "evolution": QuestRule = QuestRule::new(1, Tier::Medium),
    }
}

section! {
    pub struct WeeklyQuests {
        count "count": u32 = 2,
        bonus "bonus": Tier = Tier::Hard,
        /// La chance que le bonus de la semaine soit un lot « rare », tirée une fois pour tous.
        rare_bonus_chance "rareBonusChance": f64 = 0.05,
        captures "captures": QuestRule = QuestRule::new(15, Tier::Weekly),
        lay "lay": QuestRule = QuestRule::new(1, Tier::Weekly),
        daily_quests "dailyQuests": QuestRule = QuestRule::new(5, Tier::Weekly),
        safari "safari": QuestRule = QuestRule::new(3, Tier::Hard),
        new_species "newSpecies": QuestRule = QuestRule::new(2, Tier::Hard),
        rare "rare": QuestRule = QuestRule::new(1, Tier::Hard),
        hatch "hatch": QuestRule = QuestRule::new(1, Tier::Hard),
    }
}

section! {
    /// Les lots de chaque palier. Leur valeur (prix de la boutique, ou de revente) est la même dans
    /// un palier : environ 200, 400, 1 000 puis 2 000 points.
    pub struct QuestLots {
        easy "facile": Vec<Lot> = vec![
            lot(&[("ball_poke", 2)]),
            lot(&[("ball_super", 1)]),
            lot(&[("appat", 1)]),
        ],
        medium "moyen": Vec<Lot> = vec![
            lot(&[("ball_hyper", 1)]),
            lot(&[("ball_super", 2)]),
            lot(&[("super_bonbon", 1), ("ball_poke", 1)]),
        ],
        weekly "hebdo": Vec<Lot> = vec![
            lot(&[("ball_hyper", 2), ("ball_super", 1)]),
            lot(&[("super_bonbon", 3)]),
            lot(&[("ball_super", 5)]),
        ],
        hard "difficile": Vec<Lot> = vec![
            lot(&[("ball_hyper", 5)]),
            lot(&[("evolution", 1), ("ball_hyper", 3)]),
            lot(&[("super_bonbon", 6)]),
        ],
        rare "rare": Vec<Lot> = vec![lot(&[("ticket_safari", 1)])],
    }
}

impl QuestLots {
    pub fn of(&self, tier: Tier) -> &[Lot] {
        match tier {
            Tier::Easy => &self.easy,
            Tier::Medium => &self.medium,
            Tier::Weekly => &self.weekly,
            Tier::Hard => &self.hard,
            Tier::Rare => &self.rare,
        }
    }
}
