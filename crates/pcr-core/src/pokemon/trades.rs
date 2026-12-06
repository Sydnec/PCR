//! Les échanges (`/pk echange` en v1) : une offre publique d'un dresseur à un autre, ou à tous, qui
//! promet un côté (un Pokémon, des points ou un objet) contre un autre — ou « à son choix ». Rien ne
//! bouge avant l'acceptation, qui revérifie tout. Ici : les côtés, les statuts, ce que l'offre dit et
//! pourquoi elle échoue. Le Pokémon échangé garde son identité ; l'échange ne fait plus évoluer.

use super::{
    display::display_name,
    lineage,
    species::{self, Sex},
};
use crate::config::Pokemon;

mod button;
pub mod draft;
mod text;
pub use button::Button;
pub use text::*;

#[cfg(test)]
mod tests;

/// Un Pokémon promis : un individu précis (`pokemon`), ou un groupe dont l'individu se choisit à
/// l'acceptation. `fertile` `None` : n'importe lequel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Creature {
    pub species: u16,
    pub pokemon: Option<i64>,
    pub shiny: bool,
    pub sex: Option<Sex>,
    pub form: Option<String>,
    pub fertile: Option<bool>,
}

/// Un côté de l'offre. Zéro point est un côté valide : c'est le côté d'un cadeau.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Side {
    Points(i64),
    Item {
        key: String,
        quantity: i64,
    },
    Pokemon(Creature),
    /// « À son choix » : seul le côté demandé peut rester ouvert.
    Open,
}

impl Side {
    pub fn is_nothing(&self) -> bool {
        matches!(self, Self::Points(0))
    }
}

/// Le statut d'une offre, tel qu'il est rangé en base.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Pending,
    Accepted,
    Declined,
    Cancelled,
    Failed,
    Expired,
    Countered,
    Settled,
}

impl Status {
    pub fn code(self) -> &'static str {
        match self {
            Self::Pending => "PENDING",
            Self::Accepted => "ACCEPTED",
            Self::Declined => "DECLINED",
            Self::Cancelled => "CANCELLED",
            Self::Failed => "FAILED",
            Self::Expired => "EXPIRED",
            Self::Countered => "COUNTERED",
            Self::Settled => "SETTLED",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        [
            Self::Pending,
            Self::Accepted,
            Self::Declined,
            Self::Cancelled,
            Self::Failed,
            Self::Expired,
            Self::Countered,
            Self::Settled,
        ]
        .into_iter()
        .find(|status| status.code() == code)
    }
}

/// Une offre. `to` `None` : ouverte à tous, tant que personne ne l'a prise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trade {
    pub id: i64,
    pub from: i64,
    pub to: Option<i64>,
    pub open_offer: bool,
    pub offer: Side,
    pub request: Side,
    pub status: Status,
    pub counter_of: Option<i64>,
    pub expires_at: i64,
}

impl Trade {
    /// Ouverte à tous et pas encore prise.
    pub fn is_open_to_all(&self) -> bool {
        self.open_offer && self.to.is_none()
    }

    /// Le destinataire choisit le Pokémon qu'il donne en acceptant : l'offre en demande un sans le
    /// désigner. Une offre qui réclame un sexe, une fertilité ou un shiny s'accepte telle quelle.
    pub fn needs_choice(&self) -> bool {
        matches!(&self.request, Side::Pokemon(creature)
            if creature.pokemon.is_none() && creature.sex.is_none() && !creature.shiny
                && creature.fertile.is_none())
    }
}

/// L'échéance d'une offre faite à `now_ms`.
pub fn expires_at(config: &Pokemon, now_ms: i64) -> i64 {
    let hours = i64::from(config.trade.expiry_hours);
    now_ms.saturating_add(hours.saturating_mul(3_600_000))
}

/// Le nom d'un Pokémon promis : « #12 ✨ Pikachu ♀ (fertile) ».
pub fn describe(creature: &Creature) -> String {
    let Some(species) = species::get(creature.species) else {
        return "?".to_owned();
    };
    let mut text = creature
        .pokemon
        .map(|id| format!("#{id} "))
        .unwrap_or_default();
    text.push_str(&display_name(
        species,
        creature.shiny,
        creature.sex,
        creature.form.as_deref(),
    ));
    match creature.fertile {
        Some(true) => text.push_str(" (fertile)"),
        Some(false) => text.push_str(" (stérile)"),
        None => {}
    }
    text
}

/// L'espèce qu'un échange ferait évoluer chez son receveur, gratuitement ensuite : Kadabra,
/// Machopeur, Gravalanch, Spectrum.
pub fn free_evolution(
    config: &Pokemon,
    generation: u8,
    creature: &Creature,
) -> Option<(&'static species::Species, &'static species::Species)> {
    let source = species::get(creature.species)?;
    let target = lineage::trade_evolution_target(source, generation, config)?;
    Some((source, target))
}
