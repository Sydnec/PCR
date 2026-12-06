//! Les textes des doublons, repris de la v1 (`buildDuplicatesEmbed`, `buildSpeciesDuplicatesEmbed`) :
//! l'embed devient un panneau, son pied une ligne en petit.

use std::fmt::Write as _;

use super::Duplicate;
use crate::format;

pub const READ_FAILED: &str = "❌ Impossible de lire les doublons.";
/// Revendre, non : légendaires et shiny n'ont pas de prix. S'échanger, oui.
pub const NOTE: &str = "Il reste toujours un exemplaire de chaque espèce, et un verrouillé 🛡️ ne \
                        part pas : le reste peut s'échanger.";
pub const RESERVE_NOTE: &str = "🧬 Mis de côté : de quoi faire les évolutions qui manquent au \
                                Pokédex du dresseur, évolutions d'évolutions comprises. Ils restent \
                                échangeables.";
pub const NONE: &str = "*Aucun doublon échangeable pour l'instant.*";
pub const NONE_BUT_RESERVED: &str = "*Aucun doublon en dehors de ce qui est mis de côté.*";

/// La note en tête de liste, avec la réserve quand elle est demandée.
pub fn note(keep: bool) -> String {
    if keep {
        format!("{NOTE}\n{RESERVE_NOTE}")
    } else {
        NOTE.to_owned()
    }
}

/// Personne n'a l'espèce en double.
pub fn nobody(name: &str) -> String {
    format!("*Personne n'a de {name} en double à échanger pour l'instant.*")
}

/// Les chiffres d'une ligne : combien, dont combien de shiny, combien peuvent partir — en gras,
/// c'est ce qui compte pour un échange —, combien sont mis de côté et combien sont verrouillés.
pub fn counts(entry: &Duplicate) -> String {
    let mut text = format!("×{}", format::number(entry.count.total));
    if entry.count.shiny > 0 {
        let _ = write!(text, " (dont {} ✨)", format::number(entry.count.shiny));
    }
    let plural = if entry.spare > 1 { "s" } else { "" };
    let _ = write!(
        text,
        " · **{}** échangeable{plural}",
        format::number(entry.spare)
    );
    if entry.reserved > 0 {
        let _ = write!(text, " · {} 🧬", format::number(entry.reserved));
    }
    let locked = entry.count.locked();
    if locked > 0 {
        let _ = write!(text, " · {} 🛡️", format::number(locked));
    }
    text
}

/// Le pied d'une liste : la page, combien de lignes (`one` et `many`, au singulier et au pluriel),
/// combien de Pokémon peuvent partir en tout.
pub fn footer(
    list: &[Duplicate],
    current: usize,
    pages: usize,
    (one, many): (&str, &str),
) -> String {
    let spare: i64 = list.iter().map(|entry| entry.spare).sum();
    let lines = i64::try_from(list.len()).unwrap_or(i64::MAX);
    format!(
        "Page {}/{} · {} {} · {} Pokémon échangeable{}",
        current + 1,
        pages,
        format::number(lines),
        if lines > 1 { many } else { one },
        format::number(spare),
        if spare > 1 { "s" } else { "" },
    )
}

/// Une option du menu de la revente en lot : le nombre de doublons ET le prix unitaire, les deux
/// chiffres dont on a besoin pour choisir la quantité juste après (autocomplétion de la v1).
pub fn lot_option(name: &str, spare: i64, unit: i64) -> String {
    format!(
        "{name} — {} en trop, {} pts pièce",
        format::number(spare),
        format::number(unit)
    )
}
