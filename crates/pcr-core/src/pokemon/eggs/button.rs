//! Les boutons des œufs : l'œuf en cours (`pk:egg`, depuis Mon aventure), la ponte depuis la fiche
//! d'un parent (`pk:lay`, qui ouvre le choix du partenaire) et ce choix (`pk:layp`, un menu dont la
//! valeur désigne un groupe : espèce, variante, sexe). La fiche et la boîte d'où l'on vient voyagent
//! avec, pour y revenir.

use crate::{ids, pokemon::species::Sex};

/// Un partenaire choisi dans le menu : le plus récent des fertiles du groupe pondra.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice {
    pub species: u16,
    pub shiny: bool,
    pub sex: Option<Sex>,
}

impl Choice {
    /// « 26:1:F », « 132:0: » (Métamorph n'a pas de sexe).
    pub fn encode(self) -> String {
        format!(
            "{}:{}:{}",
            self.species,
            u8::from(self.shiny),
            self.sex.map_or("", Sex::code)
        )
    }

    pub fn parse(value: &str) -> Option<Self> {
        let mut parts = value.split(':');
        let species = parts.next()?.parse().ok()?;
        let shiny = match parts.next()? {
            "0" => false,
            "1" => true,
            _ => return None,
        };
        let sex = match parts.next()? {
            "" => None,
            code => Some(Sex::from_code(code)?),
        };
        parts.next().is_none().then_some(Self {
            species,
            shiny,
            sex,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// `pk:egg` : son œuf, à la place de l'aventure.
    View,
    /// `pk:lay|<pokémon>|<filtre>|<page>` : les partenaires possibles de ce parent.
    Lay {
        pokemon: i64,
        filter: u16,
        page: usize,
    },
    /// `pk:layp|<pokémon>|<filtre>|<page>` : le menu des partenaires ; la valeur arrive avec le clic.
    Partner {
        pokemon: i64,
        filter: u16,
        page: usize,
    },
}

impl Button {
    pub fn parse(custom_id: &str) -> Option<Self> {
        let parsed = ids::Parsed::new(custom_id);
        if parsed.action == "pk:egg" {
            return Some(Self::View);
        }
        let pokemon = parsed.id(0)?;
        let filter = parsed.arg(1)?.parse().ok()?;
        let page = parsed.arg(2)?.parse().ok()?;
        Some(match parsed.action {
            "pk:lay" => Self::Lay {
                pokemon,
                filter,
                page,
            },
            "pk:layp" => Self::Partner {
                pokemon,
                filter,
                page,
            },
            _ => return None,
        })
    }

    pub fn encode(self) -> String {
        match self {
            Self::View => "pk:egg".to_owned(),
            Self::Lay {
                pokemon,
                filter,
                page,
            } => ids::encode("pk:lay", &[&pokemon, &filter, &page]),
            Self::Partner {
                pokemon,
                filter,
                page,
            } => ids::encode("pk:layp", &[&pokemon, &filter, &page]),
        }
    }
}
