//! Les boutons, menus et modales de la boîte et de la fiche d'un individu (`pk:box…`). Ils portent
//! le dresseur regardé, l'espèce qui filtre (0 : toutes) et la page : de quoi redessiner la boîte,
//! ou y revenir depuis une fiche, sans rien garder en mémoire.
//!
//! Le verrou et le surnom ne portent pas de dresseur : ils agissent toujours sur la boîte de celui
//! qui clique, et seul le propriétaire voit ces boutons.

use super::many::Act;
use crate::{ids, pokemon::dex::Nav};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// `pk:box|<dresseur>|<espèce>|<page>|<sens>` : une page de la boîte.
    Page {
        user: i64,
        species: u16,
        page: usize,
        nav: Nav,
    },
    /// `pk:boxi|<dresseur>|<espèce>|<page>` : le menu des individus de la page ; la valeur choisie
    /// (le numéro du Pokémon) arrive avec le clic.
    Pick {
        user: i64,
        species: u16,
        page: usize,
    },
    /// `pk:ind|<dresseur>|<pokémon>|<espèce>|<page>` : la fiche d'un Pokémon (le retour depuis la
    /// confirmation d'une revente).
    Individual {
        user: i64,
        pokemon: i64,
        species: u16,
        page: usize,
    },
    /// `pk:boxm|<espèce>|<page>` : le menu à choix multiples de sa propre boîte ; les numéros
    /// choisis arrivent avec le clic.
    Select { species: u16, page: usize },
    /// `pk:boxa|<action>|<espèce>|<page>|<masque>|<empreinte>` : une action sur la sélection de sa
    /// propre boîte (`many`).
    Many {
        act: Act,
        species: u16,
        page: usize,
        mask: u32,
        check: u32,
    },
    /// `pk:boxf|<dresseur>` : la modale qui choisit l'espèce.
    Filter { user: i64 },
    /// `pk:boxfm|<dresseur>` : cette modale, envoyée.
    FilterForm { user: i64 },
    /// `pk:lock|<pokémon>|<espèce>|<page>` : verrouille ou déverrouille.
    Lock {
        pokemon: i64,
        species: u16,
        page: usize,
    },
    /// `pk:nick|<pokémon>|<espèce>|<page>` : la modale du surnom.
    Rename {
        pokemon: i64,
        species: u16,
        page: usize,
    },
    /// `pk:nickm|<pokémon>|<espèce>|<page>` : cette modale, envoyée.
    RenameForm {
        pokemon: i64,
        species: u16,
        page: usize,
    },
}

impl Button {
    pub fn parse(custom_id: &str) -> Option<Self> {
        let parsed = ids::Parsed::new(custom_id);
        let species = || parsed.arg(1)?.parse::<u16>().ok();
        let page = || parsed.arg(2)?.parse::<usize>().ok();
        Some(match parsed.action {
            "pk:box" => Self::Page {
                user: parsed.id(0)?,
                species: species()?,
                page: page()?,
                nav: Nav::from_code(parsed.arg(3)?)?,
            },
            "pk:boxi" => Self::Pick {
                user: parsed.id(0)?,
                species: species()?,
                page: page()?,
            },
            "pk:ind" => Self::Individual {
                user: parsed.id(0)?,
                pokemon: parsed.id(1)?,
                species: parsed.arg(2)?.parse().ok()?,
                page: parsed.arg(3)?.parse().ok()?,
            },
            "pk:boxm" => Self::Select {
                species: parsed.arg(0)?.parse().ok()?,
                page: parsed.arg(1)?.parse().ok()?,
            },
            "pk:boxa" => Self::Many {
                act: Act::from_code(parsed.arg(0)?)?,
                species: species()?,
                page: page()?,
                mask: parsed.arg(3)?.parse().ok()?,
                check: parsed.arg(4)?.parse().ok()?,
            },
            "pk:boxf" => Self::Filter {
                user: parsed.id(0)?,
            },
            "pk:boxfm" => Self::FilterForm {
                user: parsed.id(0)?,
            },
            "pk:lock" => Self::Lock {
                pokemon: parsed.id(0)?,
                species: species()?,
                page: page()?,
            },
            "pk:nick" => Self::Rename {
                pokemon: parsed.id(0)?,
                species: species()?,
                page: page()?,
            },
            "pk:nickm" => Self::RenameForm {
                pokemon: parsed.id(0)?,
                species: species()?,
                page: page()?,
            },
            _ => return None,
        })
    }

    pub fn encode(self) -> String {
        match self {
            Self::Page {
                user,
                species,
                page,
                nav,
            } => ids::encode("pk:box", &[&user, &species, &page, &nav.code()]),
            Self::Pick {
                user,
                species,
                page,
            } => ids::encode("pk:boxi", &[&user, &species, &page]),
            Self::Individual {
                user,
                pokemon,
                species,
                page,
            } => ids::encode("pk:ind", &[&user, &pokemon, &species, &page]),
            Self::Select { species, page } => ids::encode("pk:boxm", &[&species, &page]),
            Self::Many {
                act,
                species,
                page,
                mask,
                check,
            } => ids::encode("pk:boxa", &[&act.code(), &species, &page, &mask, &check]),
            Self::Filter { user } => ids::encode("pk:boxf", &[&user]),
            Self::FilterForm { user } => ids::encode("pk:boxfm", &[&user]),
            Self::Lock {
                pokemon,
                species,
                page,
            } => ids::encode("pk:lock", &[&pokemon, &species, &page]),
            Self::Rename {
                pokemon,
                species,
                page,
            } => ids::encode("pk:nick", &[&pokemon, &species, &page]),
            Self::RenameForm {
                pokemon,
                species,
                page,
            } => ids::encode("pk:nickm", &[&pokemon, &species, &page]),
        }
    }
}
