//! Le parc safari, règles pures : la rencontre (raretés compensées, générations visées, shiny et
//! Charme Chroma), les chances de capture avec la Safari Ball et l'appât, la nervosité du Pokémon,
//! l'issue d'une action, la durée d'une visite et le délai entre deux entrées payantes.
//!
//! Le parc est la contrepartie du malus d'apparition des évolutions et des légendaires : ses actions
//! ne coûtent rien, seule l'entrée payante débite quelque chose.

use rand::{Rng, RngExt as _};

use super::{
    capture,
    species::{Sex, Species},
    weights::{Draw, Pool},
};
use crate::config::{Pokemon, Safari};

mod button;
pub mod text;

pub use button::{Button, Mode};

const MINUTE_MS: i64 = 60_000;
const HOUR_MS: i64 = 60 * MINUTE_MS;

/// Un geste de la visite. Chacun consomme une action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Ball,
    Bait,
    Flee,
}

/// Ce qu'a donné une action ; `key` est la valeur du journal (`pokemon_safari_events.outcome`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Catch,
    Miss,
    MissFled,
    Bait,
    BaitFled,
    Fled,
    FleeFailed,
}

impl Outcome {
    pub fn key(self) -> &'static str {
        match self {
            Self::Catch => "CATCH",
            Self::Miss => "MISS",
            Self::MissFled => "MISS_FLED",
            Self::Bait => "BAIT",
            Self::BaitFled => "BAIT_FLED",
            Self::Fled => "FLED",
            Self::FleeFailed => "FLEE_FAILED",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        [
            Self::Catch,
            Self::Miss,
            Self::MissFled,
            Self::Bait,
            Self::BaitFled,
            Self::Fled,
            Self::FleeFailed,
        ]
        .into_iter()
        .find(|outcome| outcome.key() == key)
    }

    /// Le Pokémon en face est parti (capturé, enfui, ou laissé derrière) : un autre est tiré.
    pub fn next_encounter(self) -> bool {
        matches!(
            self,
            Self::Catch | Self::MissFled | Self::BaitFled | Self::Fled
        )
    }
}

/// Le facteur de l'appât : multiplicatif et cumulable, mais plafonné. Avec les réglages par défaut
/// (×2, plafond ×4), deux appâts l'atteignent et un troisième ne serait qu'une action perdue : c'est
/// ce plafond qui fait le choix entre appâter et lancer.
pub fn bait_factor(safari: &Safari, stacks: u32) -> f64 {
    let exponent = i32::try_from(stacks).unwrap_or(i32::MAX);
    safari
        .bait_max_multiplier
        .min(safari.bait_multiplier.powi(exponent))
}

/// Au plafond, un appât de plus ne change rien : son bouton se ferme.
pub fn bait_capped(safari: &Safari, stacks: u32) -> bool {
    bait_factor(safari, stacks) >= safari.bait_max_multiplier
}

/// La nervosité du Pokémon, tirée après un lancer raté comme après un appât : la baie l'attire mais
/// le met sur ses gardes. C'est ce qui empêche « appâter deux fois » d'être le seul coup à jouer.
pub fn flee_chance(safari: &Safari, stacks: u32) -> f64 {
    (safari.wild_flee_chance + f64::from(stacks) * safari.wild_flee_chance_per_bait).clamp(0.0, 1.0)
}

/// La formule des captures sauvages : le parc ne change que le multiplicateur (Safari Ball et
/// appât), jamais la courbe, si bien que `capture.globalMultiplier` vaut aussi ici.
pub fn catch_probability(config: &Pokemon, catch_rate: u32, stacks: u32) -> f64 {
    let multiplier = config.safari.ball.multiplier * bait_factor(&config.safari, stacks);
    capture::catch_probability(&config.capture, catch_rate, multiplier)
}

/// L'issue d'une action sur un Pokémon qui a déjà avalé `stacks` appâts. `rolls` : deux tirages
/// dans [0, 1), le premier pour le geste, le second pour la fuite après un lancer raté.
///
/// Un appât se tire à la nervosité d'AVANT la baie : le risque affiché est celui de la prochaine
/// action, appât compris, et manger ne le met sur ses gardes que pour la suite. Un lancer raté peut
/// le faire détaler, d'autant plus volontiers qu'il a mangé.
pub fn resolve(
    config: &Pokemon,
    action: Action,
    catch_rate: u32,
    stacks: u32,
    rolls: (f64, f64),
) -> Outcome {
    let safari = &config.safari;
    let (first, second) = rolls;
    match action {
        Action::Bait if first < flee_chance(safari, stacks) => Outcome::BaitFled,
        Action::Bait => Outcome::Bait,
        Action::Flee if first < safari.flee_fail_chance => Outcome::FleeFailed,
        Action::Flee => Outcome::Fled,
        Action::Ball if first < catch_probability(config, catch_rate, stacks) => Outcome::Catch,
        Action::Ball if second < flee_chance(safari, stacks) => Outcome::MissFled,
        Action::Ball => Outcome::Miss,
    }
}

/// Une rencontre du parc, tirée à son arrivée et figée dans la visite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Encounter {
    pub species: &'static Species,
    pub shiny: bool,
    pub sex: Option<Sex>,
    pub form: Option<&'static str>,
}

/// Tire la rencontre suivante dans le pool du parc, restreint aux générations visées. La rencontre
/// n'est qu'au visiteur : ses Charmes Chroma (`charms`, leurs générations) jouent directement sur
/// ses chances de shiny. `None` pour un pool vide.
pub fn roll(
    draw: &Draw<'_>,
    generations: Option<&[u8]>,
    charms: &[u8],
    rng: &mut (impl Rng + ?Sized),
) -> Option<Encounter> {
    let config = draw.config;
    let species = draw.pick_at(Pool::safari(config), generations, rng.random())?;
    let odds = f64::from(config.safari.shiny_odds.max(1));
    let shiny = rng.random::<f64>() * odds < capture::charm_factor(config, species, charms);
    Some(Encounter {
        species,
        shiny,
        sex: species.roll_sex(rng),
        form: species.roll_form(draw.generation, rng),
    })
}

/// Une génération qu'on peut viser, et combien d'espèces elle fait croiser au parc.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GenerationChoice {
    pub generation: u8,
    pub species: usize,
}

/// Les générations ouvertes, de la 1ʳᵉ à la génération jouable : le choix que proposent l'entrée sur
/// Discord et sur le site.
pub fn generation_choices(draw: &Draw<'_>) -> Vec<GenerationChoice> {
    let pool = Pool::safari(draw.config);
    (1..=draw.generation)
        .map(|generation| GenerationChoice {
            generation,
            species: super::species::all(draw.generation)
                .filter(|species| species.generation == generation)
                .filter(|species| draw.weight(species, pool) > 0.0)
                .count(),
        })
        .collect()
}

/// Les générations qu'un visiteur vise, lues dans une saisie ou sur sa visite (« 1,2 ») : seulement
/// les ouvertes, sans doublon, dans l'ordre. Rien de valable, ou toutes : `None` (pas de filtre).
pub fn generations(value: &str, active: u8) -> Option<Vec<u8>> {
    let mut list: Vec<u8> = value
        .split(',')
        .filter_map(|entry| entry.trim().parse::<u8>().ok())
        .filter(|generation| (1..=active).contains(generation))
        .collect();
    list.sort_unstable();
    list.dedup();
    (!list.is_empty() && list.len() < usize::from(active)).then_some(list)
}

/// Les générations telles que la visite les garde (« 1,2 »).
pub fn encode_generations(list: &[u8]) -> String {
    list.iter().map(u8::to_string).collect::<Vec<_>>().join(",")
}

/// Une visite est terminée quand son statut a changé ou qu'il ne lui reste plus une action.
pub fn finished(active: bool, actions_left: i64) -> bool {
    !active || actions_left <= 0
}

/// La fin d'une visite : la fermeture du parc, c'est le parc qui est l'événement. Le plancher sert
/// à qui entre juste avant (25 actions ne se jouent pas en dix minutes), et fait toute la durée
/// d'une entrée payante, sans parc derrière elle.
pub fn session_expiry(safari: &Safari, now_ms: i64, park_expires: Option<i64>) -> i64 {
    let floor = now_ms + i64::from(safari.session_min_duration_minutes) * MINUTE_MS;
    floor.max(park_expires.unwrap_or(0))
}

/// Le prix d'une entrée payante.
pub fn entry_price(safari: &Safari) -> i64 {
    i64::from(safari.entry_price)
}

/// Jusqu'à quand une nouvelle entrée payante est refusée, d'après la dernière achetée : `None` si
/// elle est possible. Ce délai borne ce qu'on peut s'acheter ; un Ticket Safari passe outre.
pub fn paid_retry_at(safari: &Safari, last_paid: Option<i64>, now_ms: i64) -> Option<i64> {
    let cooldown = i64::from(safari.entry_cooldown_hours) * HOUR_MS;
    last_paid
        .filter(|at| *at > 0 && now_ms - at < cooldown)
        .map(|at| at + cooldown)
}

/// La fermeture d'un parc ouvert à `now_ms`.
pub fn park_expiry(safari: &Safari, now_ms: i64) -> i64 {
    now_ms + i64::from(safari.park_duration_hours) * HOUR_MS
}

/// La fin de la pause des apparitions pendant un parc public : plus courte que le parc, pour que
/// l'événement respire sans figer le salon pour la journée.
pub fn spawn_pause_until(safari: &Safari, now_ms: i64) -> i64 {
    now_ms + i64::from(safari.spawn_pause_hours) * HOUR_MS
}

/// Le dernier parc public doit avoir ouvert avant cet instant pour qu'un autre ouvre. Un parc
/// réservé, ou une ouverture d'administrateur, passe outre.
pub fn opens_after(safari: &Safari, now_ms: i64) -> i64 {
    now_ms - i64::from(safari.min_hours_between_parks) * HOUR_MS
}

/// Le tirage horaire : un parc s'annonce si `roll` (dans [0, 1)) tombe sous la chance de l'heure.
pub fn opens_by_chance(safari: &Safari, roll: f64) -> bool {
    safari.enabled && roll < safari.random_chance_per_hour
}

#[cfg(test)]
mod tests;
