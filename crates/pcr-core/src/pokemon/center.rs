//! Le Centre Pokémon : le message permanent du salon du jeu (ADR 0007), d'où chacun ouvre en privé
//! son Pokédex ou son aventure. Ses boutons ne portent personne : ils répondent à celui qui clique.

use crate::ids;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// `pk:hub|dex` : le Pokédex de celui qui clique.
    Pokedex,
    /// `pk:hub|adv` : son aventure.
    Adventure,
}

impl Button {
    pub fn parse(custom_id: &str) -> Option<Self> {
        let parsed = ids::Parsed::new(custom_id);
        if parsed.action != "pk:hub" {
            return None;
        }
        match parsed.arg(0)? {
            "dex" => Some(Self::Pokedex),
            "adv" => Some(Self::Adventure),
            _ => None,
        }
    }

    pub fn encode(self) -> String {
        let target = match self {
            Self::Pokedex => "dex",
            Self::Adventure => "adv",
        };
        ids::encode("pk:hub", &[&target])
    }
}
