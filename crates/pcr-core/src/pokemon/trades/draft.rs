//! Le brouillon d'un échange (`/pk echange` sans options en v1) : un écran privé où l'on choisit ce
//! que chacun donne, avec des menus et des fenêtres de saisie, avant de publier l'offre. Il vit en
//! base (`pokemon_trade_drafts`) : ses boutons répondent après un redémarrage, et un brouillon
//! périmé le dit. Ici : ce qu'un côté retient, son écriture en base (le JSON de la v1, pour que les
//! brouillons ouverts à la bascule restent lisibles), et ce qu'une offre redit à sa contre-offre.

use serde_json::{Value, json};

use super::{Side, Trade};
use crate::config::Pokemon;

mod button;
pub mod command;
mod text;
pub use button::Button;
pub use text::*;

#[cfg(test)]
mod tests;

/// Un côté du brouillon : `Give`, ce que le dresseur donne (chez lui) ; `Get`, ce qu'il demande
/// (chez le destinataire).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    Give,
    Get,
}

impl Which {
    pub fn code(self) -> &'static str {
        match self {
            Self::Give => "give",
            Self::Get => "get",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "give" => Some(Self::Give),
            "get" => Some(Self::Get),
            _ => None,
        }
    }
}

/// La sorte de contenu d'un côté, choisie avant le contenu lui-même.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Pokemon,
    Item,
    Points,
    Nothing,
    /// « À son choix » : seulement ce qu'on demande.
    Open,
}

impl Kind {
    pub fn code(self) -> &'static str {
        match self {
            Self::Pokemon => "pk",
            Self::Item => "item",
            Self::Points => "points",
            Self::Nothing => "nothing",
            Self::Open => "open",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        [
            Self::Pokemon,
            Self::Item,
            Self::Points,
            Self::Nothing,
            Self::Open,
        ]
        .into_iter()
        .find(|kind| kind.code() == code)
    }

    /// Les sortes qu'un côté propose : ce qu'on demande peut rester ouvert.
    pub fn offered(which: Which) -> &'static [Self] {
        match which {
            Which::Give => &[Self::Pokemon, Self::Item, Self::Points, Self::Nothing],
            Which::Get => &[
                Self::Pokemon,
                Self::Item,
                Self::Points,
                Self::Nothing,
                Self::Open,
            ],
        }
    }
}

/// Ce qu'un côté du brouillon retient. Un Pokémon sans individu : celui qu'on donne est le moins
/// précieux, celui qu'on demande, le destinataire le choisira.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    Points(i64),
    Item {
        key: String,
        quantity: i64,
    },
    Pokemon {
        species: u16,
        individual: Option<i64>,
    },
    Open,
}

impl Choice {
    /// L'écriture de la v1 : `{"kind":"points","amount":3000}`, `{"kind":"pk","id":"16",
    /// "individual":"#12"}`…
    pub fn to_json(&self) -> String {
        let value = match self {
            Self::Points(amount) => json!({ "kind": "points", "amount": amount }),
            Self::Item { key, quantity } => {
                json!({ "kind": "item", "id": key, "quantity": quantity })
            }
            Self::Pokemon {
                species,
                individual,
            } => json!({
                "kind": "pk",
                "id": species.to_string(),
                "individual": individual.map(|id| format!("#{id}")),
            }),
            Self::Open => json!({ "kind": "open" }),
        };
        value.to_string()
    }

    /// Un côté relu ; `None` : vide, ou illisible (il reste à choisir).
    pub fn from_json(text: &str) -> Option<Self> {
        let value: Value = serde_json::from_str(text).ok()?;
        let number = |key: &str| value.get(key).and_then(Value::as_i64);
        Some(match value.get("kind")?.as_str()? {
            "points" => Self::Points(number("amount")?),
            "item" => Self::Item {
                key: value.get("id")?.as_str()?.to_owned(),
                quantity: number("quantity")?,
            },
            "pk" => Self::Pokemon {
                species: value.get("id")?.as_str()?.parse().ok()?,
                individual: value
                    .get("individual")
                    .and_then(Value::as_str)
                    .and_then(|id| id.trim_start_matches('#').parse().ok()),
            },
            "open" => Self::Open,
            _ => return None,
        })
    }

    /// Ce qu'une offre en base redit au brouillon de sa contre-offre : un individu désigné le
    /// reste, un côté ouvert reste ouvert.
    pub fn of_side(side: &Side) -> Self {
        match side {
            Side::Points(amount) => Self::Points(*amount),
            Side::Item { key, quantity } => Self::Item {
                key: key.clone(),
                quantity: *quantity,
            },
            Side::Pokemon(creature) => Self::Pokemon {
                species: creature.species,
                individual: creature.pokemon,
            },
            Side::Open => Self::Open,
        }
    }
}

/// Les côtés de départ d'une contre-offre à `trade` : inversés. Une offre « à son choix » ne
/// demandait rien de précis : ce qu'on donne reste à choisir.
pub fn counter_sides(trade: &Trade) -> (Option<Choice>, Choice) {
    let give = match &trade.request {
        Side::Open => None,
        side => Some(Choice::of_side(side)),
    };
    (give, Choice::of_side(&trade.offer))
}

/// Un montant tapé : « 3000 », « 3 000 », « 3000 points » ; « rien » vaut 0. `None` : pas un nombre.
pub fn parse_amount(text: &str) -> Option<i64> {
    let text = text.trim();
    if text.eq_ignore_ascii_case("rien") {
        return Some(0);
    }
    let lower = text.to_lowercase();
    let digits = ["points", "point", "pts", "pt"]
        .iter()
        .find_map(|unit| lower.strip_suffix(unit))
        .unwrap_or(&lower)
        .trim();
    if digits.is_empty() || !digits.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let compact: String = digits.chars().filter(|c| !c.is_whitespace()).collect();
    if !compact.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    compact.parse().ok()
}

/// L'échéance d'un brouillon ouvert à `now_ms`.
pub fn expires_at(config: &Pokemon, now_ms: i64) -> i64 {
    let minutes = i64::from(config.trade.draft_minutes);
    now_ms.saturating_add(minutes.saturating_mul(60_000))
}

/// Ce qui rend une offre sans objet, ses deux côtés validés : deux côtés à zéro point, ou rien
/// offert contre « à son choix ».
pub fn empty_problem(offer: &Side, request: &Side) -> Option<&'static str> {
    match (offer, request) {
        (Side::Points(0), Side::Open) => Some(EMPTY_OPEN),
        (Side::Points(0), Side::Points(0)) => Some(EMPTY_ZERO),
        _ => None,
    }
}
