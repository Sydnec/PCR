//! Le jeu Pokémon côté cas d'usage : les apparitions (`spawn`), les lancers (`throw`), les objets au
//! sol (`drops`), le Charme Chroma (`charms`), la fiche d'une espèce (`sheet`), le Pokédex et son
//! classement (`dex`), le sac (`items`), et ce que Discord et le site lisent du jeu en cours.

pub mod charms;
pub mod dex;
pub mod drops;
pub mod items;
pub mod sheet;
pub mod spawn;
pub mod throw;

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
