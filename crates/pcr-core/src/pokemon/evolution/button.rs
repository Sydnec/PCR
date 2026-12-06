//! Les boutons de l'évolution (`pk:evo…`). Ils portent l'individu, son espèce attendue (un second clic
//! sur un Pokémon qui vient d'évoluer est refusé au lieu de le faire évoluer une seconde fois), puis
//! l'espèce qui filtrait la boîte (0 : toutes) et sa page, pour revenir à la fiche puis à la boîte.

use crate::ids;

/// Le segment de Métamorph : ce n'est pas un objet, mais il tient lieu de sacrifices.
const DITTO: &str = "metamorph";

/// Quelle forme : celle du plan (ou le hasard d'un embranchement), l'écran du choix, ou une forme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Random,
    Choose,
    Form(u16),
}

impl Target {
    fn code(self) -> String {
        match self {
            Self::Random => "r".to_owned(),
            Self::Choose => "c".to_owned(),
            Self::Form(id) => id.to_string(),
        }
    }

    fn from_code(code: &str) -> Option<Self> {
        match code {
            "r" => Some(Self::Random),
            "c" => Some(Self::Choose),
            _ => code.parse().ok().map(Self::Form),
        }
    }
}

/// Qui paie avec les exemplaires : personne, un objet du sac, ou Métamorph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Path<'a> {
    Plain,
    Item(&'a str),
    Ditto,
}

impl<'a> Path<'a> {
    pub fn code(self) -> &'a str {
        match self {
            Self::Plain => "",
            Self::Item(key) => key,
            Self::Ditto => DITTO,
        }
    }

    pub fn from_code(code: &'a str) -> Self {
        match code {
            "" => Self::Plain,
            DITTO => Self::Ditto,
            key => Self::Item(key),
        }
    }

    /// L'objet à consommer, s'il y en a un.
    pub fn item(self) -> Option<&'a str> {
        match self {
            Self::Item(key) => Some(key),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button<'a> {
    /// `pk:evo|<pokémon>|<espèce>|<filtre>|<page>` : l'écran de l'évolution, depuis la fiche.
    Open {
        pokemon: i64,
        species: u16,
        filter: u16,
        page: usize,
    },
    /// `pk:evox|<pokémon>|<espèce>|<filtre>|<page>|<forme>|<aide>|<confirmé>` : l'évolution, ou l'écran du
    /// choix de la forme ; `confirmed` : un verrouillé a été confirmé.
    Run {
        pokemon: i64,
        species: u16,
        filter: u16,
        page: usize,
        target: Target,
        path: Path<'a>,
        confirmed: bool,
    },
    /// `pk:evon|<pokémon>|<espèce>|<filtre>|<page>` : la confirmation d'un verrouillé, refusée.
    Cancel {
        pokemon: i64,
        species: u16,
        filter: u16,
        page: usize,
    },
}

impl<'a> Button<'a> {
    pub fn parse(custom_id: &'a str) -> Option<Self> {
        let parsed = ids::Parsed::new(custom_id);
        let pokemon = parsed.id(0)?;
        let species = parsed.arg(1)?.parse().ok()?;
        let filter = parsed.arg(2)?.parse().ok()?;
        let page = parsed.arg(3)?.parse().ok()?;
        Some(match parsed.action {
            "pk:evo" => Self::Open {
                pokemon,
                species,
                filter,
                page,
            },
            "pk:evox" => Self::Run {
                pokemon,
                species,
                filter,
                page,
                target: Target::from_code(parsed.arg(4)?)?,
                path: Path::from_code(parsed.arg(5)?),
                confirmed: parsed.arg(6)? == "1",
            },
            "pk:evon" => Self::Cancel {
                pokemon,
                species,
                filter,
                page,
            },
            _ => return None,
        })
    }

    pub fn encode(self) -> String {
        match self {
            Self::Open {
                pokemon,
                species,
                filter,
                page,
            } => ids::encode("pk:evo", &[&pokemon, &species, &filter, &page]),
            Self::Run {
                pokemon,
                species,
                filter,
                page,
                target,
                path,
                confirmed,
            } => ids::encode(
                "pk:evox",
                &[
                    &pokemon,
                    &species,
                    &filter,
                    &page,
                    &target.code(),
                    &path.code(),
                    &u8::from(confirmed),
                ],
            ),
            Self::Cancel {
                pokemon,
                species,
                filter,
                page,
            } => ids::encode("pk:evon", &[&pokemon, &species, &filter, &page]),
        }
    }
}
