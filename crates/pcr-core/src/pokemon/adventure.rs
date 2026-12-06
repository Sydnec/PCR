//! Mon aventure (`/pokemon`, clic droit › Aventure) : le panneau privé d'où un dresseur ouvre sa
//! boîte, son sac et son Pokédex. Celui d'un autre dresseur se lit sans rien pouvoir y changer.
//! Les boutons portent le dresseur regardé : ils répondent encore après un redémarrage.

use crate::ids;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// `pk:adv|<dresseur>` : le panneau, à la place de la boîte ou du sac.
    Home { user: i64 },
    /// `pk:bag|<dresseur>` : le sac.
    Bag { user: i64 },
    /// `pk:advd|<dresseur>` : son Pokédex, dans un nouveau panneau (l'aventure reste ouverte).
    Pokedex { user: i64 },
}

impl Button {
    pub fn parse(custom_id: &str) -> Option<Self> {
        let parsed = ids::Parsed::new(custom_id);
        let user = parsed.id(0)?;
        Some(match parsed.action {
            "pk:adv" => Self::Home { user },
            "pk:bag" => Self::Bag { user },
            "pk:advd" => Self::Pokedex { user },
            _ => return None,
        })
    }

    pub fn encode(self) -> String {
        match self {
            Self::Home { user } => ids::encode("pk:adv", &[&user]),
            Self::Bag { user } => ids::encode("pk:bag", &[&user]),
            Self::Pokedex { user } => ids::encode("pk:advd", &[&user]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pokemon::{dex::Nav, pc};

    /// Chaque bouton se relit tel qu'il s'écrit, et aucun préfixe n'en avale un autre.
    #[test]
    fn every_panel_button_reads_back_as_written() {
        for button in [
            Button::Home { user: 7 },
            Button::Bag { user: 7 },
            Button::Pokedex { user: 7 },
        ] {
            assert_eq!(Button::parse(&button.encode()), Some(button));
            assert_eq!(pc::Button::parse(&button.encode()), None);
        }
        for button in [
            pc::Button::Page {
                user: 7,
                species: 25,
                page: 3,
                nav: Nav::Open,
            },
            pc::Button::Pick {
                user: 7,
                species: 0,
                page: 1,
            },
            pc::Button::Individual {
                user: 7,
                pokemon: 12,
                species: 25,
                page: 2,
            },
            pc::Button::Filter { user: 7 },
            pc::Button::FilterForm { user: 7 },
            pc::Button::Lock {
                pokemon: 12,
                species: 0,
                page: 0,
            },
            pc::Button::Rename {
                pokemon: 12,
                species: 25,
                page: 2,
            },
            pc::Button::RenameForm {
                pokemon: 12,
                species: 25,
                page: 2,
            },
        ] {
            assert_eq!(pc::Button::parse(&button.encode()), Some(button));
            assert_eq!(Button::parse(&button.encode()), None);
        }
        assert_eq!(
            super::super::center::Button::parse("pk:hub|dex"),
            Some(super::super::center::Button::Pokedex)
        );
        // Un dresseur trafiqué ne se lit pas.
        assert_eq!(Button::parse("pk:adv|0"), None);
        assert_eq!(pc::Button::parse("pk:lock|-3|0|0"), None);
    }
}
