//! Le parc safari vu du site : l'offre du moment (reprendre sa visite, entrer dans un parc ouvert,
//! acheter une entrée).

use pcr_app::pokemon::{self as game, safari::entry};
use pcr_core::pokemon::generation;
use serde_json::{Value, json};

use crate::{Site, error::ApiError};

/// Ce que le dresseur peut faire du parc, pour le bouton de l'onglet Capture : le bouton d'achat
/// est grisé quand l'offre annonce un refus.
pub async fn offer_json(site: &Site, user: i64) -> Result<Value, ApiError> {
    let offer = entry::offer(&site.app, user).await?;
    let active = game::generation(&site.app);
    let config = site.app.game_config();
    Ok(json!({
        "enabled": offer.enabled,
        "session": offer.ongoing.as_ref().map(|visit| json!({
            "id": visit.session.id,
            "actionsLeft": visit.session.actions_left,
        })),
        "freePark": offer.free_park.as_ref().map(|park| json!({
            "id": park.id,
            "expiresAt": park.expires_at,
            "reserved": park.reserved_for.is_some(),
        })),
        "price": offer.price,
        "actions": config.pokemon.safari.actions_per_session,
        "tickets": offer.tickets,
        "retryAt": offer.retry_at,
        "canBuy": offer.blocked.is_none(),
        "blocked": offer.blocked.map(entry::Blocked::key),
        // Les générations qu'on peut viser, dès qu'il y en a plus d'une.
        "generations": if active > 1 {
            offer.choices.iter().map(|choice| json!({
                "generation": choice.generation,
                "ordinal": generation::ordinal(choice.generation),
                "species": choice.species,
            })).collect::<Vec<_>>()
        } else {
            Vec::new()
        },
    }))
}
