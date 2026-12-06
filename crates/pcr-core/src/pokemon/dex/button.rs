//! Les boutons et menus des panneaux du Pokédex (`pk:dex…`) : ils portent le dresseur affiché, les
//! filtres encodés et la page, tout ce qu'il faut pour redessiner le panneau sans rien garder en
//! mémoire.

use super::Key;
use crate::ids;

/// Le préfixe des panneaux du jeu, qui remplacent les panneaux éphémères de `/pk`.
pub const PREFIX: &str = "pk:";
/// Le numéro de page, un bouton grisé qu'on ne clique jamais.
pub const NOOP: &str = "pk:noop";

/// Ce qui distingue deux boutons qui visent la même page : Discord refuse un message dont deux
/// boutons partagent un `custom_id`, et sur une ou deux pages, ◀ et ▶ visent la même.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nav {
    Previous,
    Next,
    /// Le retour au Pokédex depuis le classement ou les lettres de Zarbi (à la boîte depuis une
    /// fiche).
    Back,
    /// L'ouverture d'une liste depuis un autre panneau (la boîte depuis Mon aventure).
    Open,
}

impl Nav {
    pub fn code(self) -> &'static str {
        match self {
            Self::Previous => "prev",
            Self::Next => "next",
            Self::Back => "back",
            Self::Open => "open",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        [Self::Previous, Self::Next, Self::Back, Self::Open]
            .into_iter()
            .find(|nav| nav.code() == code)
    }
}

/// Les boutons et menus du panneau du Pokédex. Chacun porte le dresseur affiché et les filtres en
/// cours (encodés, relus par [`Filters::decode`]) : c'est tout ce qu'il faut pour redessiner la page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button<'a> {
    /// `pk:dex|<dresseur>|<filtres>|<page>|<sens>`.
    Page {
        user: i64,
        filters: &'a str,
        page: usize,
        nav: Nav,
    },
    /// `pk:dext|<dresseur>|<filtres>|<filtre>` : une bascule (possédées, shiny).
    Toggle {
        user: i64,
        filters: &'a str,
        key: Key,
    },
    /// `pk:dexs|<dresseur>|<filtres>|<filtre>` : un menu ; la valeur choisie arrive avec le clic.
    Select {
        user: i64,
        filters: &'a str,
        key: Key,
    },
    /// `pk:dexr|<dresseur>|<filtres>|<page>` : le classement, avec de quoi revenir à la page.
    Ranking {
        user: i64,
        filters: &'a str,
        page: usize,
    },
    /// `pk:dexz|<dresseur>|<filtres>|<page>` : les lettres de Zarbi du dresseur, idem.
    Letters {
        user: i64,
        filters: &'a str,
        page: usize,
    },
}

/// La valeur « tous » d'un menu de filtre : aucune valeur de filtre ne s'écrit ainsi.
pub const ALL: &str = "all";

impl<'a> Button<'a> {
    pub fn parse(custom_id: &'a str) -> Option<Self> {
        let parsed = ids::Parsed::new(custom_id);
        let user = parsed.id(0)?;
        let filters = parsed.arg(1)?;
        let page = || parsed.arg(2)?.parse().ok();
        let key = || Key::from_code(parsed.arg(2)?);
        Some(match parsed.action {
            "pk:dex" => Self::Page {
                user,
                filters,
                page: page()?,
                nav: Nav::from_code(parsed.arg(3)?)?,
            },
            "pk:dext" => Self::Toggle {
                user,
                filters,
                key: key()?,
            },
            "pk:dexs" => Self::Select {
                user,
                filters,
                key: key()?,
            },
            "pk:dexr" => Self::Ranking {
                user,
                filters,
                page: page()?,
            },
            "pk:dexz" => Self::Letters {
                user,
                filters,
                page: page()?,
            },
            _ => return None,
        })
    }

    pub fn encode(self) -> String {
        match self {
            Self::Page {
                user,
                filters,
                page,
                nav,
            } => ids::encode("pk:dex", &[&user, &filters, &page, &nav.code()]),
            Self::Toggle { user, filters, key } => {
                ids::encode("pk:dext", &[&user, &filters, &key.code()])
            }
            Self::Select { user, filters, key } => {
                ids::encode("pk:dexs", &[&user, &filters, &key.code()])
            }
            Self::Ranking {
                user,
                filters,
                page,
            } => ids::encode("pk:dexr", &[&user, &filters, &page]),
            Self::Letters {
                user,
                filters,
                page,
            } => ids::encode("pk:dexz", &[&user, &filters, &page]),
        }
    }
}
