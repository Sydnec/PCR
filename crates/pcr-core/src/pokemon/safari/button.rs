//! Les boutons du parc, repris de la v1 tels quels : `poke_safari_enter` vit sur le message public
//! du parc, les autres sur l'éphémère de la visite. Tout ce qu'ils désignent vit en base (la visite,
//! son jeton `actions_left`) : ils répondent encore après un redémarrage.

use crate::ids;

/// L'entrée que le choix des générations prépare : l'entrée offerte d'un parc, ou l'entrée payante.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Park { park: i64 },
    Paid,
}

impl Mode {
    fn parse(mode: &str, park: Option<&str>) -> Option<Self> {
        match mode {
            "park" => Some(Self::Park {
                park: park?.parse().ok().filter(|id| *id > 0)?,
            }),
            "paid" => Some(Self::Paid),
            _ => None,
        }
    }

    fn fields(self) -> (&'static str, i64) {
        match self {
            Self::Park { park } => ("park", park),
            // La v1 posait 0 : une entrée payante n'a pas de parc derrière elle.
            Self::Paid => ("paid", 0),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Button {
    /// « Entrer dans le parc », sur le message public.
    Enter {
        park: i64,
    },
    /// Le menu des générations visées ; le choix arrive avec le clic.
    Generations {
        mode: Mode,
    },
    /// Entrer, avec les générations choisies (« 1,2 »), revalidées au clic.
    Go {
        mode: Mode,
        generations: String,
    },
    /// Renoncer à l'entrée payante : rien n'a été débité.
    Cancel,
    /// Une action ; `token` est `actions_left` au moment de l'écran : il ne sert qu'une fois.
    Ball {
        session: i64,
        token: i64,
    },
    Bait {
        session: i64,
        token: i64,
    },
    Flee {
        session: i64,
        token: i64,
    },
    /// Publier le bilan dans le salon.
    Share {
        session: i64,
    },
    /// Mettre la visite en direct dans le salon.
    Live {
        session: i64,
    },
}

impl Button {
    pub fn parse(custom_id: &str) -> Option<Self> {
        let parsed = ids::Parsed::new(custom_id);
        let action = |session| -> Option<(i64, i64)> { Some((session?, parsed.id(1)?)) };
        Some(match parsed.action {
            "poke_safari_enter" => Self::Enter {
                park: parsed.id(0)?,
            },
            "poke_safari_gens" => Self::Generations {
                mode: Mode::parse(parsed.arg(0)?, parsed.arg(1))?,
            },
            "poke_safari_go" => Self::Go {
                mode: Mode::parse(parsed.arg(0)?, parsed.arg(1))?,
                generations: parsed.arg(2).unwrap_or_default().to_owned(),
            },
            "poke_safari_cancel" => Self::Cancel,
            "poke_safari_ball" => {
                let (session, token) = action(parsed.id(0))?;
                Self::Ball { session, token }
            }
            "poke_safari_bait" => {
                let (session, token) = action(parsed.id(0))?;
                Self::Bait { session, token }
            }
            "poke_safari_flee" => {
                let (session, token) = action(parsed.id(0))?;
                Self::Flee { session, token }
            }
            "poke_safari_share" => Self::Share {
                session: parsed.id(0)?,
            },
            "poke_safari_live" => Self::Live {
                session: parsed.id(0)?,
            },
            _ => return None,
        })
    }

    pub fn encode(&self) -> String {
        match self {
            Self::Enter { park } => ids::encode("poke_safari_enter", &[park]),
            Self::Generations { mode } => {
                let (mode, park) = mode.fields();
                ids::encode("poke_safari_gens", &[&mode, &park])
            }
            Self::Go { mode, generations } => {
                let (mode, park) = mode.fields();
                ids::encode("poke_safari_go", &[&mode, &park, generations])
            }
            Self::Cancel => "poke_safari_cancel".to_owned(),
            Self::Ball { session, token } => ids::encode("poke_safari_ball", &[session, token]),
            Self::Bait { session, token } => ids::encode("poke_safari_bait", &[session, token]),
            Self::Flee { session, token } => ids::encode("poke_safari_flee", &[session, token]),
            Self::Share { session } => ids::encode("poke_safari_share", &[session]),
            Self::Live { session } => ids::encode("poke_safari_live", &[session]),
        }
    }

    /// L'action jouée par ce bouton, avec sa visite et son jeton.
    pub fn action(&self) -> Option<(super::Action, i64, i64)> {
        match *self {
            Self::Ball { session, token } => Some((super::Action::Ball, session, token)),
            Self::Bait { session, token } => Some((super::Action::Bait, session, token)),
            Self::Flee { session, token } => Some((super::Action::Flee, session, token)),
            _ => None,
        }
    }
}
