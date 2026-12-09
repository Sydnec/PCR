//! `/evolution espece [individu]` (`/pk evolution` en v1, retour demandé par le mainteneur après la
//! 2.0) : qui évolue quand l'option `individu` reste vide, et les textes de la commande, repris de
//! `commands/pk/evolution.js` et `collection.js`.

use crate::format;

/// Un Pokémon de l'espèce choisie, vu par le choix automatique.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Candidate {
    pub id: i64,
    pub locked: bool,
    pub shiny: bool,
    /// Reçu en échange : son évolution d'échange est gratuite.
    pub traded: bool,
}

/// Celui qui évolue quand le dresseur n'a pas choisi. Un libre avant un verrouillé (qui demanderait
/// confirmation) ; puis un reçu en échange, que la v1 désignait d'office pour son évolution gratuite ;
/// puis un shiny : les sacrifices prennent les normaux d'abord, faire évoluer le shiny le garde au
/// lieu de le sacrifier. À égalité, le premier de la liste.
pub fn auto_evolver(candidates: &[Candidate]) -> Option<i64> {
    candidates
        .iter()
        .rev()
        .max_by_key(|candidate| (!candidate.locked, candidate.traded, candidate.shiny))
        .map(|candidate| candidate.id)
}

pub const PICK_SPECIES: &str = "Choisis l'espèce dans la liste d'autocomplétion.";
pub const PICK_SPECIES_FIRST: &str = "⚠️ Choisis d'abord l'espèce dans l'option « espece »";
pub const NOTHING_TO_EVOLVE: &str = "Aucun Pokémon de ta collection ne peut évoluer";

pub fn pick_individual(name: &str) -> String {
    format!("Choisis le {name} dans la liste d'autocomplétion.")
}

pub fn not_a(id: i64, name: &str) -> String {
    format!("Le Pokémon #{id} n'est pas un {name}.")
}

pub fn always_one_left(name: &str) -> String {
    format!("Aucun {name} ne peut évoluer : il en reste toujours un")
}

/// Une espèce proposée : « Rattata (×3, dont 1 ✨) ».
pub fn species_choice(name: &str, count: u32, shinies: u32) -> String {
    let shinies = if shinies > 0 {
        format!(", dont {} ✨", format::number(i64::from(shinies)))
    } else {
        String::new()
    };
    format!("{name} (×{}{shinies})", format::number(i64::from(count)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(id: i64, extra: &str) -> Candidate {
        Candidate {
            id,
            locked: extra.contains("locked"),
            shiny: extra.contains("shiny"),
            traded: extra.contains("traded"),
        }
    }

    /// Les Pokémon de la boîte : identifiant et état.
    type Rows = &'static [(i64, &'static str)];

    #[test]
    fn the_automatic_evolver_follows_its_order() {
        let table: &[(Rows, Option<i64>)] = &[
            (&[], None),
            (&[(1, ""), (2, "")], Some(1)),
            (&[(1, ""), (2, "shiny")], Some(2)),
            (&[(1, "shiny"), (2, "traded")], Some(2)),
            (&[(1, "shiny locked"), (2, "")], Some(2)),
            (&[(1, "traded locked"), (2, "")], Some(2)),
            (&[(1, "locked"), (2, "locked shiny")], Some(2)),
        ];
        for (rows, expected) in table {
            let candidates: Vec<_> = rows
                .iter()
                .map(|(id, extra)| candidate(*id, extra))
                .collect();
            assert_eq!(auto_evolver(&candidates), *expected, "{rows:?}");
        }
    }

    #[test]
    fn a_species_choice_counts_its_shinies() {
        assert_eq!(species_choice("Rattata", 3, 0), "Rattata (×3)");
        assert_eq!(
            species_choice("Rattata", 1_200, 1),
            "Rattata (×1\u{202f}200, dont 1 ✨)"
        );
    }
}
