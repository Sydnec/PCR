//! Les quêtes du jour et de la semaine : quelques défis, les mêmes pour tous, tirés à chaque période
//! avec leur récompense, et un bonus pour qui les finit toutes.
//!
//! Les récompenses sont des objets, jamais des points : une ball offerte se consomme au lancer et
//! relance le jeu, là où des points gonfleraient les soldes et le classement. Un tirage est figé en
//! base ; la progression, elle, ne se stocke pas : elle se lit dans les journaux du jeu.

use rand::{Rng, RngExt as _, seq::SliceRandom as _};

use super::{
    display, eggs, items,
    rarity::{Rarity, rarity_of},
    species, throw,
    weights::{Draw, Pool},
};
use crate::{
    config::{Lot, Pokemon, QuestRule, Tier},
    ids,
};

mod period;
mod text;

pub use period::{Period, Scope};
pub use text::{
    CLOSED, FAILED, LATE, NOTHING, OPEN, TITLE, announcement, reminder, reward_text, text,
};

/// La clé d'un lot qui vaut un objet d'évolution au hasard, parmi ceux des générations ouvertes.
pub const EVOLUTION: &str = "evolution";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Throws,
    Lottery,
    Fishing,
    Captures,
    /// Un Pokémon du type tiré (`Quest::param`).
    Typed,
    Evolution,
    Lay,
    DailyQuests,
    Safari,
    NewSpecies,
    Rare,
    Hatch,
    /// Toutes les autres quêtes de la période.
    Bonus,
}

impl Kind {
    const ALL: [Self; 13] = [
        Self::Throws,
        Self::Lottery,
        Self::Fishing,
        Self::Captures,
        Self::Typed,
        Self::Evolution,
        Self::Lay,
        Self::DailyQuests,
        Self::Safari,
        Self::NewSpecies,
        Self::Rare,
        Self::Hatch,
        Self::Bonus,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Throws => "throws",
            Self::Lottery => "lottery",
            Self::Fishing => "fishing",
            Self::Captures => "captures",
            Self::Typed => "type",
            Self::Evolution => "evolution",
            Self::Lay => "lay",
            Self::DailyQuests => "dailyQuests",
            Self::Safari => "safari",
            Self::NewSpecies => "newSpecies",
            Self::Rare => "rare",
            Self::Hatch => "hatch",
            Self::Bonus => "bonus",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.key() == key)
    }
}

/// Une récompense : clés d'objets ou de balls de la boutique, et quantités.
pub type Reward = Vec<(String, u32)>;

/// Une quête tirée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quest {
    pub kind: Kind,
    pub target: u32,
    pub param: Option<String>,
    pub reward: Reward,
}

/// Les quêtes de la portée qui peuvent sortir, avec leur règle : une quête coupée (objectif à 0) ou
/// dont la fonctionnalité est fermée ne sort jamais.
fn candidates(config: &Pokemon, generation: u8, scope: Scope) -> Vec<(Kind, &QuestRule)> {
    let quests = &config.quests;
    let laying = eggs::open(config, generation);
    let all = match scope {
        Scope::Day => {
            let daily = &quests.daily;
            vec![
                (Kind::Throws, &daily.throws, true),
                (Kind::Lottery, &daily.lottery, config.lottery.enabled),
                (
                    Kind::Fishing,
                    &daily.fishing,
                    config.fishing.generation <= generation,
                ),
                (Kind::Captures, &daily.captures, true),
                (
                    Kind::Typed,
                    &daily.typed,
                    !common_types(config, generation).is_empty(),
                ),
                (Kind::Evolution, &daily.evolution, true),
            ]
        }
        Scope::Week => {
            let weekly = &quests.weekly;
            vec![
                (Kind::Captures, &weekly.captures, true),
                (Kind::Lay, &weekly.lay, laying),
                (
                    Kind::DailyQuests,
                    &weekly.daily_quests,
                    quests.daily.count > 0,
                ),
                (Kind::Safari, &weekly.safari, config.safari.enabled),
                (Kind::NewSpecies, &weekly.new_species, true),
                (Kind::Rare, &weekly.rare, true),
                (Kind::Hatch, &weekly.hatch, laying),
            ]
        }
    };
    all.into_iter()
        .filter(|(_, rule, open)| *open && rule.target > 0)
        .map(|(kind, rule, _)| (kind, rule))
        .collect()
}

/// Les types assez fréquents dans le salon pour être demandés (`minTypeShare`), aux poids mêmes des
/// apparitions.
pub fn common_types(config: &Pokemon, generation: u8) -> Vec<&'static str> {
    let draw = Draw::new(config, generation);
    let weights: Vec<_> = species::all(generation)
        .map(|species| (species, draw.weight(species, Pool::spawn(config))))
        .collect();
    let total: f64 = weights.iter().map(|(_, weight)| weight).sum();
    display::types()
        .filter(|name| {
            let share: f64 = weights
                .iter()
                .filter(|(species, _)| species.types.contains(name))
                .map(|(_, weight)| weight)
                .sum();
            share > 0.0 && share >= config.quests.min_type_share * total
        })
        .collect()
}

/// Les objets d'évolution qu'un lot peut donner : un seul suffit à changer une évolution (le Super
/// Bonbon, qui va par trois, n'en est pas).
fn evolution_items(config: &Pokemon, generation: u8) -> Vec<&'static str> {
    items::all(config)
        .filter(|item| item.open_in(config, generation))
        .filter(|item| {
            item.item
                .evolution
                .as_ref()
                .is_some_and(|evolution| evolution.quantity == 1)
        })
        .map(|item| item.key)
        .collect()
}

/// Une récompense existe-t-elle à cette génération ?
fn available(config: &Pokemon, generation: u8, key: &str) -> bool {
    if key == EVOLUTION {
        return !evolution_items(config, generation).is_empty();
    }
    items::get(config, key).is_some_and(|item| item.open_in(config, generation))
        || throw::open_specials(config, generation).any(|(ball, _)| ball == key)
}

/// Un lot du palier, jamais celui de la dernière fois (`last`) quand il y en a un autre. `None` :
/// aucun lot du palier n'est jouable.
fn reward(
    config: &Pokemon,
    generation: u8,
    tier: Tier,
    last: Option<&Reward>,
    rng: &mut (impl Rng + ?Sized),
) -> Option<Reward> {
    let mut lots: Vec<&Lot> = config
        .quests
        .lots
        .of(tier)
        .iter()
        .filter(|lot| {
            !lot.is_empty()
                && lot
                    .iter()
                    .all(|(key, quantity)| *quantity > 0 && available(config, generation, key))
        })
        .collect();
    let fresh: Vec<&Lot> = lots
        .iter()
        .copied()
        .filter(|lot| last.is_none_or(|last| !same_lot(config, generation, lot, last)))
        .collect();
    if !fresh.is_empty() {
        lots = fresh;
    }
    let lot = pick(&lots, rng)?;
    let mut reward = Reward::new();
    for (key, quantity) in *lot {
        if key == EVOLUTION {
            let pool = evolution_items(config, generation);
            reward.push(((*pick(&pool, rng)?).to_owned(), *quantity));
        } else {
            reward.push((key.clone(), *quantity));
        }
    }
    Some(reward)
}

/// `reward` vient-elle de ce lot ? L'objet d'évolution tiré compte pour sa clé « evolution ».
fn same_lot(config: &Pokemon, generation: u8, lot: &Lot, reward: &Reward) -> bool {
    let evolution = evolution_items(config, generation);
    lot.len() == reward.len()
        && lot.iter().all(|(key, quantity)| {
            reward.iter().any(|(given, count)| {
                count == quantity
                    && (given == key || (key == EVOLUTION && evolution.contains(&given.as_str())))
            })
        })
}

fn pick<'a, T>(pool: &'a [T], rng: &mut (impl Rng + ?Sized)) -> Option<&'a T> {
    if pool.is_empty() {
        return None;
    }
    pool.get(rng.random_range(0..pool.len()))
}

/// Tire les quêtes d'une période, le bonus en dernier. `last` : la dernière récompense de chaque
/// quête. Vide quand rien ne peut sortir.
pub fn draw(
    config: &Pokemon,
    generation: u8,
    scope: Scope,
    last: &[(Kind, Reward)],
    rng: &mut (impl Rng + ?Sized),
) -> Vec<Quest> {
    let (count, bonus) = match scope {
        Scope::Day => (config.quests.daily.count, config.quests.daily.bonus),
        Scope::Week => {
            let weekly = &config.quests.weekly;
            let rare = rng.random::<f64>() < weekly.rare_bonus_chance;
            (weekly.count, if rare { Tier::Rare } else { weekly.bonus })
        }
    };
    let last = |kind: Kind| {
        last.iter()
            .find_map(|(known, reward)| (*known == kind).then_some(reward))
    };
    let mut pool = candidates(config, generation, scope);
    pool.shuffle(rng);
    let mut quests = Vec::new();
    for (kind, rule) in pool {
        if quests.len() >= count as usize {
            break;
        }
        let Some(reward) = reward(config, generation, rule.tier, last(kind), rng) else {
            continue;
        };
        let param = if kind == Kind::Typed {
            pick(&common_types(config, generation), rng).map(|name| (*name).to_owned())
        } else {
            None
        };
        quests.push(Quest {
            kind,
            target: rule.target,
            param,
            reward,
        });
    }
    if !quests.is_empty()
        && let Some(reward) = reward(config, generation, bonus, last(Kind::Bonus), rng)
    {
        quests.push(Quest {
            kind: Kind::Bonus,
            target: u32::try_from(quests.len()).unwrap_or(u32::MAX),
            param: None,
            reward,
        });
    }
    quests
}

/// Une capture du dresseur, telle que le journal la garde.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capture {
    pub species: i64,
    pub shiny: bool,
    /// L'espèce lui manquait.
    pub new: bool,
    pub safari: bool,
}

/// Ce qu'un dresseur a fait pendant une période.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Activity {
    /// Balls lancées sur les apparitions du salon.
    pub throws: i64,
    pub lottery: i64,
    pub fishing: i64,
    pub evolutions: i64,
    pub laid: i64,
    pub hatched: i64,
    pub captures: Vec<Capture>,
    /// Quêtes du jour finies (hors bonus) : ne sert qu'à celles de la semaine.
    pub daily_quests: i64,
}

/// L'avancée de `quest`, plafonnée à son objectif. Le bonus se compte avec [`board`].
fn progress(config: &Pokemon, quest: &Quest, activity: &Activity) -> i64 {
    let target = i64::from(quest.target);
    let count = |keep: &dyn Fn(&Capture) -> bool| {
        i64::try_from(activity.captures.iter().filter(|c| keep(c)).count()).unwrap_or(i64::MAX)
    };
    let species = |capture: &Capture| u16::try_from(capture.species).ok().and_then(species::get);
    let done = match quest.kind {
        Kind::Throws => activity.throws,
        Kind::Lottery => activity.lottery,
        Kind::Fishing => activity.fishing,
        Kind::Evolution => activity.evolutions,
        Kind::Lay => activity.laid,
        Kind::Hatch => activity.hatched,
        Kind::DailyQuests => activity.daily_quests,
        Kind::Captures => count(&|_| true),
        Kind::Safari => count(&|capture| capture.safari),
        Kind::Typed => count(&|capture| {
            species(capture).is_some_and(|species| {
                quest
                    .param
                    .as_deref()
                    .is_some_and(|name| species.types.contains(&name))
            })
        }),
        Kind::Rare => count(&|capture| {
            species(capture).is_some_and(|species| rarity_of(species, config) >= Rarity::Rare)
        }),
        // Un shiny finit la quête à lui seul : un Pokédex complet n'a plus d'espèce à trouver.
        Kind::NewSpecies if activity.captures.iter().any(|capture| capture.shiny) => target,
        Kind::NewSpecies => count(&|capture| capture.new),
        Kind::Bonus => 0,
    };
    done.clamp(0, target)
}

/// L'avancée de chaque quête d'une période, dans leur ordre ; le bonus compte les autres.
pub fn board(config: &Pokemon, quests: &[Quest], activity: &Activity) -> Vec<i64> {
    let finished = quests
        .iter()
        .filter(|quest| quest.kind != Kind::Bonus)
        .filter(|quest| progress(config, quest, activity) >= i64::from(quest.target))
        .count();
    quests
        .iter()
        .map(|quest| match quest.kind {
            Kind::Bonus => i64::try_from(finished)
                .unwrap_or(i64::MAX)
                .min(i64::from(quest.target)),
            _ => progress(config, quest, activity),
        })
        .collect()
}

/// Le bouton du panneau.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// `pk:quest|claim` : réclame tout ce qui est fini.
    Claim,
}

impl Button {
    pub fn parse(custom_id: &str) -> Option<Self> {
        let parsed = ids::Parsed::new(custom_id);
        (parsed.action == "pk:quest" && parsed.arg(0) == Some("claim")).then_some(Self::Claim)
    }

    pub fn encode(self) -> String {
        match self {
            Self::Claim => ids::encode("pk:quest", &[&"claim"]),
        }
    }
}

#[cfg(test)]
mod tests;
