//! L'évolution (`/pk evolution` en v1, fiche › Évoluer en v2) : ce qu'elle coûte et qui la paie.
//! L'individu qui évolue change d'espèce en restant lui-même ; d'autres exemplaires de son espèce
//! sont sacrifiés, des objets peuvent tenir lieu de sacrifices ou donner une forme, et Métamorph
//! comble ce qui manque. Il reste toujours un exemplaire de l'espèce de départ : l'entrée du
//! Pokédex n'est jamais perdue à cause d'une évolution.

use super::{
    items::{self, CatalogueItem},
    lineage,
    species::Species,
};
use crate::config::Pokemon;

mod button;
mod text;
pub use button::{Button, Path, Target};
pub use text::*;

/// L'aide qu'un objet apporte à une évolution : combien d'exemplaires de l'objet, combien de
/// sacrifices ils remplacent, et la forme qu'il donne ou laisse choisir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Helper {
    pub key: &'static str,
    pub copies: u32,
    pub quantity: u32,
    pub free_points: bool,
    /// La forme que l'objet est seul à donner (Roche Royale, Catalyseur).
    pub target: Option<u16>,
    /// L'objet laisse choisir la forme sans supplément (Évolyte).
    pub choose: bool,
}

/// L'aide de l'objet `key` pour faire évoluer `species`, ou le refus (avec son ❌). C'est le
/// catalogue qui la décrit ; on ne fait que la relire et la refuser quand elle ne s'applique pas :
/// rien n'empêcherait sinon de jeter une Roche Royale sur un Chenipan.
pub fn helper(config: &Pokemon, key: &str, species: &Species) -> Result<Helper, String> {
    let Some((item, evolution)) =
        items::get(config, key).and_then(|item| Some((item, item.item.evolution.as_ref()?)))
    else {
        return Err(NOT_A_HELPER.to_owned());
    };
    let sources: Option<Vec<u16>> = evolution
        .targets
        .as_ref()
        .map(|targets| targets.keys().copied().collect())
        .or_else(|| evolution.choose.clone());
    if let Some(sources) = sources.filter(|sources| !sources.contains(&species.id)) {
        let names: Vec<&str> = sources
            .iter()
            .filter_map(|id| super::species::get(*id))
            .map(|species| species.name)
            .collect();
        return Err(only_on(item.label, &names));
    }
    if evolution.quantity == 0 || evolution.copies == 0 {
        return Err(misconfigured(item.label));
    }
    Ok(Helper {
        key: item.key,
        copies: evolution.copies,
        quantity: evolution.quantity,
        free_points: evolution.free_points == Some(true),
        target: evolution
            .targets
            .as_ref()
            .and_then(|targets| targets.get(&species.id).copied()),
        choose: evolution.choose.is_some(),
    })
}

/// Les objets qui peuvent servir à faire évoluer `species`, dans l'ordre du catalogue : ceux de sa
/// lignée et ceux qui servent à toutes. Une génération fermée garde les siens, et un objet dont la
/// forme n'est pas encore jouable n'est pas proposé.
pub fn helpers<'a>(
    config: &'a Pokemon,
    generation: u8,
    species: &Species,
) -> Vec<CatalogueItem<'a>> {
    let open: Vec<u16> = lineage::targets(species, generation)
        .iter()
        .map(|target| target.id)
        .collect();
    items::all(config)
        .filter(|item| item.item.evolution.is_some() && item.open_in(config, generation))
        .filter(|item| {
            helper(config, item.key, species)
                .is_ok_and(|helper| helper.target.is_none_or(|target| open.contains(&target)))
        })
        .collect()
}

/// Ce que coûte une évolution, sans rien modifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub species: &'static Species,
    /// Les formes ouvertes sans objet (ou toutes, avec un objet à forme) : celles entre lesquelles
    /// le hasard et le choix tranchent.
    pub targets: Vec<&'static Species>,
    /// `None` sur un embranchement sans choix : la forme se tire à l'évolution.
    pub target: Option<&'static Species>,
    pub branching: bool,
    pub helper: Option<Helper>,
    pub sacrifices: u32,
    pub points: u32,
    /// Celui qui évolue, ses sacrifices et un qui reste.
    pub required: u32,
    /// Reçu en échange vers sa forme d'échange : gratuit.
    pub traded: bool,
}

/// Une évolution impossible : le refus, et les objets qui l'ouvriraient (« n'évolue qu'avec »).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Blocked {
    pub text: String,
    pub needs: Vec<String>,
}

impl Blocked {
    fn new(text: String) -> Self {
        Self {
            text,
            needs: Vec::new(),
        }
    }
}

/// Le plan d'évolution de `species`. `chosen`, sur un embranchement (Évoli), déclenche le tarif du
/// choix, plus cher que le tirage. `helper_key` désigne un objet qui prend une partie de la facture.
/// `traded` : l'individu a été reçu en échange, son évolution d'échange est gratuite.
///
/// Les formes qu'un objet est seul à donner sont hors de portée sans lui : Ortide sans Pierre Soleil
/// devient Rafflesia, Onix sans Catalyseur n'évolue pas.
pub fn plan(
    config: &Pokemon,
    generation: u8,
    species: &'static Species,
    chosen: Option<u16>,
    helper_key: Option<&str>,
    traded: bool,
) -> Result<Plan, Blocked> {
    if species.trade_evolution {
        // Une évolution par échange est une cible, jamais une source.
        return Err(Blocked::new(cannot_go_further(species.name)));
    }
    let all = lineage::targets(species, generation);
    if all.is_empty() {
        return Err(Blocked::new(no_evolution(species.name)));
    }
    let helper = helper_key
        .map(|key| helper(config, key, species))
        .transpose()
        .map_err(Blocked::new)?;
    let gated = lineage::item_only_targets(species, config);
    let helper_target = helper.and_then(|helper| helper.target);
    let targets: Vec<&'static Species> = if helper_target.is_some() {
        all.clone()
    } else {
        all.iter()
            .copied()
            .filter(|target| !gated.contains_key(&target.id))
            .collect()
    };
    if targets.is_empty() {
        let mut needs: Vec<String> = Vec::new();
        for label in gated.values().flatten() {
            if !needs.iter().any(|need| need == label) {
                needs.push((*label).to_owned());
            }
        }
        return Err(Blocked {
            text: only_with(species.name, &needs),
            needs,
        });
    }
    let (target, branching) = pick(config, species, &all, &targets, &gated, helper, chosen)?;
    // Un bébé et sa forme adulte comptent comme une première évolution : au moins le stade 2.
    let stage = target.unwrap_or(targets[0]).stage.max(2);
    let cost = match stage {
        2 => &config.evolution.to_stage_2,
        3 => &config.evolution.to_stage_3,
        _ => return Err(Blocked::new(NO_STAGE_COST.to_owned())),
    };
    // Le supplément du choix ne se paie que sur un choix du joueur sans objet qui le lui offre.
    let base_points = if branching && chosen.is_some() && !helper.is_some_and(|h| h.choose) {
        config.evolution.branch_choice_points
    } else {
        cost.points
    };
    // Le tarif compte l'individu qui évolue parmi ses `duplicates` ; un objet trop généreux ne
    // rend jamais une évolution négative.
    let sacrifices = cost
        .duplicates
        .saturating_sub(1)
        .saturating_sub(helper.map_or(0, |helper| helper.copies));
    // Reçu en échange : son évolution d'échange ne coûte rien, mais un exemplaire reste derrière
    // lui comme pour toute évolution. Un objet n'a rien à payer ici.
    let trade_target = lineage::trade_evolution_target(species, generation, config);
    if traded
        && helper.is_none()
        && target.is_some_and(|target| trade_target.is_some_and(|t| t.id == target.id))
    {
        return Ok(Plan {
            species,
            targets,
            target,
            branching,
            helper: None,
            sacrifices: 0,
            points: 0,
            required: 2,
            traded: true,
        });
    }
    Ok(Plan {
        species,
        targets,
        target,
        branching,
        helper,
        sacrifices,
        points: if helper.is_some_and(|helper| helper.free_points) {
            0
        } else {
            base_points
        },
        required: sacrifices + 2,
        traded: false,
    })
}

/// La forme visée (`None` : tirée à l'évolution) et si la lignée est un embranchement.
fn pick(
    config: &Pokemon,
    species: &'static Species,
    all: &[&'static Species],
    targets: &[&'static Species],
    gated: &std::collections::BTreeMap<u16, Vec<&str>>,
    helper: Option<Helper>,
    chosen: Option<u16>,
) -> Result<(Option<&'static Species>, bool), Blocked> {
    let helper_target = helper.and_then(|helper| helper.target);
    let label = |helper: Helper| items::get(config, helper.key).map_or(helper.key, |i| i.label);
    if let (Some(helper), Some(target)) = (helper, helper_target) {
        // Encore faut-il que la forme soit jouable (une Pierre Soleil avant la 2ᵉ génération).
        if !all.iter().any(|t| t.id == target) {
            return Err(Blocked::new(not_yet_with(species.name, label(helper))));
        }
        if chosen.is_some_and(|chosen| chosen != target) {
            return Err(Blocked::new(single_form(label(helper), species.name)));
        }
    }
    let branching = helper_target.is_none() && targets.len() > 1;
    let target = match helper_target.or(chosen) {
        Some(wanted) => {
            let found = all.iter().copied().find(|t| {
                t.id == wanted && (helper_target.is_some() || !gated.contains_key(&t.id))
            });
            if found.is_none() {
                let text = gated
                    .get(&wanted)
                    .map_or_else(|| not_this_form(species.name), |needs| form_needs(needs));
                return Err(Blocked::new(text));
            }
            found
        }
        None if branching => None,
        None => Some(targets[0]),
    };
    Ok((target, branching))
}

/// L'espèce a au moins une évolution jouable : la fiche propose alors « Évoluer ».
pub fn evolves(generation: u8, species: &Species) -> bool {
    !species.trade_evolution && !lineage::targets(species, generation).is_empty()
}

/// Qui paie les sacrifices : `real` exemplaires de l'espèce, et `dittos` Métamorph pour les
/// `missing` qui manquent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Fill {
    pub real: u32,
    pub missing: u32,
    pub dittos: u32,
}

/// `total` compte les individus de l'espèce, celui qui évolue compris ; `free` ceux qui peuvent être
/// sacrifiés (ni verrouillés, ni celui qui évolue). Des exemplaires tant qu'il en reste un en plus de
/// celui qui évolue, puis Métamorph, à `dittosPerCopy` par sacrifice manquant. La même fonction sert
/// à l'écran et à l'évolution, qui tranche à la fin.
pub fn fill(config: &Pokemon, sacrifices: u32, total: u32, free: u32) -> Fill {
    let per_copy = config.evolution.dittos_per_copy.max(1);
    let real = sacrifices.min(free).min(total.saturating_sub(2));
    let missing = sacrifices - real;
    Fill {
        real,
        missing,
        dittos: missing * per_copy,
    }
}

/// Ce qu'un dresseur a pour payer, autour d'un individu désigné : `total` compte l'espèce (lui
/// compris) ; les `sacrificeable` ne sont ni verrouillés ni lui ; `_normal` : parmi eux, les non
/// shiny, qui partent d'abord. Les Métamorph de même.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stock {
    pub total: u32,
    pub sacrificeable: u32,
    pub sacrificeable_normal: u32,
    pub dittos: u32,
    pub ditto_free: u32,
    pub ditto_free_normal: u32,
}

/// Les exemplaires suffisent à payer ce plan.
pub fn can_pay(plan: &Plan, stock: &Stock) -> bool {
    stock.total >= plan.required && stock.sacrificeable >= plan.sacrifices
}

/// Métamorph en renfort : seulement quand les exemplaires ne suffisent pas, que l'espèce a de quoi
/// évoluer en gardant son entrée, et qu'il reste un Métamorph après l'évolution.
pub fn ditto_fill(config: &Pokemon, plan: &Plan, stock: &Stock) -> Option<Fill> {
    if can_pay(plan, stock) || stock.total < 2 {
        return None;
    }
    let fill = fill(config, plan.sacrifices, stock.total, stock.sacrificeable);
    (fill.dittos > 0 && stock.dittos > fill.dittos && stock.ditto_free >= fill.dittos)
        .then_some(fill)
}

/// Une façon de payer l'évolution : son plan, et Métamorph s'il comble les sacrifices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Way {
    pub plan: Plan,
    pub ditto: Option<Fill>,
}

/// Toutes les façons de faire évoluer cet individu : sans aide, avec chaque objet du sac (`usable` :
/// les clés qu'il a en assez grand nombre), puis avec Métamorph. Une aide qui ne change rien à ce
/// qui manque n'encombre pas l'écran : elle n'est proposée que si elle rend l'évolution possible ou
/// moins chère, ou si elle donne une forme ou un choix qu'on n'aurait pas sans elle.
pub fn ways(
    config: &Pokemon,
    generation: u8,
    species: &'static Species,
    traded: bool,
    stock: &Stock,
    usable: &[&str],
) -> Vec<Way> {
    let mut ways = Vec::new();
    let base = plan(config, generation, species, None, None, traded).ok();
    if let Some(base) = base.as_ref().filter(|base| can_pay(base, stock)) {
        ways.push(Way {
            plan: base.clone(),
            ditto: None,
        });
    }
    for key in usable {
        let Ok(with) = plan(config, generation, species, None, Some(key), false) else {
            continue;
        };
        if !can_pay(&with, stock) {
            continue;
        }
        let better = base.as_ref().is_none_or(|base| {
            ways.is_empty()
                || with.points < base.points
                || with.required < base.required
                || with.helper.is_some_and(|h| h.target.is_some() || h.choose)
        });
        if better {
            ways.push(Way {
                plan: with,
                ditto: None,
            });
        }
    }
    if let Some(base) = base
        && let Some(fill) = ditto_fill(config, &base, stock)
    {
        ways.push(Way {
            plan: base,
            ditto: Some(fill),
        });
    }
    ways
}

#[cfg(test)]
mod tests;
