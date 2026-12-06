//! `GET /api/rules` : la page Infos, les règles du jeu en chiffres. Chaque nombre est lu dans la
//! configuration en cours ou calculé par la fonction même qui tire au sort : rien n'est recopié, un
//! réglage changé par `/admin config` change la page au prochain affichage. Les parts sont des poids
//! rapportés à leur total, ceux que les tirages cumulent.

mod tables;

use axum::{Json, extract::State};
use pcr_core::{
    config::GameConfig,
    pokemon::{
        capture, charms, eggs, generation, items, lineage, safari,
        species::{self, Species},
        weights::Draw,
    },
};
use serde_json::{Value, json};

use crate::Site;

pub async fn rules(State(site): State<Site>) -> Json<Value> {
    let config = site.app.game_config();
    let now = site.app.clock.now();
    Json(describe(
        &config,
        pcr_app::pokemon::generation(&site.app),
        now,
    ))
}

/// Les gains par rang de message ; les derniers rangs qui valent déjà le tarif suivant ne disent
/// rien de plus.
fn points(config: &GameConfig) -> Value {
    let distribution = &config.message_points_distribution;
    let mut ranks = vec![
        distribution.first,
        distribution.second,
        distribution.third,
        distribution.fourth,
        distribution.fifth,
        distribution.sixth,
    ];
    while ranks.last() == Some(&distribution.rest) {
        ranks.pop();
    }
    json!({ "ranks": ranks, "then": distribution.rest })
}

/// La prochaine génération programmée (`generationOpenings`), si sa date est à venir et qu'elle
/// ouvrira vraiment à cette date (le jeu de données la contient).
fn next_generation(config: &GameConfig, active: u8, now: jiff::Timestamp) -> Value {
    let pokemon = &config.pokemon;
    pokemon
        .generation_openings
        .iter()
        .filter_map(|(generation, date)| Some((*generation, date.parse::<jiff::Timestamp>().ok()?)))
        .filter(|(wanted, opens)| {
            *wanted > active && *opens > now && generation::active(pokemon, *opens) >= *wanted
        })
        .min_by_key(|(_, opens)| *opens)
        .map_or(Value::Null, |(generation, opens)| {
            json!({ "generation": generation, "opensAt": opens.as_millisecond() })
        })
}

/// Garde-fou de la liste des appâts : un plafond jamais atteint ne la rend pas infinie (celui de la v1).
const MAX_BAIT_STEPS: u32 = 10;

/// Les paliers d'appât du parc : chaque appât de plus, jusqu'au plafond.
fn bait_steps(config: &pcr_core::config::Safari) -> Vec<Value> {
    let mut steps = Vec::new();
    for stacks in 0..=MAX_BAIT_STEPS {
        let factor = safari::bait_factor(config, stacks);
        steps.push(json!({ "factor": factor, "flee": safari::flee_chance(config, stacks) }));
        if factor >= config.bait_max_multiplier {
            break;
        }
    }
    steps
}

fn describe(config: &GameConfig, active: u8, now: jiff::Timestamp) -> Value {
    let pokemon = &config.pokemon;
    let draw = Draw::new(pokemon, active);
    let spawn = &pokemon.spawn;
    let park = &pokemon.safari;
    let all: Vec<&'static Species> = species::all(active).collect();
    json!({
        // La v2 se joue par panneaux et boutons, sans commandes `/pk` à lister.
        "commands": [],
        "generation": active,
        "nextGeneration": next_generation(config, active, now),
        "points": points(config),
        "spawn": {
            "messages": spawn.messages_per_spawn,
            "minDelayMinutes": spawn.min_delay_minutes,
            "afterEndMinutes": spawn.min_delay_after_end_minutes,
            "fleeMinutes": spawn.flee_after_minutes,
            "legendaryFleeMultiplier": spawn.legendary_flee_multiplier,
            "shinyOdds": spawn.shiny_odds,
            "heldItemChance": items::Table::Held.chance(pokemon, active),
            "itemDropChance": spawn.item_drop_chance,
            "rarities": tables::rarity_shares(&draw, &all, false),
        },
        // Un charme par génération ouverte : combien d'espèces il demande.
        "charm": {
            "multiplier": capture::charm_multiplier(pokemon),
            "generations": (1..=active)
                .filter_map(|generation| {
                    let charm = items::charm_item(pokemon, generation)?;
                    Some(json!({
                        "generation": generation,
                        "label": charm.label,
                        "required": charms::required(generation).count(),
                    }))
                })
                .collect::<Vec<_>>(),
        },
        "capture": {
            "cooldownSeconds": pokemon.capture.throw_cooldown_seconds,
            "balls": tables::capture_balls(pokemon),
            "table": tables::catch_table(&draw, &all),
        },
        "shop": tables::shop(pokemon, active),
        "fishing": tables::fishing(pokemon, active),
        "starters": tables::starters(pokemon, active),
        "items": tables::items(pokemon, active),
        "lottery": {
            "enabled": pokemon.lottery.enabled,
            "winChance": items::Table::Lottery.chance(pokemon, active),
            "lotDecay": pokemon.lottery.lot_decay,
        },
        "evolution": tables::evolution(pokemon, active, &all),
        "eggs": {
            "enabled": pokemon.eggs.enabled,
            "hatchHours": pokemon.eggs.hatch_hours,
            "hatchMessages": eggs::hatch_messages(pokemon),
            "perDay": eggs::per_day(pokemon),
            "shinyFactors": [eggs::shiny_factor(pokemon, 1), eggs::shiny_factor(pokemon, 2)],
        },
        "trade": {
            "expiryHours": pokemon.trade.expiry_hours,
            "evolutions": all
                .iter()
                .filter_map(|from| {
                    let to = lineage::trade_evolution_target(from, active, pokemon)?;
                    Some(json!({ "from": from.name, "to": to.name }))
                })
                .collect::<Vec<_>>(),
        },
        "sell": tables::sell(pokemon, &all),
        "lock": pokemon.lock_by_default,
        "safari": {
            "enabled": park.enabled,
            "chancePerHour": park.random_chance_per_hour,
            "minHoursBetween": park.min_hours_between_parks,
            "durationHours": park.park_duration_hours,
            "spawnPauseHours": park.spawn_pause_hours,
            "actions": park.actions_per_session,
            "entryPrice": park.entry_price,
            "entryCooldownHours": park.entry_cooldown_hours,
            "ball": {
                "label": park.ball.label,
                "emoji": park.ball.emoji,
                "image": items::image_url(Some(&park.ball.sprite)),
                "multiplier": park.ball.multiplier,
            },
            "bait": bait_steps(park),
            "fleeFailChance": park.flee_fail_chance,
            "shinyOdds": park.shiny_odds,
            "rarities": tables::rarity_shares(&draw, &all, true),
        },
    })
}
