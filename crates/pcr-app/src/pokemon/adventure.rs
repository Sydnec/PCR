//! Mon aventure (`/pokemon`, clic droit › Aventure) : le résumé d'un dresseur en tête du panneau,
//! d'où s'ouvrent sa boîte, son sac et son Pokédex. Chaque compteur dont la lecture échoue est omis,
//! plutôt qu'affiché à zéro.

use pcr_core::pokemon::species;
use pcr_db::pokemon::{collection, items, pc};

use crate::App;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Summary {
    /// Ses Pokémon, tous exemplaires comptés.
    pub pokemon: Option<i64>,
    /// Les espèces du Pokédex ouvert qu'il possède, et combien il en compte.
    pub dex: Option<(usize, usize)>,
    /// Ses objets en poche.
    pub items: Option<i64>,
}

pub async fn summary(app: &App, user: i64) -> Summary {
    let Ok(mut conn) = app.db.reader().acquire().await else {
        return Summary::default();
    };
    let open: Vec<i64> = species::all(super::generation(app))
        .map(|species| i64::from(species.id))
        .collect();
    Summary {
        pokemon: pc::count(&mut conn, user, None).await.ok(),
        dex: collection::owned(&mut conn, user, &open)
            .await
            .ok()
            .map(|owned| (owned.len(), open.len())),
        items: items::inventory(&mut conn, user)
            .await
            .ok()
            .map(|rows| rows.iter().map(|(_, count)| count).sum()),
    }
}
