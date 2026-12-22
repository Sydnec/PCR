//! Le jeu Pokémon côté cas d'usage : les apparitions (`spawn`), les lancers (`throw`), les objets au
//! sol (`drops`), le Charme Chroma (`charms`), la fiche d'une espèce (`sheet`), le Pokédex et son
//! classement (`dex`), les objets gagnés (`items`), le Centre Pokémon (`center`), Mon aventure
//! (`adventure`) avec la boîte (`pc`), le sac (`bag`) et les doublons (`duplicates`), la comparaison (`compare`), la revente (`sell`), la loterie
//! (`lottery`), la boutique (`shop`), la pêche (`fishing`), le starter de génération (`starter`), l'évolution (`evolution`), les œufs (`eggs`), les quêtes (`quests`),
//! et ce que Discord et le site lisent du jeu en cours.

pub mod adventure;
pub mod bag;
pub mod center;
pub mod charms;
pub mod compare;
pub mod dex;
pub mod drops;
pub mod duplicates;
pub mod eggs;
pub mod evolution;
pub mod fishing;
pub mod images;
pub mod items;
pub mod lottery;
pub mod pc;
pub mod quests;
pub mod safari;
pub mod season;
pub mod sell;
pub mod sheet;
pub mod shop;
pub mod showcase;
pub mod spawn;
pub mod starter;
pub mod throw;
pub mod trades;
pub mod unown;

use pcr_core::pokemon::{
    generation,
    tables::{self, WeightTable},
    weights::Draw,
};

use crate::App;

/// La génération jouable maintenant : relue à chaque action, la 2ᵉ s'ouvre d'elle-même à son heure.
pub fn generation(app: &App) -> u8 {
    generation::active(&app.game_config().pokemon, app.clock.now())
}

/// Les tables de tirage de `/admin poids`, calculées par les fonctions des tirages, sur la
/// configuration et la génération du moment.
pub fn weight_tables(app: &App) -> [WeightTable; 4] {
    let config = app.game_config();
    let draw = Draw::new(&config.pokemon, generation(app));
    tables::all(&draw)
}
