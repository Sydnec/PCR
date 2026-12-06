//! Les boutons du message public d'une offre, repris de la v1 tels quels (ils restent sur les
//! messages déjà publiés) : `poke_trade_accept`, `poke_trade_decline`, `poke_trade_cancel`,
//! `poke_trade_counter`, et le menu privé du destinataire, `poke_trade_pick`.

use crate::ids;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Accept {
        trade: i64,
    },
    Decline {
        trade: i64,
    },
    Cancel {
        trade: i64,
    },
    Counter {
        trade: i64,
    },
    /// Le menu où le destinataire choisit le Pokémon qu'il donne ; la valeur arrive avec le clic.
    Pick {
        trade: i64,
    },
}

impl Button {
    pub fn parse(custom_id: &str) -> Option<Self> {
        let parsed = ids::Parsed::new(custom_id);
        let trade = parsed.id(0)?;
        Some(match parsed.action {
            "poke_trade_accept" => Self::Accept { trade },
            "poke_trade_decline" => Self::Decline { trade },
            "poke_trade_cancel" => Self::Cancel { trade },
            "poke_trade_counter" => Self::Counter { trade },
            "poke_trade_pick" => Self::Pick { trade },
            _ => return None,
        })
    }

    pub fn encode(self) -> String {
        let (action, trade) = match self {
            Self::Accept { trade } => ("poke_trade_accept", trade),
            Self::Decline { trade } => ("poke_trade_decline", trade),
            Self::Cancel { trade } => ("poke_trade_cancel", trade),
            Self::Counter { trade } => ("poke_trade_counter", trade),
            Self::Pick { trade } => ("poke_trade_pick", trade),
        };
        ids::encode(action, &[&trade])
    }
}
