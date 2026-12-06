//! Les doublons (`/pk doublons` en v1, Mon aventure › Doublons en v2) : ce qu'un dresseur a en trop,
//! espèce par espèce, et ce qui peut en partir — tout sauf un exemplaire, jamais un verrouillé. La
//! réserve d'évolution 🧬 met de côté de quoi faire les évolutions qui manquent à son Pokédex, lignée
//! entière : une indication pour qui cherche quoi échanger, pas une règle.

use std::collections::{BTreeMap, HashMap};

use super::{evolution, items, lineage, species};
use crate::config::Pokemon;

mod button;
mod text;
pub use button::{Button, Scope};
pub use text::*;

#[cfg(test)]
mod tests;

/// Un individu, réduit à ce que les doublons en lisent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Owned {
    pub species: u16,
    pub shiny: bool,
    pub locked: bool,
}

/// Les individus d'une espèce : `free` et `free_normal` ne sont pas verrouillés, les seuls qui
/// peuvent partir ; `spare` est ce que l'espèce peut céder : tout sauf un, jamais un verrouillé.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Count {
    pub total: i64,
    pub normal: i64,
    pub shiny: i64,
    pub free: i64,
    pub free_normal: i64,
    pub spare: i64,
}

impl Count {
    pub fn locked(&self) -> i64 {
        self.total - self.free
    }
}

/// Les individus comptés par espèce, lus groupés : `(individu, combien)`.
pub fn count_by_species(rows: impl IntoIterator<Item = (Owned, i64)>) -> BTreeMap<u16, Count> {
    let mut counts: BTreeMap<u16, Count> = BTreeMap::new();
    for (row, n) in rows {
        let entry = counts.entry(row.species).or_default();
        entry.total += n;
        if row.shiny {
            entry.shiny += n;
        } else {
            entry.normal += n;
        }
        if !row.locked {
            entry.free += n;
            if !row.shiny {
                entry.free_normal += n;
            }
        }
    }
    for entry in counts.values_mut() {
        entry.spare = entry.free.min(entry.total - 1);
    }
    counts
}

/// Ce qu'une espèce doit garder pour les évolutions qui manquent : les individus qui évolueront, et
/// ceux qu'elles consumeront. Un verrouillé peut évoluer et rester au Pokédex, seul un libre se
/// sacrifie : les deux ne se valent pas.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Need {
    pub evolutions: i64,
    pub sacrifices: i64,
}

/// Les tarifs des évolutions, par espèce : (cible, sacrifices). Ils ne dépendent ni du dresseur ni
/// de sa boîte, et se gardent d'un dresseur à l'autre quand on en compare plusieurs.
#[derive(Debug, Default)]
pub struct Edges(HashMap<u16, Vec<(&'static species::Species, i64)>>);

impl Edges {
    /// Les évolutions de `species` qui consument des exemplaires : au tarif sans objet ni Métamorph,
    /// sauf pour une forme qu'un objet donne (Steelix), dont l'objet est compté. Une cible par
    /// échange ne coûte rien : en recevoir le premier stade suffit.
    fn routes(
        &mut self,
        config: &Pokemon,
        generation: u8,
        species: &'static species::Species,
    ) -> Vec<(&'static species::Species, i64)> {
        self.0
            .entry(species.id)
            .or_insert_with(|| {
                let traded = lineage::trade_evolution_target(species, generation, config)
                    .map(|target| target.id);
                lineage::targets(species, generation)
                    .into_iter()
                    .filter(|target| Some(target.id) != traded)
                    .filter_map(|target| {
                        let item = item_for(config, species, target);
                        evolution::plan(config, generation, species, Some(target.id), item, false)
                            .ok()
                            .map(|plan| (target, i64::from(plan.sacrifices)))
                    })
                    .collect()
            })
            .clone()
    }
}

/// L'objet du catalogue qui fait de `species` précisément `target`, s'il y en a un.
fn item_for(
    config: &Pokemon,
    species: &species::Species,
    target: &species::Species,
) -> Option<&'static str> {
    items::all(config)
        .find(|item| {
            item.item
                .evolution
                .as_ref()
                .and_then(|evolution| evolution.targets.as_ref()?.get(&species.id))
                == Some(&target.id)
        })
        .map(|item| item.key)
}

/// La réserve d'évolution de chaque espèce de `owned` : il manque Florizarre ? Il faut assez
/// d'Herbizarre pour le faire évoluer, et assez de Bulbizarre pour faire ces Herbizarre-là.
pub fn reserve(
    config: &Pokemon,
    generation: u8,
    owned: &BTreeMap<u16, Count>,
    edges: &mut Edges,
) -> BTreeMap<u16, Need> {
    let mut memo: HashMap<u16, Need> = HashMap::new();
    owned
        .keys()
        .filter_map(|id| species::get(*id))
        .map(|species| {
            let need = consume(config, generation, owned, edges, &mut memo, species);
            (species.id, need)
        })
        .collect()
}

fn consume(
    config: &Pokemon,
    generation: u8,
    owned: &BTreeMap<u16, Count>,
    edges: &mut Edges,
    memo: &mut HashMap<u16, Need>,
    species: &'static species::Species,
) -> Need {
    if let Some(need) = memo.get(&species.id) {
        return *need;
    }
    // Garde-fou : des données avec un cycle ne doivent pas boucler.
    memo.insert(species.id, Need::default());
    let mut need = Need::default();
    for (target, sacrifices) in edges.routes(config, generation, species) {
        // La cible devra avoir des libres pour ses propres sacrifices, et n'importe lesquels pour
        // ses évolutions et celui qui reste : il manque ce que ses libres et verrouillés ne couvrent pas.
        let below = consume(config, generation, owned, edges, memo, target);
        let count = owned.get(&target.id).copied().unwrap_or_default();
        let missing =
            (below.sacrifices + (1 + below.evolutions - count.locked()).max(0) - count.free).max(0);
        need.evolutions += missing;
        need.sacrifices += missing * sacrifices;
    }
    memo.insert(species.id, need);
    need
}

/// Une espèce en double : ce qui peut partir (`spare`), et combien de ce qui pourrait partir est
/// mis de côté pour évoluer (`reserved`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Duplicate {
    pub species: u16,
    pub count: Count,
    pub spare: i64,
    pub reserved: i64,
}

impl Duplicate {
    /// Les shiny parmi ceux qui peuvent partir.
    pub fn free_shiny(&self) -> i64 {
        self.count.free - self.count.free_normal
    }
}

/// Les doublons, dans l'ordre du Pokédex. Avec `keep`, la réserve d'évolution prend d'abord les
/// verrouillés pour évoluer et rester. Une espèce dont tout l'en-trop est verrouillé ou mis de côté
/// n'en est pas.
pub fn list(
    config: &Pokemon,
    generation: u8,
    counts: &BTreeMap<u16, Count>,
    keep: bool,
    edges: &mut Edges,
) -> Vec<Duplicate> {
    let kept = keep.then(|| reserve(config, generation, counts, edges));
    counts
        .iter()
        .filter_map(|(species, count)| {
            let need = kept
                .as_ref()
                .and_then(|kept| kept.get(species).copied())
                .unwrap_or_default();
            let left = count.free - need.sacrifices - (1 + need.evolutions - count.locked()).max(0);
            let spare = count.spare.min(left).max(0);
            (spare > 0).then_some(Duplicate {
                species: *species,
                count: *count,
                spare,
                reserved: count.spare - spare,
            })
        })
        .collect()
}

/// Les espèces à lire pour la réserve de `species` chez chaque dresseur : elle-même et ses
/// descendants, puisque ce qu'il faut garder dépend des évolutions qu'on possède déjà.
pub fn lineage_below(species: &'static species::Species, generation: u8) -> Vec<u16> {
    let mut ids = vec![species.id];
    let mut index = 0;
    while let Some(id) = ids.get(index).copied() {
        if let Some(current) = species::get(id) {
            for target in lineage::targets(current, generation) {
                if !ids.contains(&target.id) {
                    ids.push(target.id);
                }
            }
        }
        index += 1;
    }
    ids
}

/// Un dresseur qui a l'espèce en double : sa ligne de doublons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Holder {
    pub user: i64,
    pub duplicate: Duplicate,
}

/// Les dresseurs qui peuvent céder le plus d'abord ; l'identifiant départage : la liste est relue à
/// chaque page, et un ordre qui bougerait montrerait un dresseur deux fois et en cacherait un autre.
pub fn sort_holders(holders: &mut [Holder]) {
    holders.sort_by(|a, b| {
        b.duplicate
            .spare
            .cmp(&a.duplicate.spare)
            .then(b.duplicate.count.total.cmp(&a.duplicate.count.total))
            .then(a.user.to_string().cmp(&b.user.to_string()))
    });
}

/// Une espèce à revendre en lot : des normaux seulement (un shiny se choisit, depuis sa fiche),
/// jamais le dernier, jamais un verrouillé.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lot {
    pub species: &'static species::Species,
    pub spare: i64,
    pub unit: i64,
}

/// Les espèces à revendre en lot, les plus chères d'abord : c'est ce qu'on cherche en ouvrant le menu.
pub fn lots(config: &Pokemon, counts: &BTreeMap<u16, Count>) -> Vec<Lot> {
    let mut lots: Vec<Lot> = counts
        .iter()
        .filter_map(|(id, count)| {
            let species = species::get(*id)?;
            let unit = i64::from(super::sell::pokemon_price(config, species, false));
            let spare = count.free_normal.min(count.total - 1);
            (unit > 0 && spare > 0).then_some(Lot {
                species,
                spare,
                unit,
            })
        })
        .collect();
    lots.sort_by(|a, b| {
        (b.unit * b.spare)
            .cmp(&(a.unit * a.spare))
            .then(a.species.id.cmp(&b.species.id))
    });
    lots
}
