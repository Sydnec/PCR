//! La mue (Ningale et Munja) : quand l'espèce `from` évolue, une autre (`species`) sort de sa
//! carapace, dans une rencontre réservée à son dresseur, comme une touche de pêche. Elle n'est pas
//! une évolution de `from` (on ne la choisit ni ne la tire en évoluant) et n'apparaît jamais à l'état
//! sauvage. La rencontre s'enfuit à son échéance, ou au hasard après un lancer raté.

use super::species::{self, Species};
use crate::config::Pokemon;

/// L'espèce qui sort de la mue de `from`, si sa génération est ouverte.
pub fn of(config: &Pokemon, from: &Species, generation: u8) -> Option<&'static Species> {
    let shed = &config.evolution.shed;
    if shed.from != from.id {
        return None;
    }
    species::available(shed.species, generation)
}

/// L'espèce de la mue : jamais une cible d'évolution, jamais sauvage.
pub fn is_shed(config: &Pokemon, species: u16) -> bool {
    config.evolution.shed.species == species
}

/// L'échéance de la rencontre.
pub fn flees_at(config: &Pokemon, now_ms: i64) -> i64 {
    let minutes = i64::from(config.evolution.shed.flee_minutes.max(1));
    now_ms.saturating_add(minutes * 60_000)
}

/// Après un lancer raté, la rencontre s'enfuit-elle (`roll` dans [0, 1)) ?
pub fn flees_on_miss(config: &Pokemon, roll: f64) -> bool {
    roll < config.evolution.shed.flee_chance.clamp(0.0, 1.0)
}

/// L'en-tête de la rencontre, sous le panneau de l'évolution.
pub fn appeared(from: &str, shed: &str) -> String {
    format!("🐚 La mue de ton {from} s'anime : un **{shed}** sauvage en sort, rien que pour toi !")
}

/// La pêche refusée tant que la mue attend : le texte de la touche parlerait de ligne.
pub fn waiting(shed: &str) -> String {
    format!(
        "❌ Le {shed} sorti de la mue t'attend : lance-lui une ball, ou attends qu'il s'enfuie."
    )
}

/// L'évolution refusée tant qu'une rencontre réservée attend : un dresseur n'en a qu'une à la fois.
pub fn pending(from: &str, shed: &str) -> String {
    format!(
        "❌ Un Pokémon t'attend déjà (une touche de pêche ou une mue) : capture-le ou laisse-le filer avant de \
         faire évoluer ton {from}, sinon le {shed} qui sortira de sa mue n'aurait pas de place. Rien \
         n'a été débité."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nincada_sheds_shedinja_once_the_third_generation_is_open() {
        let config = Pokemon::default();
        let nincada = species::get(290).expect("Ningale");
        assert_eq!(of(&config, nincada, 3).map(|s| s.name), Some("Munja"));
        assert!(of(&config, nincada, 2).is_none());
        let ninjask = species::get(291).expect("Ninjask");
        assert!(of(&config, ninjask, 3).is_none());
    }

    #[test]
    fn it_flees_on_a_miss_with_the_configured_chance() {
        let config = Pokemon::default();
        assert!(flees_on_miss(&config, 0.249));
        assert!(!flees_on_miss(&config, 0.25));
        assert_eq!(flees_at(&config, 1_000), 1_000 + 5 * 60_000);
    }
}
