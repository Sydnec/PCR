//! La pêche (`/pk pecher` en v1, Centre › Pêcher en v2) : les cannes du catalogue, les tables de
//! pêche officielles (`data/fishing.json`, pour chaque canne des espèces et leur taux), le tirage
//! d'une touche, son échéance, les textes de la v1 et les boutons du panneau. Une espèce qui se pêche
//! est aussi plus rare à l'état sauvage, une fois la pêche ouverte.
//!
//! Lancer sa ligne coûte le prix de la canne, débité tout de suite ; le Pokémon qui mord est réservé
//! au pêcheur et s'enfuit au bout de `fishing.fleeSeconds`. Une touche à la fois.

use super::{
    generation,
    items::{self, CatalogueItem},
    species::{self, Species},
};
use crate::{config::Pokemon, format, ids};

include!(concat!(env!("OUT_DIR"), "/fishing.rs"));

/// Une espèce qu'au moins une canne peut sortir.
pub fn is_fishable(species: u16) -> bool {
    RODS.iter()
        .any(|(_, pool)| pool.iter().any(|(id, _)| *id == species))
}

/// La pêche s'ouvre avec sa génération (`fishing.generation`), et rien ne change avant.
pub fn is_open(config: &Pokemon, generation: u8) -> bool {
    generation >= config.fishing.generation
}

/// Le facteur des espèces pêchables à l'état sauvage (`fishing.wildRarityFactor`), 1 tant que la
/// pêche est fermée. `generation` : la pêche telle qu'elle était alors (le bilan d'une saison close
/// ne compte pas la rareté d'une pêche qui n'existait pas encore).
pub fn wild_rarity_factor(config: &Pokemon, generation: u8) -> f64 {
    let factor = config.fishing.wild_rarity_factor;
    if is_open(config, generation) && factor.is_finite() && factor > 0.0 {
        factor
    } else {
        1.0
    }
}

/// Les cannes du catalogue, de la moins chère à la plus chère (à prix égal, dans l'ordre du
/// catalogue : la Canne de base d'abord).
pub fn rods(config: &Pokemon) -> Vec<CatalogueItem<'_>> {
    let mut rods: Vec<CatalogueItem<'_>> = items::all(config)
        .filter(|item| item.item.rod.is_some())
        .collect();
    rods.sort_by_key(|item| item.item.rod.as_ref().map_or(0, |rod| rod.price));
    rods
}

/// Une canne du catalogue, par sa clé (lue dans un bouton : revalidée).
pub fn rod<'a>(config: &'a Pokemon, key: &str) -> Option<CatalogueItem<'a>> {
    rods(config).into_iter().find(|item| item.key == key)
}

/// Le prix d'un lancer avec cette canne : c'est la table qui change d'une canne à l'autre.
pub fn price(item: &CatalogueItem<'_>) -> u32 {
    item.item.rod.as_ref().map_or(0, |rod| rod.price)
}

/// La Canne donnée à tous (`rod.base`), une seule fois : elle ne s'échange ni ne se revend, donc
/// elle n'est jamais redonnée à qui l'a eue.
pub fn is_base(item: &CatalogueItem<'_>) -> bool {
    item.item.rod.as_ref().and_then(|rod| rod.base) == Some(true)
}

/// La table d'une canne (`old`, `good`, `super`) : les espèces jouables à cette génération et leur
/// poids, ceux à zéro écartés.
pub fn pool(key: &str, generation: u8) -> Vec<(&'static Species, f64)> {
    RODS.iter()
        .filter(|(rod, _)| *rod == key)
        .flat_map(|(_, pool)| pool.iter())
        .filter_map(|(id, weight)| {
            let species = species::available(*id, generation)?;
            (weight.is_finite() && *weight > 0.0).then_some((species, *weight))
        })
        .collect()
}

/// L'espèce qui mord, à la position `roll` (dans [0, 1)) de la table pondérée par les taux
/// officiels ; `None` pour une table vide.
pub fn pick_at(pool: &[(&'static Species, f64)], roll: f64) -> Option<&'static Species> {
    let total: f64 = pool.iter().map(|(_, weight)| weight).sum();
    if total <= 0.0 {
        return None;
    }
    let mut left = roll * total;
    for (species, weight) in pool {
        left -= weight;
        if left < 0.0 {
            return Some(species);
        }
    }
    pool.last().map(|(species, _)| *species)
}

/// L'échéance d'une touche (ms) : `fleeSeconds` après la morsure, jamais moins d'une seconde.
pub fn flees_at(config: &Pokemon, now_ms: i64) -> i64 {
    now_ms.saturating_add(i64::from(config.fishing.flee_seconds.max(1)) * 1_000)
}

/// La pêche fermée : elle arrive avec sa génération.
pub fn closed(config: &Pokemon) -> String {
    format!(
        "La pêche n'est pas encore ouverte : elle arrive avec la {} génération.",
        generation::ordinal(config.fishing.generation)
    )
}

/// Un lancer refusé avant tout débit : la pêche fermée.
pub fn cast_closed(config: &Pokemon) -> String {
    format!(
        "❌ La pêche ouvre avec la {} génération.",
        generation::ordinal(config.fishing.generation)
    )
}

pub const UNKNOWN_ROD: &str = "❌ Choisis une canne dans la liste.";
pub const ALREADY: &str =
    "❌ Tu as déjà une touche au bout de ta ligne : lance une ball, ou attends qu'elle s'enfuie.";
pub const NOTHING_BITES: &str = "❌ Rien ne mord pour l'instant avec cette canne.";
/// Une panne : la transaction a été annulée, rien n'est parti.
pub const FAILED: &str = "❌ Erreur base de données : rien n'a été débité.";
pub const READ_FAILED: &str = "❌ Erreur base de données.";
/// Sous la liste des cannes.
pub const RULES: &str =
    "Le Pokémon qui mord est pour toi seul, et les balls se paient comme sur une apparition.";
/// Une touche attend son pêcheur, qui a pu fermer le message où elle était.
pub const PENDING: &str =
    "🎣 Une touche t'attend : « Reprendre ma touche » la remet sous tes yeux.";
pub const NO_TOUCH: &str = "❌ Plus rien au bout de ta ligne : il s'est enfui.";

/// Le dresseur n'a pas cette canne.
pub fn not_owned(label: &str) -> String {
    format!("❌ Tu n'as pas de {label}.")
}

/// Le solde ne couvre pas le lancer.
pub fn too_expensive(label: &str, price: u32, balance: i64) -> String {
    format!(
        "❌ La {label} pêche à {} points, tu en as {}.",
        format::number(i64::from(price)),
        format::number(balance)
    )
}

/// Une canne dans le panneau, possédée ou non.
pub fn rod_line(emoji: &str, label: &str, price: u32, owned: bool) -> String {
    let state = if owned {
        "✅ tu l'as"
    } else {
        "🔒 à trouver ou gagner à la loterie"
    };
    format!(
        "{emoji} **{label}** — {} points · {state}",
        format::number(i64::from(price))
    )
}

/// `/pk pecher` : l'autocomplétion de la canne (textes v1).
pub const NOT_OPEN_HINT: &str = "La pêche n'est pas encore ouverte";
pub const NO_ROD_MATCHES: &str = "Aucune canne ne correspond";

/// Une canne proposée par l'autocomplétion.
pub fn rod_choice(label: &str, price: u32) -> String {
    format!("{label} — {} points", format::number(i64::from(price)))
}

/// L'en-tête d'une touche qui vient de mordre.
pub fn bitten(price: u32, label: &str) -> String {
    format!(
        "🎣 Ça mord ! (**-{}** points, {label})",
        format::number(i64::from(price))
    )
}

/// Le compte à rebours d'une touche, que Discord tient à jour (la v1 l'écrivait en secondes, figées
/// au moment de la réponse).
pub fn flees(flees_at_ms: i64) -> String {
    format!("⏳ Il s'enfuit <t:{}:R>.", flees_at_ms.div_euclid(1_000))
}

/// Les boutons du panneau de pêche.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button<'a> {
    /// `pk:fishc|<canne>` : lancer sa ligne avec cette canne.
    Cast { rod: &'a str },
    /// `pk:fishr` : la touche en cours, remise sous les yeux.
    Resume,
}

impl<'a> Button<'a> {
    pub fn parse(custom_id: &'a str) -> Option<Self> {
        let parsed = ids::Parsed::new(custom_id);
        match parsed.action {
            "pk:fishc" => Some(Self::Cast {
                rod: parsed.arg(0).filter(|rod| !rod.is_empty())?,
            }),
            "pk:fishr" => Some(Self::Resume),
            _ => None,
        }
    }

    pub fn encode(self) -> String {
        match self {
            Self::Cast { rod } => ids::encode("pk:fishc", &[&rod]),
            Self::Resume => "pk:fishr".to_owned(),
        }
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)] // Des réglages relus tels quels : l'égalité stricte est voulue.
mod tests {
    use super::*;
    use crate::pokemon::species;

    #[test]
    fn magikarp_is_fished_and_bulbasaur_is_not() {
        let magikarp = species::all_data().iter().find(|s| s.slug == "magikarp");
        assert!(magikarp.is_some_and(|s| is_fishable(s.id)));
        assert!(!is_fishable(1));
    }

    #[test]
    fn the_wild_factor_waits_for_fishing_to_open() {
        let config = Pokemon::default();
        assert_eq!(wild_rarity_factor(&config, 1), 1.0);
        assert_eq!(
            wild_rarity_factor(&config, 2),
            config.fishing.wild_rarity_factor
        );
        let off = Pokemon {
            fishing: crate::config::Fishing {
                wild_rarity_factor: 0.0,
                ..config.fishing.clone()
            },
            ..config
        };
        assert_eq!(wild_rarity_factor(&off, 2), 1.0);
    }
    #[test]
    fn rods_come_cheapest_first_and_the_base_one_is_marked() {
        let config = Pokemon::default();
        let rods = rods(&config);
        let keys: Vec<&str> = rods.iter().map(|rod| rod.key).collect();
        assert_eq!(keys, ["canne", "super_canne", "mega_canne"]);
        assert!(is_base(&rods[0]) && !is_base(&rods[1]));
        assert_eq!(price(&rods[2]), 100);
        assert!(rod(&config, "pepite").is_none());
    }

    #[test]
    fn each_rod_draws_in_its_own_table() {
        // Les tables de la doc joueurs : 7, 14 et 20 espèces, une fois la 2e génération ouverte.
        assert_eq!(pool("old", 2).len(), 7);
        assert_eq!(pool("good", 2).len(), 14);
        assert_eq!(pool("super", 2).len(), 20);
        // Les espèces d'une génération fermée ne mordent pas.
        assert!(pool("super", 1).iter().all(|(s, _)| s.generation == 1));
        assert!(pool("unknown", 2).is_empty());
        let old = pool("old", 2);
        assert_eq!(pick_at(&old, 0.0).map(|s| s.slug), Some("magikarp"));
        assert_eq!(pick_at(&old, 0.999_999), old.last().map(|(s, _)| *s));
        assert_eq!(pick_at(&[], 0.5), None);
    }

    #[test]
    fn a_bite_flees_after_its_delay_and_never_at_once() {
        let mut config = Pokemon::default();
        assert_eq!(flees_at(&config, 1_000), 121_000);
        config.fishing.flee_seconds = 0;
        assert_eq!(flees_at(&config, 1_000), 2_000);
    }

    #[test]
    fn texts_give_the_numbers() {
        let config = Pokemon::default();
        assert_eq!(
            too_expensive("Super Canne", 1_000, 40),
            "❌ La Super Canne pêche à 1\u{202f}000 points, tu en as 40."
        );
        assert_eq!(
            closed(&config),
            "La pêche n'est pas encore ouverte : elle arrive avec la 2e génération."
        );
        let canne = rod(&config, "canne").expect("canne");
        assert_eq!(
            rod_line(canne.emoji, canne.label, price(&canne), true),
            "🎣 **Canne** — 100 points · ✅ tu l'as"
        );
        assert_eq!(flees(121_500), "⏳ Il s'enfuit <t:121:R>.");
    }

    #[test]
    fn buttons_read_back_as_written() {
        for button in [Button::Cast { rod: "canne" }, Button::Resume] {
            assert_eq!(Button::parse(&button.encode()), Some(button));
        }
        assert_eq!(Button::parse("pk:fishc|"), None);
    }
}
