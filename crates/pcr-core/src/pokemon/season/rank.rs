//! Les classements du bilan, calculés sur ce que la base a rendu. Une égalité ne dépend jamais de
//! l'ordre des lignes : à score égal, l'identifiant (dresseur ou espèce) tranche, et deux calculs du
//! même bilan donnent le même message.

use std::collections::{BTreeMap, HashMap};

use super::{Champion, Champions, Fled, ItemLuck, Lottery, Luck, Rarest, SpeciesCount};
use crate::{
    config::Pokemon,
    pokemon::{
        items::{self, Table},
        species,
        weights::{Draw, Pool},
    },
};

fn top(size: u32) -> usize {
    usize::try_from(size).unwrap_or(usize::MAX)
}

/// Les `size` premières espèces selon `compare`, le numéro tranchant les égalités.
pub fn top_species<T>(
    mut entries: Vec<T>,
    species_of: impl Fn(&T) -> u16,
    compare: impl Fn(&T, &T) -> std::cmp::Ordering,
    size: u32,
) -> Vec<T> {
    entries.sort_by(|a, b| compare(a, b).then(species_of(a).cmp(&species_of(b))));
    entries.truncate(top(size));
    entries
}

/// Une apparition de la saison, par espèce : (espèce, vues, fuites).
pub type Seen = (u16, i64, i64);

pub fn most_seen(spawns: &[Seen], size: u32) -> Vec<SpeciesCount> {
    top_species(
        spawns
            .iter()
            .map(|(species, seen, _)| SpeciesCount {
                species: *species,
                count: *seen,
            })
            .collect(),
        |e| e.species,
        |a, b| b.count.cmp(&a.count),
        size,
    )
}

/// Les moins apparus parmi les apparitions possibles de la saison (poids d'apparition de sa
/// génération, pêche comprise), légendaires exclus : un compte de 0 est permis, c'est justement
/// une espèce qui n'est pas venue. Sans une seule apparition, la liste ne désignerait personne.
pub fn shyest(
    config: &Pokemon,
    season: u8,
    spawns: &[Seen],
    size: u32,
) -> Option<Vec<SpeciesCount>> {
    if spawns.is_empty() {
        return None;
    }
    let seen: HashMap<u16, i64> = spawns.iter().map(|(s, n, _)| (*s, *n)).collect();
    let draw = Draw::new(config, season);
    let pool = Pool::spawn(config);
    Some(top_species(
        species::all(season)
            .filter(|s| !s.is_legendary() && draw.weight(s, pool) > 0.0)
            .map(|s| SpeciesCount {
                species: s.id,
                count: seen.get(&s.id).copied().unwrap_or(0),
            })
            .collect(),
        |e| e.species,
        |a, b| a.count.cmp(&b.count),
        size,
    ))
}

/// Le taux de fuite : une espèce vue trop peu ne dit rien, et un taux nul n'est pas un « boudé ».
pub fn most_fled(spawns: &[Seen], min_seen: u32, size: u32) -> Vec<Fled> {
    #[allow(clippy::cast_precision_loss)] // des comptes d'apparitions
    let rate = |e: &Fled| e.fled as f64 / e.seen as f64;
    top_species(
        spawns
            .iter()
            .filter(|(_, seen, fled)| *seen >= i64::from(min_seen) && *fled > 0)
            .map(|(species, seen, fled)| Fled {
                species: *species,
                fled: *fled,
                seen: *seen,
            })
            .collect(),
        |e| e.species,
        |a, b| rate(b).total_cmp(&rate(a)).then(b.seen.cmp(&a.seen)),
        size,
    )
}

/// Les champions : qui possède le plus d'espèces du Pokédex de la saison à la fin, légendaires
/// exclus. `held` : (dresseur, espèce, plus ancienne ligne de la boîte) ; `events` : la plus ancienne
/// acquisition datée (capture, parc, éclosion, starter, échange, évolution), qui l'emporte sur la date
/// de la ligne (une évolution garde la date de capture de sa pré-évolution). À nombre égal, le plus
/// rapide gagne.
pub fn champions<S: std::hash::BuildHasher>(
    season: u8,
    held: &[(i64, u16, i64)],
    events: &HashMap<(i64, u16), i64, S>,
    end: i64,
    podium: u32,
) -> Option<Champions> {
    let dex: std::collections::BTreeSet<u16> = species::all(season)
        .filter(|s| !s.is_legendary())
        .map(|s| s.id)
        .collect();
    let mut players: BTreeMap<i64, Champion> = BTreeMap::new();
    for (user, species, first) in held {
        if !dex.contains(species) {
            continue;
        }
        let acquired = events.get(&(*user, *species)).copied().unwrap_or(*first);
        // Une espèce acquise à la fin de la saison, ou après, est celle de la suivante.
        if acquired >= end {
            continue;
        }
        let player = players.entry(*user).or_insert(Champion {
            user: *user,
            owned: 0,
            reached_at: 0,
        });
        player.owned += 1;
        player.reached_at = player.reached_at.max(acquired);
    }
    let mut entries: Vec<Champion> = players.into_values().collect();
    entries.sort_by(|a, b| {
        b.owned
            .cmp(&a.owned)
            .then(a.reached_at.cmp(&b.reached_at))
            .then(a.user.cmp(&b.user))
    });
    entries.truncate(top(podium));
    (!entries.is_empty()).then(|| Champions {
        total: i64::try_from(dex.len()).unwrap_or(i64::MAX),
        entries,
    })
}

/// La chance à la capture : (dresseur, lancers, captures, captures attendues). Les plus chanceux
/// sont au-dessus de 1, les moins chanceux en dessous : jamais un dresseur sur les deux podiums.
/// Moins de `min_throws` lancers ne disent rien de la chance. À rapport égal, celui qui a le plus
/// lancé.
pub fn capture_luck(
    rows: &[(i64, i64, i64, f64)],
    min_throws: u32,
    podium: u32,
) -> (Vec<Luck>, Vec<Luck>) {
    #[allow(clippy::cast_precision_loss)] // des comptes de captures
    let players: Vec<Luck> = rows
        .iter()
        .filter(|(_, throws, _, expected)| *throws >= i64::from(min_throws) && *expected > 0.0)
        .map(|(user, throws, catches, expected)| Luck {
            user: *user,
            throws: *throws,
            catches: *catches,
            expected: *expected,
            ratio: *catches as f64 / expected,
        })
        .collect();
    let ranked = |kept: fn(f64) -> bool, order: f64| {
        let mut list: Vec<Luck> = players.iter().copied().filter(|p| kept(p.ratio)).collect();
        list.sort_by(|a, b| {
            (order * (a.ratio - b.ratio))
                .total_cmp(&0.0)
                .then(b.throws.cmp(&a.throws))
                .then(a.user.cmp(&b.user))
        });
        list.truncate(top(podium));
        list
    };
    (ranked(|r| r > 1.0, -1.0), ranked(|r| r < 1.0, 1.0))
}

/// Une table d'objets de la chance : celle de la loterie, ou celle des objets tenus et ramassés.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemPool {
    Drop,
    Lottery,
}

/// La chance aux objets : un objet vaut sa rareté N = (poids total de sa table) / (son poids), un
/// objet qui sort une fois sur N, aux poids de la génération de la saison. `rows` : (dresseur,
/// objet, table, quantité). Un objet hors de la table de la saison n'a pas de rareté.
pub fn item_luck(
    config: &Pokemon,
    season: u8,
    rows: &[(i64, String, ItemPool, i64)],
    podium: u32,
) -> Option<Vec<ItemLuck>> {
    let weight = |pool: ItemPool, key: &str| {
        let table = match pool {
            ItemPool::Drop => Table::Held,
            ItemPool::Lottery => Table::Lottery,
        };
        items::get(config, key).map_or(0.0, |item| table.weight(&item, config, season))
    };
    let total =
        |pool: ItemPool| -> f64 { items::all(config).map(|item| weight(pool, item.key)).sum() };
    let totals = [total(ItemPool::Drop), total(ItemPool::Lottery)];
    let mut players: BTreeMap<i64, ItemLuck> = BTreeMap::new();
    for (user, key, pool, quantity) in rows {
        let item_weight = weight(*pool, key);
        if item_weight <= 0.0 {
            continue;
        }
        let rarity = totals[usize::from(*pool == ItemPool::Lottery)] / item_weight;
        let player = players.entry(*user).or_insert(ItemLuck {
            user: *user,
            items: 0,
            score: 0.0,
            rarest: None,
        });
        player.items += quantity;
        #[allow(clippy::cast_precision_loss)] // des quantités d'objets
        {
            player.score += *quantity as f64 * rarity;
        }
        if player.rarest.as_ref().is_none_or(|r| rarity > r.rarity) {
            player.rarest = Some(Rarest {
                item: key.clone(),
                rarity,
            });
        }
    }
    let mut entries: Vec<ItemLuck> = players.into_values().collect();
    entries.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then(b.items.cmp(&a.items))
            .then(a.user.cmp(&b.user))
    });
    entries.truncate(top(podium));
    (!entries.is_empty()).then_some(entries)
}

/// Les moins chanceux à la loterie : sous le taux de victoires de la saison entière, avec au moins
/// `min_draws` tirages. Celui qui n'a jamais perdu n'y est jamais.
pub fn lottery_losers(rows: &[Lottery], min_draws: u32, podium: u32) -> Option<Vec<Lottery>> {
    let draws: i64 = rows.iter().map(|r| r.draws).sum();
    if draws == 0 {
        return None;
    }
    let wins: i64 = rows.iter().map(|r| r.wins).sum();
    #[allow(clippy::cast_precision_loss)] // des comptes de tirages
    let rate = |wins: i64, draws: i64| wins as f64 / draws as f64;
    let season_rate = rate(wins, draws);
    let mut entries: Vec<Lottery> = rows
        .iter()
        .copied()
        .filter(|r| {
            r.draws >= i64::from(min_draws)
                && r.wins < r.draws
                && rate(r.wins, r.draws) < season_rate
        })
        .collect();
    entries.sort_by(|a, b| {
        rate(a.wins, a.draws)
            .total_cmp(&rate(b.wins, b.draws))
            .then(b.draws.cmp(&a.draws))
            .then(a.user.cmp(&b.user))
    });
    entries.truncate(top(podium));
    (!entries.is_empty()).then_some(entries)
}

/// La série de ratés la plus improbable : pour chaque (dresseur, apparition), la chance d'avoir raté
/// tous ses lancers est le produit des (1 − p). Le plus petit produit gagne, à égalité le plus de
/// ratés ; une chance nulle (un raté à 100 %) n'a pas de « 1 sur X ». `misses` : (dresseur,
/// apparition, probabilité), dans l'ordre des lancers. Rend (dresseur, apparition, ratés, chance).
pub fn unluckiest_streak(misses: &[(i64, i64, f64)]) -> Option<(i64, i64, i64, f64)> {
    let mut streaks: BTreeMap<(i64, i64), (i64, f64)> = BTreeMap::new();
    for (user, spawn, probability) in misses {
        let streak = streaks.entry((*user, *spawn)).or_insert((0, 1.0));
        streak.0 += 1;
        streak.1 *= 1.0 - probability;
    }
    let mut worst: Option<(i64, i64, i64, f64)> = None;
    for ((user, spawn), (count, chance)) in streaks {
        if chance <= 0.0 {
            continue;
        }
        // `total_cmp` : une égalité exacte des chances est voulue, le plus de ratés départage.
        let better = worst.is_none_or(|(_, _, w_count, w_chance)| {
            chance
                .total_cmp(&w_chance)
                .then(w_count.cmp(&count))
                .is_lt()
        });
        if better {
            worst = Some((user, spawn, count, chance));
        }
    }
    worst
}
