//! Le rangement de la boîte PC du site (`modules/pokemon/pc.js` en v1) : des boîtes nommées où
//! chacun range ses Pokémon comme il l'entend. Rien de tout ça ne change le jeu.
//!
//! Une place (`pc_pos`) est un numéro de case sur l'ensemble des boîtes : boîte = place / cases par
//! boîte. Deux Pokémon peuvent prétendre à la même case après un échange : la disposition le
//! tranche à la lecture (le premier arrivé la garde, l'autre prend la première case libre), si bien
//! qu'aucune place n'a besoin d'être réservée et que rien ne se perd. Une boîte archivée passe en
//! fin de liste sur le site et le placement automatique l'évite ; on peut toujours y déposer un
//! Pokémon à la main.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::{config::Pc, format};

/// Ce que la disposition lit d'un individu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slot {
    pub id: i64,
    pub pc_pos: Option<i64>,
    pub obtained_at: i64,
    /// Numéro du Pokédex, pour le rangement par numéro.
    pub species: i64,
    pub shiny: bool,
}

/// Les réglages d'une boîte : son nom à elle (`None` : celui par défaut) et son archivage.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BoxSetting {
    pub name: Option<String>,
    pub archived: bool,
}

/// Le PC tel que la config le borne (au moins une case, une boîte, une colonne).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    pub slots_per_box: i64,
    pub min_boxes: i64,
    pub max_boxes: i64,
}

impl Bounds {
    pub fn of(pc: &Pc) -> Self {
        let max_boxes = i64::from(pc.max_boxes.max(1));
        Self {
            slots_per_box: i64::from(pc.slots_per_box.max(1)),
            min_boxes: i64::from(pc.min_boxes.max(1)).min(max_boxes),
            max_boxes,
        }
    }

    pub fn box_of(self, pos: i64) -> i64 {
        pos.div_euclid(self.slots_per_box)
    }

    fn limit(self) -> i64 {
        self.max_boxes.saturating_mul(self.slots_per_box)
    }

    /// Une case qui existe.
    pub fn valid_pos(self, pos: i64) -> bool {
        (0..self.limit()).contains(&pos)
    }

    /// Une boîte qui existe.
    pub fn valid_box(self, b: i64) -> bool {
        (0..self.max_boxes).contains(&b)
    }
}

/// La place de chaque individu (`id` → case). Ceux qui ont une place la gardent (le plus ancien
/// l'emporte sur une case disputée) ; les autres, dans l'ordre de leur arrivée, prennent les
/// premières cases libres hors des boîtes archivées. Un PC plein jusqu'au plafond ne perd personne :
/// le Pokémon prend alors une case libre d'une boîte archivée, à défaut une case au-delà du plafond.
pub fn layout(slots: &[Slot], archived: &BTreeSet<i64>, bounds: Bounds) -> BTreeMap<i64, i64> {
    let mut taken: HashSet<i64> = HashSet::new();
    let mut placed = BTreeMap::new();
    let mut by_pos: Vec<&Slot> = slots.iter().collect();
    by_pos.sort_by_key(|slot| {
        (
            slot.pc_pos.filter(|pos| *pos >= 0).unwrap_or(i64::MAX),
            slot.id,
        )
    });
    let mut waiting = Vec::new();
    for slot in by_pos {
        match slot.pc_pos.filter(|pos| *pos >= 0) {
            Some(pos) if taken.insert(pos) => {
                placed.insert(slot.id, pos);
            }
            _ => waiting.push(slot),
        }
    }
    waiting.sort_by_key(|slot| (slot.obtained_at, slot.id));
    let limit = bounds.limit();
    let in_archive = |pos: i64| archived.contains(&bounds.box_of(pos));
    let mut beyond = limit;
    for slot in waiting {
        let free = |taken: &HashSet<i64>, accept: &dyn Fn(i64) -> bool| {
            (0..limit).find(|pos| !taken.contains(pos) && accept(*pos))
        };
        let pos = free(&taken, &|pos| !in_archive(pos))
            .or_else(|| free(&taken, &in_archive))
            .unwrap_or_else(|| {
                while taken.contains(&beyond) {
                    beyond += 1;
                }
                beyond
            });
        taken.insert(pos);
        placed.insert(slot.id, pos);
    }
    placed
}

/// Combien de boîtes le PC montre : autant qu'il en faut, plus une vide pour pouvoir y ranger. Une
/// boîte archivée n'en tient pas lieu : il en vient une de plus.
pub fn box_count(layout: &BTreeMap<i64, i64>, archived: &BTreeSet<i64>, bounds: Bounds) -> i64 {
    let occupied: BTreeSet<i64> = layout.values().map(|pos| bounds.box_of(*pos)).collect();
    let last = occupied.iter().chain(archived).copied().max().unwrap_or(-1);
    let mut count = bounds
        .min_boxes
        .max(bounds.max_boxes.min(last + 2))
        .max(last + 1);
    while count < bounds.max_boxes
        && (archived.contains(&(count - 1)) || occupied.contains(&(count - 1)))
    {
        count += 1;
    }
    count
}

pub fn default_box_name(b: i64) -> String {
    format!("Boîte {}", b + 1)
}

/// Les cases où ranger `moving` Pokémon à partir de la boîte `target` : ses cases libres, puis celles
/// des boîtes suivantes, archivées exceptées. `None` : il n'y en a pas assez avant le plafond, et
/// voici combien il y en a.
pub fn free_from(
    taken: &BTreeSet<i64>,
    archived: &BTreeSet<i64>,
    target: i64,
    moving: usize,
    bounds: Bounds,
) -> Result<Vec<i64>, usize> {
    let mut free = Vec::with_capacity(moving);
    'boxes: for b in target..bounds.max_boxes {
        if b != target && archived.contains(&b) {
            continue;
        }
        for slot in 0..bounds.slots_per_box {
            if free.len() >= moving {
                break 'boxes;
            }
            let pos = b * bounds.slots_per_box + slot;
            if !taken.contains(&pos) {
                free.push(pos);
            }
        }
    }
    if free.len() < moving {
        Err(free.len())
    } else {
        Ok(free)
    }
}

/// Le PC rangé par numéro du Pokédex, sur demande du dresseur (jamais d'office : chacun range comme
/// il l'entend). Les boîtes archivées sont mises à part : leurs Pokémon gardent leur case et le
/// rangement les saute. Les autres se suivent sans trou depuis la première case, par numéro, le
/// normal avant le shiny, puis dans l'ordre où ils étaient rangés (des formes ou des individus
/// placés exprès côte à côte le restent).
pub fn by_number(
    slots: &[Slot],
    layout: &BTreeMap<i64, i64>,
    archived: &BTreeSet<i64>,
    bounds: Bounds,
) -> BTreeMap<i64, i64> {
    let limit = bounds.limit();
    let in_archive = |pos: i64| pos < limit && archived.contains(&bounds.box_of(pos));
    let mut sorted = layout.clone();
    let mut moving: Vec<(&Slot, i64)> = slots
        .iter()
        .filter_map(|slot| Some((slot, *layout.get(&slot.id)?)))
        .filter(|(_, pos)| !in_archive(*pos))
        .collect();
    moving.sort_by_key(|(slot, pos)| (slot.species, slot.shiny, *pos));
    let mut cells = (0..).filter(|pos| !in_archive(*pos));
    for ((slot, _), pos) in moving.into_iter().zip(&mut cells) {
        sorted.insert(slot.id, pos);
    }
    sorted
}

/// Le nouveau rang de la boîte `b` quand la boîte `from` passe au rang `to` : celles d'entre les
/// deux se décalent d'un cran, comme des onglets.
pub fn rank_after_move(b: i64, from: i64, to: i64) -> i64 {
    let (low, high) = if from < to { (from, to) } else { (to, from) };
    let step = if from < to { -1 } else { 1 };
    if b == from {
        to
    } else if (low..=high).contains(&b) {
        b + step
    } else {
        b
    }
}

pub const NO_SUCH_BOX: &str = "Cette boîte n'existe pas.";
pub const NO_SUCH_SLOT: &str = "Cette case n'existe pas.";
pub const EMPTY_BOX: &str = "Cette boîte est vide : range-y d'abord des Pokémon pour l'archiver.";
pub const NOTHING_CHOSEN: &str = "Choisis au moins un Pokémon.";

/// Un Pokémon qui n'est pas à celui qui le range (le texte du site v1, sans emoji).
pub fn not_yours(id: i64) -> String {
    format!("Le Pokémon #{id} n'est pas à toi.")
}

/// Faute de place jusqu'au plafond, rien ne bouge et le refus donne les chiffres.
pub fn no_room(free: usize, name: &str, moving: usize) -> String {
    let plural = if free > 1 { "s" } else { "" };
    format!(
        "Il ne reste que {} case{plural} libre{plural} à partir de « {name} » (boîtes archivées non \
         comprises), et tu en ranges {}.",
        format::number(i64::try_from(free).unwrap_or(i64::MAX)),
        format::number(i64::try_from(moving).unwrap_or(i64::MAX)),
    )
}

#[cfg(test)]
mod tests;
