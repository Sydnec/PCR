//! Le journal des reventes (`pokemon_sales`) : une vente détruit des exemplaires dont rien d'autre ne
//! dira qu'ils ont existé. Écrit dans la transaction de la vente.

use sqlx::SqliteConnection;

use crate::DbError;

/// Une vente de Pokémon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sale {
    pub user: i64,
    pub species: i64,
    pub shiny: bool,
    pub quantity: i64,
    pub points: i64,
    pub sold_at: i64,
}

pub async fn record(conn: &mut SqliteConnection, sale: Sale) -> Result<(), DbError> {
    let shiny = i64::from(sale.shiny);
    sqlx::query!(
        "INSERT INTO pokemon_sales (user_id, species_id, is_shiny, quantity, points, sold_at)
         VALUES (?, ?, ?, ?, ?, ?)",
        sale.user,
        sale.species,
        shiny,
        sale.quantity,
        sale.points,
        sale.sold_at
    )
    .execute(conn)
    .await?;
    Ok(())
}
