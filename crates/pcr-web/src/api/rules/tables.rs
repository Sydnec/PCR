//! Les tableaux de la page Infos : parts des raretés, chances de capture par difficulté, objets,
//! évolutions, revente, pêche, starters et boutique.

use std::collections::BTreeMap;

use pcr_core::{
    config::Pokemon,
    pokemon::{
        bag, capture, evolution, fishing,
        items::{self, Table},
        rarity::{Rarity, rarity_of},
        sell, shop,
        species::Species,
        starter, throw,
        weights::{Draw, Pool},
    },
};
use serde_json::{Value, json};

const RARITIES: [Rarity; 5] = [
    Rarity::Common,
    Rarity::Uncommon,
    Rarity::Rare,
    Rarity::VeryRare,
    Rarity::Legendary,
];

fn pool<'a>(draw: &Draw<'a>, park: bool) -> Pool<'a> {
    if park {
        Pool::safari(draw.config)
    } else {
        Pool::spawn(draw.config)
    }
}

/// La part de chaque rareté dans un tirage (salon ou parc), et combien d'espèces elle compte.
pub fn rarity_shares(draw: &Draw<'_>, all: &[&'static Species], park: bool) -> Vec<Value> {
    let mut by_rarity: BTreeMap<Rarity, (f64, u32)> = BTreeMap::new();
    let mut total = 0.0;
    for species in all {
        let weight = draw.weight(species, pool(draw, park));
        if weight <= 0.0 {
            continue;
        }
        total += weight;
        let entry = by_rarity
            .entry(rarity_of(species, draw.config))
            .or_default();
        entry.0 += weight;
        entry.1 += 1;
    }
    RARITIES
        .iter()
        .filter_map(|rarity| {
            let (weight, species) = by_rarity.get(rarity)?;
            Some(json!({
                "key": rarity.key(),
                "label": rarity.label(),
                "share": weight / total,
                "species": species,
            }))
        })
        .collect()
}

/// Les chances de chaque ball selon la difficulté, bornées par les taux des espèces qu'on croise
/// vraiment au salon : « de 25 à 33 % » plutôt qu'une formule.
pub fn catch_table(draw: &Draw<'_>, all: &[&'static Species]) -> Vec<Value> {
    let capture = &draw.config.capture;
    let mut bands: BTreeMap<u8, (&'static str, u32, u32)> = BTreeMap::new();
    for species in all {
        if draw.weight(species, Pool::spawn(draw.config)) <= 0.0 {
            continue;
        }
        let rate = capture::effective_catch_rate(capture, u32::from(species.catch_rate));
        let difficulty = capture::difficulty_of(capture, rate);
        let band = bands
            .entry(difficulty.level)
            .or_insert((difficulty.label, rate, rate));
        band.1 = band.1.min(rate);
        band.2 = band.2.max(rate);
    }
    bands
        .into_iter()
        .map(|(level, (label, min, max))| {
            let low = capture::probabilities_by_ball(capture, min);
            let high = capture::probabilities_by_ball(capture, max);
            json!({
                "level": level,
                "label": label,
                "balls": low
                    .iter()
                    .zip(&high)
                    .map(|(low, high)| json!({
                        "key": low.key,
                        "min": low.probability,
                        "max": high.probability,
                    }))
                    .collect::<Vec<_>>(),
            })
        })
        .collect()
}

/// Les balls de capture ; `priceGrowth` dit de combien chaque achat suivant renchérit une ball au
/// prix personnel.
pub fn capture_balls(config: &Pokemon) -> Vec<Value> {
    config
        .capture
        .balls
        .entries()
        .iter()
        .map(|(key, ball)| {
            json!({
                "key": key,
                "label": ball.label,
                "emoji": ball.emoji,
                "image": items::image_url(Some(&ball.sprite)),
                "price": ball.price,
                "priceGrowth": capture::has_personal_price(ball).then_some(ball.price_growth).flatten(),
                "multiplier": ball.multiplier,
                "guaranteed": ball.guaranteed == Some(true),
            })
        })
        .collect()
}

/// Chaque objet ouvert : sa part du butin et de la loterie, ses lots, sa revente, sa limite.
pub fn items(config: &Pokemon, generation: u8) -> Vec<Value> {
    let open: Vec<_> = items::all(config)
        .filter(|item| item.open_in(config, generation))
        .collect();
    let total = |table: Table| -> f64 {
        open.iter()
            .map(|item| table.weight(item, config, generation))
            .sum()
    };
    let (held_total, lottery_total) = (total(Table::Held), total(Table::Lottery));
    let share = |table: Table, sum: f64, item| {
        if sum > 0.0 {
            table.chance(config, generation) * table.weight(item, config, generation) / sum
        } else {
            0.0
        }
    };
    open.iter()
        .map(|item| {
            let (min, max) = item.lot();
            json!({
                "key": item.key,
                "label": item.label,
                "emoji": item.emoji,
                "image": items::image_url(item.sprite),
                "description": item.item.description,
                "held": share(Table::Held, held_total, item),
                "lottery": share(Table::Lottery, lottery_total, item),
                "lot": { "min": min, "max": max },
                "sellValue": item.sell_value(),
                "maxHeld": item.cap(),
                "overflowValue": item.overflow_value(),
                // Ce que devient un exemplaire de trop avant d'être vendu (la Super Canne).
                "upgradesTo": item.cap().and_then(|_| bag::upgrade(config, item)).map(|up| up.label),
            })
        })
        .collect()
}

/// Le tarif d'une évolution par stade atteint, et les lignées à embranchement groupées par prix (le
/// hasard au tarif du stade, le choix plus cher).
pub fn evolution(config: &Pokemon, generation: u8, all: &[&'static Species]) -> Value {
    let mut stages: BTreeMap<u8, Value> = BTreeMap::new();
    let mut branches: Vec<(u32, u32, Vec<&str>)> = Vec::new();
    for species in all {
        let Ok(plan) = evolution::plan(config, generation, species, None, None, false) else {
            continue;
        };
        if plan.branching {
            let choose = plan
                .targets
                .first()
                .and_then(|first| {
                    evolution::plan(config, generation, species, Some(first.id), None, false).ok()
                })
                .map_or(plan.points, |chosen| chosen.points);
            match branches
                .iter_mut()
                .find(|(random, chosen, _)| *random == plan.points && *chosen == choose)
            {
                Some(group) => group.2.push(species.name),
                None => branches.push((plan.points, choose, vec![species.name])),
            }
            continue;
        }
        let stage = plan.target.map_or(2, |target| target.stage.max(2));
        stages.entry(stage).or_insert_with(|| {
            json!({
                "stage": stage,
                "sacrifices": plan.sacrifices,
                "required": plan.required,
                "points": plan.points,
            })
        });
    }
    json!({
        "stages": stages.into_values().collect::<Vec<_>>(),
        "branches": branches
            .into_iter()
            .map(|(random, choose, species)| json!({ "species": species, "random": random, "choose": choose }))
            .collect::<Vec<_>>(),
        "dittosPerCopy": config.evolution.dittos_per_copy,
        "metamorph": pcr_core::pokemon::species::ditto(generation).map(|ditto| ditto.name),
    })
}

/// Le prix de revente par rareté, lu sur une espèce de chaque rareté ; `null` pour une rareté qui ne
/// se revend pas.
pub fn sell(config: &Pokemon, all: &[&'static Species]) -> Value {
    let mut seen: BTreeMap<Rarity, &'static Species> = BTreeMap::new();
    for species in all {
        seen.entry(rarity_of(species, config)).or_insert(species);
    }
    json!({
        "byRarity": RARITIES
            .iter()
            .filter_map(|rarity| {
                let species = seen.get(rarity)?;
                let price = sell::pokemon_price(config, species, false);
                Some(json!({ "key": rarity.key(), "label": rarity.label(), "price": (price > 0).then_some(price) }))
            })
            .collect::<Vec<_>>(),
        "shinySellable": seen.values().any(|species| sell::pokemon_price(config, species, true) > 0),
    })
}

/// Les cannes, chacune avec les espèces qu'elle pêche le plus (la tête de sa table).
pub fn fishing(config: &Pokemon, generation: u8) -> Value {
    if !fishing::is_open(config, generation) {
        return json!({ "enabled": false, "rods": [] });
    }
    let rods: Vec<Value> = fishing::rods(config)
        .iter()
        .map(|rod| {
            let key = rod.item.rod.as_ref().map_or("", |rod| rod.pool.as_str());
            let mut pool = fishing::pool(key, generation);
            let total: f64 = pool.iter().map(|(_, weight)| weight).sum();
            pool.sort_by(|a, b| b.1.total_cmp(&a.1));
            json!({
                "key": rod.key,
                "label": rod.label,
                "emoji": rod.emoji,
                "image": items::image_url(rod.sprite),
                "description": rod.item.description,
                "price": fishing::price(rod),
                "base": fishing::is_base(rod),
                "species": pool.len(),
                "top": if total > 0.0 {
                    pool.iter()
                        .take(4)
                        .map(|(species, weight)| json!({ "name": species.name, "share": weight / total }))
                        .collect::<Vec<_>>()
                } else {
                    Vec::new()
                },
            })
        })
        .collect();
    json!({
        "enabled": true,
        "fleeSeconds": config.fishing.flee_seconds,
        // Le facteur que subissent ses espèces à l'état sauvage (1 : aucun).
        "wildRarityFactor": fishing::wild_rarity_factor(config, generation),
        "rods": rods,
    })
}

/// Les starters des générations ouvertes avec leur lignée, et ce que rapporte chaque palier.
pub fn starters(config: &Pokemon, active: u8) -> Value {
    let line = |first: &'static Species| -> Vec<&str> {
        (1..)
            .map_while(|stage| starter::lineage_at(first, stage))
            .map(|species| species.name)
            .collect()
    };
    json!({
        "tiers": starter::tiers(config)
            .iter()
            .map(|tier| json!({ "percent": tier.percent, "stage": tier.stage, "shiny": tier.shiny }))
            .collect::<Vec<_>>(),
        "generations": starter::generations(config, active)
            .into_iter()
            .map(|generation| json!({
                "generation": generation,
                "choices": starter::choices(config, generation)
                    .into_iter()
                    .map(|species| json!({ "name": species.name, "line": line(species) }))
                    .collect::<Vec<_>>(),
            }))
            .collect::<Vec<_>>(),
    })
}

/// Les balls spéciales en vente, avec la phrase même de la boutique.
pub fn shop(config: &Pokemon, generation: u8) -> Value {
    let specials = &config.capture.special_balls;
    json!({
        "maxHeld": specials.max_held,
        "dailyLimit": specials.daily_limit,
        "balls": throw::open_specials(config, generation)
            .map(|(key, ball)| json!({
                "key": key,
                "label": ball.label,
                "emoji": ball.emoji,
                "image": items::image_url(Some(&ball.sprite)),
                "price": ball.price,
                "effect": shop::effect(config, ball, generation),
            }))
            .collect::<Vec<_>>(),
    })
}
