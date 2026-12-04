//! Les boutons, menus et fenêtres du brouillon (`poke_td_*` en v1, sur des messages privés qui ne
//! survivent pas à la bascule) : `pk:td…`, chacun avec le brouillon qu'il touche. `pk:tdx` ouvre un
//! brouillon depuis la fiche d'un Pokémon, qui y est déjà donné.

use super::{Kind, Which};
use crate::ids;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// `pk:tds|<brouillon>|<côté>` : le menu des sortes de contenu d'un côté.
    Side { draft: i64, which: Which },
    /// `pk:tdb|<brouillon>` : retour à l'écran du brouillon.
    Back { draft: i64 },
    /// `pk:tdg|<brouillon>` : proposer.
    Go { draft: i64 },
    /// `pk:tdc|<brouillon>` : annuler.
    Cancel { draft: i64 },
    /// `pk:tdk|<brouillon>|<côté>` : le menu des sortes.
    Kind { draft: i64, which: Which },
    /// `pk:tdp|<brouillon>|<côté>|<sorte>|<quantité>` : une espèce ou un objet trouvé ; quantité 0
    /// pour une espèce.
    Pick {
        draft: i64,
        which: Which,
        kind: Kind,
        quantity: i64,
    },
    /// `pk:tdi|<brouillon>` : l'individu qu'on donne.
    Individual { draft: i64 },
    /// `pk:tdu|<brouillon>` : le destinataire (aucun : ouvert à tous).
    Target { draft: i64 },
    /// `pk:tdpts|<brouillon>|<côté>` : la fenêtre du montant.
    PointsForm { draft: i64, which: Which },
    /// `pk:tdf|<brouillon>|<côté>|<sorte>` : la fenêtre de recherche.
    FindForm {
        draft: i64,
        which: Which,
        kind: Kind,
    },
    /// `pk:tdx|<pokémon>` : un brouillon qui donne ce Pokémon (sa fiche).
    FromPokemon { pokemon: i64 },
}

impl Button {
    pub fn parse(custom_id: &str) -> Option<Self> {
        let parsed = ids::Parsed::new(custom_id);
        let draft = || parsed.id(0);
        let which = |index| Which::from_code(parsed.arg(index)?);
        let kind = |index| Kind::from_code(parsed.arg(index)?);
        Some(match parsed.action {
            "pk:tds" => Self::Side {
                draft: draft()?,
                which: which(1)?,
            },
            "pk:tdb" => Self::Back { draft: draft()? },
            "pk:tdg" => Self::Go { draft: draft()? },
            "pk:tdc" => Self::Cancel { draft: draft()? },
            "pk:tdk" => Self::Kind {
                draft: draft()?,
                which: which(1)?,
            },
            "pk:tdp" => Self::Pick {
                draft: draft()?,
                which: which(1)?,
                kind: kind(2)?,
                quantity: parsed.arg(3)?.parse().ok()?,
            },
            "pk:tdi" => Self::Individual { draft: draft()? },
            "pk:tdu" => Self::Target { draft: draft()? },
            "pk:tdpts" => Self::PointsForm {
                draft: draft()?,
                which: which(1)?,
            },
            "pk:tdf" => Self::FindForm {
                draft: draft()?,
                which: which(1)?,
                kind: kind(2)?,
            },
            "pk:tdx" => Self::FromPokemon {
                pokemon: parsed.id(0)?,
            },
            _ => return None,
        })
    }

    pub fn encode(self) -> String {
        match self {
            Self::Side { draft, which } => ids::encode("pk:tds", &[&draft, &which.code()]),
            Self::Back { draft } => ids::encode("pk:tdb", &[&draft]),
            Self::Go { draft } => ids::encode("pk:tdg", &[&draft]),
            Self::Cancel { draft } => ids::encode("pk:tdc", &[&draft]),
            Self::Kind { draft, which } => ids::encode("pk:tdk", &[&draft, &which.code()]),
            Self::Pick {
                draft,
                which,
                kind,
                quantity,
            } => ids::encode("pk:tdp", &[&draft, &which.code(), &kind.code(), &quantity]),
            Self::Individual { draft } => ids::encode("pk:tdi", &[&draft]),
            Self::Target { draft } => ids::encode("pk:tdu", &[&draft]),
            Self::PointsForm { draft, which } => ids::encode("pk:tdpts", &[&draft, &which.code()]),
            Self::FindForm { draft, which, kind } => {
                ids::encode("pk:tdf", &[&draft, &which.code(), &kind.code()])
            }
            Self::FromPokemon { pokemon } => ids::encode("pk:tdx", &[&pokemon]),
        }
    }
}
