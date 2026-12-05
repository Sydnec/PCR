//! Plusieurs Pokémon d'une page de la boîte à la fois, comme la sélection du site : les verrouiller,
//! les déverrouiller ou les revendre. Un `custom_id` tient en 100 caractères, trop peu pour vingt-cinq
//! numéros : le bouton porte la page, un masque des positions choisies et une empreinte de leurs
//! numéros. Une boîte qui a bougé entre-temps (une capture décale tout) donne une autre empreinte, et
//! le clic est refusé au lieu d'agir sur d'autres Pokémon que ceux qu'on a choisis.

use std::fmt::Write as _;

use crate::format;

/// Ce que fait un bouton de la sélection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Lock,
    Unlock,
    /// La confirmation de la revente, avec ce qu'elle rapporterait.
    AskSell,
    Sell,
}

impl Act {
    pub fn code(self) -> &'static str {
        match self {
            Self::Lock => "l",
            Self::Unlock => "u",
            Self::AskSell => "a",
            Self::Sell => "s",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Some(match code {
            "l" => Self::Lock,
            "u" => Self::Unlock,
            "a" => Self::AskSell,
            "s" => Self::Sell,
            _ => return None,
        })
    }
}

/// Les positions de `chosen` parmi `page` (au plus 32, une page en compte moins de 25).
pub fn mask_of(page: &[i64], chosen: &[i64]) -> u32 {
    page.iter()
        .take(32)
        .enumerate()
        .filter(|(_, id)| chosen.contains(id))
        .fold(0, |mask, (index, _)| mask | (1 << index))
}

/// Les numéros que `mask` désigne dans `page`.
pub fn chosen(page: &[i64], mask: u32) -> Vec<i64> {
    page.iter()
        .take(32)
        .enumerate()
        .filter(|(index, _)| mask & (1 << index) != 0)
        .map(|(_, id)| *id)
        .collect()
}

/// L'empreinte des numéros choisis (FNV-1a), dans leur ordre : la page relue doit la redonner.
pub fn check(ids: &[i64]) -> u32 {
    ids.iter()
        .flat_map(|id| id.to_le_bytes())
        .fold(0x811c_9dc5_u32, |hash, byte| {
            (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
        })
}

/// La boîte a changé depuis le choix.
pub const MOVED: &str =
    "❌ Ta boîte a changé depuis ton choix : choisis à nouveau tes Pokémon dans la boîte.";
/// Le menu de la sélection.
pub const PLACEHOLDER: &str = "Choisir plusieurs Pokémon (verrou, revente)";

/// L'en-tête de la sélection : combien, et lesquels.
pub fn chosen_title(count: usize) -> String {
    let s = if count > 1 { "s" } else { "" };
    format!("### ☑️ {count} Pokémon choisi{s}")
}

/// Le verrou posé ou retiré sur plusieurs : ceux qui l'avaient déjà ne comptent pas.
pub fn lock_many_text(changed: usize, skipped: usize, locked: bool) -> String {
    let n = |count: usize| format::number(i64::try_from(count).unwrap_or(i64::MAX));
    let s = if changed > 1 { "s" } else { "" };
    let mut text = if locked {
        format!(
            "🛡️ **{}** Pokémon verrouillé{s} : ils ne seront ni revendus, ni échangés, ni sacrifiés.",
            n(changed)
        )
    } else {
        format!(
            "🔓 **{}** Pokémon déverrouillé{s} : ils peuvent être revendus, échangés ou sacrifiés.",
            n(changed)
        )
    };
    if skipped > 0 {
        let verb = if skipped > 1 {
            "l'étaient"
        } else {
            "l'était"
        };
        let _ = write!(text, " ({} {verb} déjà.)", n(skipped));
    }
    text
}

/// La question avant de revendre : ce que la vente rapporterait, et ce qui reste.
pub fn sell_question(sellable: usize, chosen: usize, points: i64) -> String {
    let n = |count: usize| format::number(i64::try_from(count).unwrap_or(i64::MAX));
    let mut text = format!(
        "💰 Revendre **{}** Pokémon pour **{}** points ? Ils ne reviendront pas.",
        n(sellable),
        format::number(points)
    );
    let kept = chosen.saturating_sub(sellable);
    if kept > 0 {
        let verb = if kept > 1 { "restent" } else { "reste" };
        let _ = write!(
            text,
            "\n-# {} {verb} dans ta boîte : verrouillé, dernier de son espèce ou sans prix.",
            n(kept)
        );
    }
    text
}

/// Rien de ce qui est choisi ne se revend.
pub const NOTHING_TO_SELL: &str = "❌ Aucun de ces Pokémon ne peut être revendu : verrouillé, \
                                   dernier de son espèce ou sans prix.";

/// Le bilan d'une revente groupée.
pub fn sold_many(sold: usize, points: i64) -> String {
    let s = if sold > 1 { "s" } else { "" };
    format!(
        "💰 **{}** Pokémon revendu{s} pour **{}** points.",
        format::number(i64::try_from(sold).unwrap_or(i64::MAX)),
        format::number(points)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mask_finds_the_same_pokemon_back() {
        let page = [40, 31, 22, 13, 4];
        let mask = mask_of(&page, &[31, 4]);
        assert_eq!(mask, 0b1_0010);
        assert_eq!(chosen(&page, mask), vec![31, 4]);
    }

    #[test]
    fn a_shifted_page_changes_the_check() {
        let before = chosen(&[40, 31, 22], 0b011);
        // Une capture arrive en tête : le même masque désigne d'autres Pokémon.
        let after = chosen(&[41, 40, 31], 0b011);
        assert_ne!(check(&before), check(&after));
        assert_eq!(check(&before), check(&[40, 31]));
    }

    #[test]
    fn texts_count_in_french() {
        assert_eq!(
            lock_many_text(2, 1, true),
            "🛡️ **2** Pokémon verrouillés : ils ne seront ni revendus, ni échangés, ni sacrifiés. \
             (1 l'était déjà.)"
        );
        assert_eq!(
            sold_many(1, 1500),
            "💰 **1** Pokémon revendu pour **1\u{202f}500** points."
        );
    }
}
