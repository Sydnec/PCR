//! Les boutons et menus de la comparaison : chacun porte ce que les autres décidaient déjà (les deux
//! côtés choisis, la réserve, la page), si bien que le panneau se relit en base à chaque clic.
//! `pk:cmp` (pages), `pk:cmpg` et `pk:cmpr` (le côté choisi), `pk:cmpo` (proposer l'échange choisi), `pk:cmpt` (avec qui échanger) et
//! `pk:cmptp` (son menu), `pk:cmpn` (à qui manque une espèce).

use crate::{ids, pokemon::dex::Nav};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// `pk:cmp|<partenaire>|<donné>|<reçu>|<réserve>|<page>|<sens>` ; 0 : rien de choisi.
    View {
        partner: i64,
        give: u16,
        get: u16,
        keep: bool,
        page: usize,
        nav: Nav,
    },
    /// `pk:cmpg|<partenaire>|<reçu>|<réserve>|<page>` : le menu de ce que je donne.
    Give {
        partner: i64,
        get: u16,
        keep: bool,
        page: usize,
    },
    /// `pk:cmpr|<partenaire>|<donné>|<réserve>|<page>` : le menu de ce que je reçois.
    Get {
        partner: i64,
        give: u16,
        keep: bool,
        page: usize,
    },
    /// `pk:cmpo|<partenaire>|<donné>|<reçu>|<réserve>` : proposer l'échange choisi.
    Propose {
        partner: i64,
        give: u16,
        get: u16,
        keep: bool,
    },
    /// `pk:cmpt|<réserve>|<page>|<sens>` : avec qui échanger.
    Partners { keep: bool, page: usize, nav: Nav },
    /// `pk:cmptp|<réserve>` : le menu qui ouvre la comparaison avec un partenaire de la page.
    Pick { keep: bool },
    /// `pk:cmpn|<espèce>|<réserve>|<page>|<sens>` : à qui manque une espèce.
    Needers {
        species: u16,
        keep: bool,
        page: usize,
        nav: Nav,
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
        let number = |index: usize| -> Option<u16> { parsed.arg(index)?.parse().ok() };
        let page = |index: usize| -> Option<usize> { parsed.arg(index)?.parse().ok() };
        let keep = |index: usize| read_flag(parsed.arg(index)?);
        let nav = |index: usize| Nav::from_code(parsed.arg(index)?);
        Some(match parsed.action {
            "pk:cmp" => Self::View {
                partner: parsed.id(0)?,
                give: number(1)?,
                get: number(2)?,
                keep: keep(3)?,
                page: page(4)?,
                nav: nav(5)?,
            },
            "pk:cmpg" => Self::Give {
                partner: parsed.id(0)?,
                get: number(1)?,
                keep: keep(2)?,
                page: page(3)?,
            },
            "pk:cmpr" => Self::Get {
                partner: parsed.id(0)?,
                give: number(1)?,
                keep: keep(2)?,
                page: page(3)?,
            },
            "pk:cmpo" => Self::Propose {
                partner: parsed.id(0)?,
                give: number(1)?,
                get: number(2)?,
                keep: keep(3)?,
            },
            "pk:cmpt" => Self::Partners {
                keep: keep(0)?,
                page: page(1)?,
                nav: nav(2)?,
            },
            "pk:cmptp" => Self::Pick { keep: keep(0)? },
            "pk:cmpn" => Self::Needers {
                species: number(0)?,
                keep: keep(1)?,
                page: page(2)?,
                nav: nav(3)?,
            },
            _ => return None,
        })
    }

    pub fn encode(self) -> String {
        match self {
            Self::View {
                partner,
                give,
                get,
                keep,
                page,
                nav,
            } => ids::encode(
                "pk:cmp",
                &[&partner, &give, &get, &flag(keep), &page, &nav.code()],
            ),
            Self::Give {
                partner,
                get,
                keep,
                page,
            } => ids::encode("pk:cmpg", &[&partner, &get, &flag(keep), &page]),
            Self::Get {
                partner,
                give,
                keep,
                page,
            } => ids::encode("pk:cmpr", &[&partner, &give, &flag(keep), &page]),
            Self::Propose {
                partner,
                give,
                get,
                keep,
            } => ids::encode("pk:cmpo", &[&partner, &give, &get, &flag(keep)]),
            Self::Partners { keep, page, nav } => {
                ids::encode("pk:cmpt", &[&flag(keep), &page, &nav.code()])
            }
            Self::Pick { keep } => ids::encode("pk:cmptp", &[&flag(keep)]),
            Self::Needers {
                species,
                keep,
                page,
                nav,
            } => ids::encode("pk:cmpn", &[&species, &flag(keep), &page, &nav.code()]),
        }
    }
}
