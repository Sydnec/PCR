//! Le jeu Pokémon, règles pures : espèces et générations, rareté, poids des tirages, chances de
//! capture, catalogue d'objets, apparitions, lancers, Charme Chroma. Les nombres viennent de
//! `GameConfig` (`pokemon`), la génération jouable se calcule une fois par action
//! (`generation::active`) et se passe aux règles.

pub mod adventure;
pub mod bag;
pub mod capture;
pub mod center;
pub mod charms;
pub mod compare;
pub mod dex;
pub mod display;
pub mod drop;
pub mod duplicates;
pub mod eggs;
pub mod emojis;
pub mod evolution;
pub mod fishing;
pub mod generation;
pub mod inflation;
pub mod items;
pub mod lineage;
pub mod lottery;
pub mod pc;
pub mod quests;
pub mod rarity;
pub mod safari;
pub mod season;
pub mod sell;
pub mod shed;
pub mod shop;
pub mod showcase;
pub mod spawn;
pub mod species;
pub mod starter;
pub mod tables;
pub mod throw;
pub mod trades;
pub mod unown;
pub mod weights;

use crate::config::Pokemon;
use species::Species;

/// Verrouillé d'office en arrivant dans une boîte (capture, parc, œuf, échange) : un shiny ou un
/// légendaire, selon `pokemon.lockByDefault`, ne part pas sur un clic distrait. Le dresseur en
/// décide ensuite.
pub fn locked_by_default(config: &Pokemon, species: &Species, shiny: bool) -> bool {
    let lock = &config.lock_by_default;
    (shiny && lock.shiny) || (species.is_legendary() && lock.legendary)
}
