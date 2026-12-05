//! Le bilan de saison. Une saison court d'une ouverture de génération à la suivante : la saison N
//! couvre [début, fin[, où la fin est l'instant d'ouverture de la génération N+1. La fin est EXCLUE :
//! l'instant d'ouverture appartient à la saison qui commence, rien n'est compté deux fois. La saison
//! 1 commence à 0, le début des données.
//!
//! Le bilan se calcule quand la génération N+1 est déjà ouverte, mais il parle de la génération N :
//! Pokédex, apparitions possibles et tables d'objets sont ceux de N. Une lecture qui échoue ne fait
//! jamais un « 0 » qui ment : la section reste vide (`None`) et son nom entre dans `failures`.
//!
//! Ici : les statistiques (enregistrées en JSON dans `pokemon_season_recaps.payload`), les
//! classements purs (`rank`) et la mise en forme de la v1 (`text`).

use serde::{Deserialize, Serialize};

use super::generation;
use crate::config::Pokemon;

pub mod opening;
pub mod rank;
pub mod text;

/// Version du format du payload enregistré : le jour où il change, un bilan relu saura quoi lire.
pub const PAYLOAD_VERSION: u32 = 1;

/// L'instant où la génération s'est ouverte, ou `None` si on ne le sait pas encore : la date
/// programmée (`generationOpenings`) si elle est passée, à défaut l'instant de son annonce
/// (`announced`), la plus ancienne des deux. Un administrateur peut ouvrir avant l'heure avec
/// `generation` : la date, encore à venir, n'a alors rien ouvert, et l'annonce fait foi.
pub fn opening_of(
    config: &Pokemon,
    generation: u8,
    announced: Option<i64>,
    now_ms: i64,
) -> Option<i64> {
    if generation <= 1 {
        return Some(0);
    }
    let date = config
        .generation_openings
        .get(&generation)
        .and_then(|date| date.parse::<jiff::Timestamp>().ok())
        .map(jiff::Timestamp::as_millisecond)
        .filter(|date| *date <= now_ms);
    [date, announced].into_iter().flatten().min()
}

/// La génération d'une saison : elle porte son numéro.
pub fn ordinal(season: u8) -> String {
    generation::ordinal(season)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub version: u32,
    pub season: u8,
    pub start: i64,
    pub end: i64,
    /// Les rubriques qu'une lecture ratée a laissées vides.
    pub failures: Vec<String>,
    pub pokemon: PokemonStats,
    pub trainers: TrainerStats,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PokemonStats {
    /// Apparitions, touches de pêche comprises.
    pub spawns: Option<i64>,
    pub throws: Option<Throws>,
    pub spending: Option<Spending>,
    pub evolutions: Option<i64>,
    pub most_seen: Option<Vec<SpeciesCount>>,
    pub shyest: Option<Vec<SpeciesCount>>,
    pub most_caught: Option<Vec<SpeciesCount>>,
    pub most_fled: Option<Vec<Fled>>,
    pub most_sold: Option<Vec<SpeciesCount>>,
    pub rare: Option<Rare>,
    pub luckiest_catch: Option<Luckiest>,
    pub unluckiest_streak: Option<Streak>,
    pub longest_fight: Option<Fight>,
    pub favorite_ball: Option<BallCount>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TrainerStats {
    pub champions: Option<Champions>,
    pub lucky: Option<Vec<Luck>>,
    pub unlucky: Option<Vec<Luck>>,
    pub item_luck: Option<Vec<ItemLuck>>,
    pub lottery: Option<Vec<Lottery>>,
    pub cleaners: Option<Vec<UserCount>>,
    pub safari: Option<Vec<Visitor>>,
    pub fishers: Option<Vec<UserCount>>,
    pub traders: Option<Vec<UserCount>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Throws {
    pub total: i64,
    /// Dont au parc safari.
    pub safari: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Parts {
    pub throws: i64,
    /// Les évolutions (`fusions` en v1).
    pub fusions: i64,
    pub safari: i64,
    pub fishing: i64,
    pub shop: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spending {
    pub total: i64,
    pub parts: Parts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpeciesCount {
    pub species: u16,
    pub count: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fled {
    pub species: u16,
    pub fled: i64,
    pub seen: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rare {
    pub shiny: i64,
    pub legendary: i64,
    pub legendaries: Vec<LegendaryCatch>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LegendaryCatch {
    pub species: u16,
    pub shiny: bool,
    /// Inconnu pour une capture du parc dont la visite a disparu.
    pub user: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Luckiest {
    pub user: i64,
    pub species: u16,
    pub probability: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Streak {
    pub user: i64,
    pub species: u16,
    pub misses: i64,
    pub chance: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fight {
    pub species: u16,
    pub throws: i64,
    /// `CAUGHT`, `FLED`, ou autre chose : il est toujours là.
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BallCount {
    pub ball: String,
    pub count: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Champions {
    /// Les espèces du Pokédex de la saison, légendaires exclus.
    pub total: i64,
    pub entries: Vec<Champion>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Champion {
    pub user: i64,
    pub owned: i64,
    /// L'instant où il a atteint ce nombre : son espèce la plus récente.
    pub reached_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Luck {
    pub user: i64,
    pub throws: i64,
    pub catches: i64,
    pub expected: f64,
    pub ratio: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ItemLuck {
    pub user: i64,
    pub items: i64,
    pub score: f64,
    pub rarest: Option<Rarest>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rarest {
    pub item: String,
    /// Un objet qui sort une fois sur `rarity`.
    pub rarity: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lottery {
    pub user: i64,
    pub wins: i64,
    pub draws: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserCount {
    pub user: i64,
    pub count: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Visitor {
    pub user: i64,
    pub count: i64,
    pub catches: i64,
}

#[cfg(test)]
mod tests;
