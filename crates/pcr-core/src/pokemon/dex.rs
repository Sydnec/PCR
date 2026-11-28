//! Le Pokédex : ses filtres, ceux du site (rareté, génération, type, obtention, possédées, shiny),
//! calculés avec les mêmes fonctions que les tirages (`rarity_of`, `Draw::obtention`), sa pagination,
//! sa progression et les boutons de ses panneaux (`pk:dex…`).
//!
//! Les filtres se choisissent dans le panneau (menus et bascules), pas en options de commande, et
//! voyagent dans le `custom_id` (`r:RARE,g:2`) : rien n'est gardé en mémoire, et un clic répond
//! encore après un redémarrage. Une valeur que le Pokédex ne propose plus (une génération refermée,
//! un `custom_id` abîmé) ne filtre pas, plutôt que de tout vider.

use super::{
    display,
    rarity::{Rarity, rarity_of},
    species::{self, Species},
    weights::{Draw, Obtention},
};
use crate::ids;

/// Un filtre du Pokédex.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Rarity,
    Generation,
    Type,
    Obtention,
    /// Possédées ou manquantes.
    View,
    Shiny,
}

impl Key {
    /// L'ordre d'écriture dans le `custom_id`, de lecture dans la description, et celui des menus.
    pub const ALL: [Self; 6] = [
        Self::Rarity,
        Self::Generation,
        Self::Type,
        Self::Obtention,
        Self::View,
        Self::Shiny,
    ];

    /// La lettre du filtre dans le `custom_id`, celle de la v1.
    pub fn code(self) -> &'static str {
        match self {
            Self::Rarity => "r",
            Self::Generation => "g",
            Self::Type => "t",
            Self::Obtention => "o",
            Self::View => "v",
            Self::Shiny => "s",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|key| key.code() == code)
    }

    /// Ce que dit le filtre quand il ne retient rien : le menu au repos, la bascule sur « tous ».
    pub fn all_label(self) -> &'static str {
        match self {
            Self::Rarity => "Toutes les raretés",
            Self::Generation => "Toutes les générations",
            Self::Type => "Tous les types",
            Self::Obtention => "Toutes les obtentions",
            Self::View => "Possédées ou non",
            Self::Shiny => "Shiny ou non",
        }
    }

    fn index(self) -> usize {
        match self {
            Self::Rarity => 0,
            Self::Generation => 1,
            Self::Type => 2,
            Self::Obtention => 3,
            Self::View => 4,
            Self::Shiny => 5,
        }
    }
}

/// Une valeur qu'un filtre propose, et son libellé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

impl Choice {
    fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
        }
    }
}

const VIEW_OWNED: &str = "owned";
const VIEW_MISSING: &str = "missing";
const SHINY_OWNED: &str = "1";
const SHINY_MISSING: &str = "0";

/// « 1ʳᵉ », « 2ᵉ » : l'ordinal d'une génération tel que l'écrivent le Pokédex et ses refus.
pub fn ordinal(generation: u8) -> String {
    if generation == 1 {
        "1ʳᵉ".to_owned()
    } else {
        format!("{generation}ᵉ")
    }
}

fn obtention_label(obtention: Obtention) -> &'static str {
    match obtention {
        Obtention::Wild => "À l'état sauvage",
        Obtention::Evolution => "Par évolution",
        Obtention::Egg => "Dans un œuf",
    }
}

/// Ce que chaque filtre propose, d'après les espèces des générations ouvertes : on ne propose pas une
/// rareté ou un type que personne ne peut avoir.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Catalog {
    choices: [Vec<Choice>; 6],
}

impl Catalog {
    pub fn new(draw: &Draw<'_>) -> Self {
        let open: Vec<&'static Species> = species::all(draw.generation).collect();
        let rarities = [
            Rarity::Common,
            Rarity::Uncommon,
            Rarity::Rare,
            Rarity::VeryRare,
            Rarity::Legendary,
        ]
        .into_iter()
        .filter(|rarity| {
            open.iter()
                .any(|species| rarity_of(species, draw.config) == *rarity)
        })
        .map(|rarity| Choice::new(rarity.key(), rarity.label()))
        .collect();
        let mut generations: Vec<u8> = open.iter().map(|species| species.generation).collect();
        generations.sort_unstable();
        generations.dedup();
        let generations = generations
            .into_iter()
            .map(|generation| {
                Choice::new(
                    generation.to_string(),
                    format!("{} génération", ordinal(generation)),
                )
            })
            .collect();
        let types = display::types()
            .filter(|name| open.iter().any(|species| species.types.contains(name)))
            .map(|name| Choice::new(name, name))
            .collect();
        let obtentions = [Obtention::Wild, Obtention::Evolution, Obtention::Egg]
            .into_iter()
            .filter(|obtention| {
                open.iter()
                    .any(|species| draw.obtention(species) == *obtention)
            })
            .map(|obtention| Choice::new(obtention.key(), obtention_label(obtention)))
            .collect();
        Self {
            choices: [
                rarities,
                generations,
                types,
                obtentions,
                vec![
                    Choice::new(VIEW_OWNED, "Possédées"),
                    Choice::new(VIEW_MISSING, "Manquantes"),
                ],
                vec![
                    Choice::new(SHINY_OWNED, "Shiny possédé"),
                    Choice::new(SHINY_MISSING, "Pas encore shiny"),
                ],
            ],
        }
    }

    pub fn choices(&self, key: Key) -> &[Choice] {
        &self.choices[key.index()]
    }

    fn find(&self, key: Key, value: &str) -> Option<&Choice> {
        self.choices(key)
            .iter()
            .find(|choice| choice.value == value)
    }
}

/// Ce qu'un dresseur possède d'une espèce : normaux et shiny.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Owned {
    pub normal: i64,
    pub shiny: i64,
}

impl Owned {
    /// Une entrée de Pokédex est une espèce, shiny ou non.
    pub fn any(self) -> bool {
        self.normal > 0 || self.shiny > 0
    }
}

/// Les filtres en cours : au plus une valeur par filtre, toujours une de celles que le catalogue
/// propose.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filters {
    values: [Option<String>; 6],
}

impl Filters {
    /// « r:RARE,g:2 ». Ce que le catalogue ne propose pas est ignoré.
    pub fn decode(code: &str, catalog: &Catalog) -> Self {
        let mut filters = Self::default();
        for part in code.split(',') {
            let Some((key, value)) = part.split_once(':') else {
                continue;
            };
            if let Some(key) = Key::from_code(key) {
                filters = filters.set(key, Some(value), catalog);
            }
        }
        filters
    }

    pub fn encode(&self) -> String {
        Key::ALL
            .into_iter()
            .filter_map(|key| Some(format!("{}:{}", key.code(), self.get(key)?)))
            .collect::<Vec<_>>()
            .join(",")
    }

    pub fn get(&self, key: Key) -> Option<&str> {
        self.values[key.index()].as_deref()
    }

    pub fn is_empty(&self) -> bool {
        self.values.iter().all(Option::is_none)
    }

    /// Pose ou retire (`None`) un filtre ; une valeur que le catalogue ne propose pas le retire.
    #[must_use]
    pub fn set(mut self, key: Key, value: Option<&str>, catalog: &Catalog) -> Self {
        self.values[key.index()] = value
            .and_then(|value| catalog.find(key, value))
            .map(|choice| choice.value.clone());
        self
    }

    /// Une bascule passe à la valeur suivante, puis revient à « tous ».
    #[must_use]
    pub fn toggle(self, key: Key, catalog: &Catalog) -> Self {
        let choices = catalog.choices(key);
        let next = match self.get(key) {
            None => choices.first(),
            Some(current) => choices
                .iter()
                .position(|choice| choice.value == current)
                .and_then(|index| choices.get(index + 1)),
        }
        .map(|choice| choice.value.clone());
        self.set(key, next.as_deref(), catalog)
    }

    /// Le libellé de la valeur retenue par un filtre.
    pub fn label<'a>(&self, key: Key, catalog: &'a Catalog) -> Option<&'a str> {
        catalog
            .find(key, self.get(key)?)
            .map(|choice| choice.label.as_str())
    }

    /// « Légendaire · 2ᵉ génération », dans l'ordre des menus.
    pub fn describe(&self, catalog: &Catalog) -> String {
        Key::ALL
            .into_iter()
            .filter_map(|key| self.label(key, catalog))
            .collect::<Vec<_>>()
            .join(" · ")
    }

    /// L'espèce passe-t-elle les filtres, d'après ce qu'en possède le dresseur ?
    pub fn matches(&self, species: &'static Species, draw: &Draw<'_>, owned: Owned) -> bool {
        let wanted = |key: Key, value: &str| self.get(key).is_none_or(|chosen| chosen == value);
        wanted(Key::Rarity, rarity_of(species, draw.config).key())
            && wanted(Key::Generation, &species.generation.to_string())
            && self
                .get(Key::Type)
                .is_none_or(|chosen| species.types.contains(&chosen))
            && wanted(Key::Obtention, draw.obtention(species).key())
            && wanted(
                Key::View,
                if owned.any() {
                    VIEW_OWNED
                } else {
                    VIEW_MISSING
                },
            )
            && wanted(
                Key::Shiny,
                if owned.shiny > 0 {
                    SHINY_OWNED
                } else {
                    SHINY_MISSING
                },
            )
    }
}

/// La page affichée d'une liste et les bornes de sa tranche. Une page hors limites retombe sur la
/// dernière : la liste a pu raccourcir entre deux clics (un filtre, une collection qui change).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Page {
    /// À partir de 0.
    pub current: usize,
    /// Au moins une, même vide.
    pub pages: usize,
    pub start: usize,
    pub end: usize,
}

impl Page {
    pub fn of(total: usize, requested: usize, size: u32) -> Self {
        let size = usize::try_from(size.max(1)).unwrap_or(usize::MAX);
        let pages = total.div_ceil(size).max(1);
        let current = requested.min(pages - 1);
        let start = current.saturating_mul(size).min(total);
        Self {
            current,
            pages,
            start,
            end: start.saturating_add(size).min(total),
        }
    }

    /// La page d'avant, la dernière depuis la première : les boutons tournent en boucle.
    pub fn previous(self) -> usize {
        (self.current + self.pages - 1) % self.pages
    }

    pub fn next(self) -> usize {
        (self.current + 1) % self.pages
    }
}

/// La progression d'une collection : le pourcentage arrondi comme `Math.round` en v1, et la barre
/// de dix cases qui le montre.
pub fn progress(owned: usize, total: usize) -> (usize, String) {
    let percent = if total == 0 {
        0
    } else {
        (owned * 200 + total) / (total * 2)
    };
    let filled = ((percent + 5) / 10).min(10);
    (
        percent,
        format!("{}{}", "🟩".repeat(filled), "⬛".repeat(10 - filled)),
    )
}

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
    /// Le retour au Pokédex depuis le classement ou les lettres de Zarbi.
    Back,
}

impl Nav {
    fn code(self) -> &'static str {
        match self {
            Self::Previous => "prev",
            Self::Next => "next",
            Self::Back => "back",
        }
    }

    fn from_code(code: &str) -> Option<Self> {
        [Self::Previous, Self::Next, Self::Back]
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

/// Une espèce saisie à la main n'existe pas, ou pas encore pour les joueurs.
pub const UNKNOWN_SPECIES: &str = "❌ Pokémon inconnu.";

/// Le suivi des lettres demandé alors que Zarbi n'est pas jouable : il dit quand il arrive.
pub fn unown_closed(unown: Option<&Species>) -> String {
    match unown {
        Some(species) => format!(
            "❌ Zarbi n'est pas encore dans le Pokédex : il arrive avec la {} génération.",
            ordinal(species.generation)
        ),
        None => "❌ Zarbi n'est pas encore dans le Pokédex.".to_owned(),
    }
}

#[cfg(test)]
mod tests;
