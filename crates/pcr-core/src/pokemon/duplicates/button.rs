//! Les boutons des doublons : les pages d'une liste (`pk:dup` : les doublons d'un dresseur,
//! `pk:dups` : qui a une espèce en double), la réserve d'évolution portée en drapeau, le menu de la
//! revente en lot (`pk:duplot`) et sa modale (`pk:duplotq`). Tout se redessine depuis le `custom_id`.

use crate::{ids, pokemon::dex::Nav};

/// Ce que la liste parcourt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Les doublons d'un dresseur.
    Trainer(i64),
    /// Les dresseurs qui ont l'espèce en double.
    Species(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// `pk:dup|<dresseur>|<page>|<réserve>|<sens>`, `pk:dups|<espèce>|<page>|<réserve>|<sens>`.
    Page {
        scope: Scope,
        page: usize,
        keep: bool,
        nav: Nav,
    },
    /// `pk:duplot|<page>|<réserve>` : le menu de ses espèces à revendre en lot ; l'espèce arrive
    /// avec le clic. La liste revient à la même page.
    Lot { page: usize, keep: bool },
    /// `pk:duplotq|<espèce>|<page>|<réserve>` : la modale de la quantité, envoyée.
    LotForm {
        species: u16,
        page: usize,
        keep: bool,
    },
}

fn flag(keep: bool) -> &'static str {
    if keep { "1" } else { "0" }
}

fn read_flag(value: &str) -> Option<bool> {
    match value {
        "0" => Some(false),
        "1" => Some(true),
        _ => None,
    }
}

impl Button {
    pub fn parse(custom_id: &str) -> Option<Self> {
        let parsed = ids::Parsed::new(custom_id);
        Some(match parsed.action {
            "pk:dup" | "pk:dups" => {
                let scope = if parsed.action == "pk:dup" {
                    Scope::Trainer(parsed.id(0)?)
                } else {
                    Scope::Species(parsed.arg(0)?.parse().ok()?)
                };
                Self::Page {
                    scope,
                    page: parsed.arg(1)?.parse().ok()?,
                    keep: read_flag(parsed.arg(2)?)?,
                    nav: Nav::from_code(parsed.arg(3)?)?,
                }
            }
            "pk:duplot" => Self::Lot {
                page: parsed.arg(0)?.parse().ok()?,
                keep: read_flag(parsed.arg(1)?)?,
            },
            "pk:duplotq" => Self::LotForm {
                species: parsed.arg(0)?.parse().ok()?,
                page: parsed.arg(1)?.parse().ok()?,
                keep: read_flag(parsed.arg(2)?)?,
            },
            _ => return None,
        })
    }

    pub fn encode(self) -> String {
        match self {
            Self::Page {
                scope,
                page,
                keep,
                nav,
            } => match scope {
                Scope::Trainer(user) => {
                    ids::encode("pk:dup", &[&user, &page, &flag(keep), &nav.code()])
                }
                Scope::Species(species) => {
                    ids::encode("pk:dups", &[&species, &page, &flag(keep), &nav.code()])
                }
            },
            Self::Lot { page, keep } => ids::encode("pk:duplot", &[&page, &flag(keep)]),
            Self::LotForm {
                species,
                page,
                keep,
            } => ids::encode("pk:duplotq", &[&species, &page, &flag(keep)]),
        }
    }
}
