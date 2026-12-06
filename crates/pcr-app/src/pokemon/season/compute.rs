//! Le calcul d'un bilan : une lecture par rubrique, sur la fenêtre [`start`, `end`[, puis les
//! classements purs de `pcr_core`. Rien n'est écrit. Une lecture qui échoue se journalise et laisse sa
//! rubrique vide, mais son nom entre dans `failures` : la publication ne poste ni un bilan amputé,
//! ni un « rien à raconter » qui clorait pour de bon une saison simplement illisible.

use std::{collections::HashMap, future::Future};

use pcr_core::{
    config::GameConfig,
    pokemon::{
        season::{
            BallCount, Champions, Fight, LegendaryCatch, Lottery, Luckiest, PAYLOAD_VERSION, Parts,
            PokemonStats, Rare, SpeciesCount, Spending, Stats, Streak, Throws, TrainerStats,
            UserCount, Visitor,
            rank::{self, ItemPool},
        },
        species,
    },
};
use pcr_db::{
    Conn, DbError,
    pokemon::season::{pokemon as reads, trainers},
};

/// La fenêtre d'une saison.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    pub season: u8,
    pub start: i64,
    pub end: i64,
}

/// Les échecs de lecture d'un calcul.
#[derive(Debug, Default)]
struct Failures(Vec<String>);

impl Failures {
    async fn attempt<T>(
        &mut self,
        label: &str,
        read: impl Future<Output = Result<T, DbError>>,
    ) -> Option<T> {
        match read.await {
            Ok(value) => Some(value),
            Err(error) => {
                tracing::error!(?error, section = label, "season recap read failed");
                self.0.push(label.to_owned());
                None
            }
        }
    }
}

fn species_id(id: i64) -> Option<u16> {
    u16::try_from(id).ok()
}

fn top(size: u32) -> i64 {
    i64::from(size)
}

/// Le bilan de `window`, lu sur `conn`.
pub async fn compute(conn: &mut Conn, config: &GameConfig, window: Window) -> Stats {
    let mut failures = Failures::default();
    let pokemon = pokemon_stats(conn, config, window, &mut failures).await;
    let trainers = trainer_stats(conn, config, window, &mut failures).await;
    Stats {
        version: PAYLOAD_VERSION,
        season: window.season,
        start: window.start,
        end: window.end,
        failures: failures.0,
        pokemon,
        trainers,
    }
}

async fn pokemon_stats(
    conn: &mut Conn,
    config: &GameConfig,
    Window { season, start, end }: Window,
    failures: &mut Failures,
) -> PokemonStats {
    let recap = &config.pokemon.season_recap;
    let spawns = spawns(conn, start, end, failures).await;
    let captures = failures
        .attempt("captures", reads::captures(conn, start, end))
        .await;
    let throws = failures
        .attempt("lancers", reads::throws(conn, start, end))
        .await;
    let safari = failures
        .attempt("parc safari", reads::safari(conn, start, end))
        .await;
    let legendaries = legendaries(conn, start, end, failures).await;
    let sold = failures
        .attempt(
            "plus vendus",
            reads::most_sold(conn, start, end, top(recap.top_size)),
        )
        .await;
    let evolutions = failures
        .attempt("évolutions", reads::evolutions(conn, start, end))
        .await;
    let spent = failures
        .attempt("points dépensés", reads::spending(conn, start, end))
        .await;
    let luckiest = failures
        .attempt(
            "capture la plus chanceuse",
            reads::luckiest(conn, start, end),
        )
        .await;
    let streak = streak(conn, start, end, failures).await;
    let fight = failures
        .attempt(
            "plus longue résistance",
            reads::longest_fight(conn, start, end),
        )
        .await
        .flatten();
    let ball = failures
        .attempt("ball préférée", reads::favorite_ball(conn, start, end))
        .await
        .flatten();

    let (caught, shiny, legendary) = tally(captures.as_deref().unwrap_or_default());
    let size = recap.top_size;
    let count = |(species, count): (u16, i64)| SpeciesCount { species, count };
    PokemonStats {
        spawns: spawns.as_ref().map(|rows| rows.iter().map(|r| r.1).sum()),
        throws: throws.zip(safari).map(|((n, _), (balls, _))| Throws {
            total: n + balls,
            safari: balls,
        }),
        spending: spending(throws, safari, spent),
        evolutions,
        most_seen: spawns.as_ref().map(|rows| rank::most_seen(rows, size)),
        shyest: spawns
            .as_ref()
            .and_then(|rows| rank::shyest(&config.pokemon, season, rows, size)),
        most_caught: captures.as_ref().map(|_| {
            rank::top_species(
                caught.into_iter().map(count).collect(),
                |e| e.species,
                |a, b| b.count.cmp(&a.count),
                size,
            )
        }),
        most_fled: spawns
            .as_ref()
            .map(|rows| rank::most_fled(rows, recap.min_spawns_for_flee_rate, size)),
        most_sold: sold.map(|rows| {
            rows.into_iter()
                .filter_map(|(s, n)| Some(count((species_id(s)?, n))))
                .collect()
        }),
        rare: captures.as_ref().zip(legendaries).map(|(_, rows)| Rare {
            shiny,
            legendary,
            legendaries: legendary_catches(rows),
        }),
        luckiest_catch: luckiest.flatten().and_then(|(user, s, probability)| {
            Some(Luckiest {
                user,
                species: species_id(s)?,
                probability,
            })
        }),
        unluckiest_streak: streak,
        longest_fight: fight.and_then(|(s, throws, status)| {
            Some(Fight {
                species: species_id(s)?,
                throws,
                status,
            })
        }),
        favorite_ball: ball.map(|(ball, count)| BallCount { ball, count }),
    }
}

/// Les apparitions par espèce.
async fn spawns(
    conn: &mut Conn,
    start: i64,
    end: i64,
    failures: &mut Failures,
) -> Option<Vec<rank::Seen>> {
    let rows = failures
        .attempt("apparitions", reads::spawns(conn, start, end))
        .await?;
    Some(
        rows.into_iter()
            .filter_map(|(s, seen, fled)| Some((species_id(s)?, seen, fled)))
            .collect(),
    )
}

/// Les captures de légendaires, et qui les a faites.
async fn legendaries(
    conn: &mut Conn,
    start: i64,
    end: i64,
    failures: &mut Failures,
) -> Option<Vec<(i64, bool, Option<i64>)>> {
    let ids: Vec<u16> = species::all_data()
        .iter()
        .filter(|s| s.is_legendary())
        .map(|s| s.id)
        .collect();
    failures
        .attempt("légendaires", reads::catches_of(conn, start, end, &ids))
        .await
}

/// Les points dépensés. Des lancers ou des visites illisibles fausseraient le total : la rubrique
/// s'en va.
fn spending(
    throws: Option<(i64, i64)>,
    safari: Option<(i64, i64)>,
    spent: Option<reads::Spent>,
) -> Option<Spending> {
    let ((_, throws), (_, safari), spent) = (throws?, safari?, spent?);
    let parts = Parts {
        throws,
        fusions: spent.evolution_cost,
        safari,
        fishing: spent.fishing,
        shop: spent.shop,
    };
    Some(Spending {
        total: parts.throws + parts.fusions + parts.safari + parts.fishing + parts.shop,
        parts,
    })
}

fn legendary_catches(rows: Vec<(i64, bool, Option<i64>)>) -> Vec<LegendaryCatch> {
    rows.into_iter()
        .filter_map(|(s, shiny, user)| {
            Some(LegendaryCatch {
                species: species_id(s)?,
                shiny,
                user,
            })
        })
        .collect()
}

/// La série de ratés la plus improbable, et l'espèce de son apparition.
async fn streak(conn: &mut Conn, start: i64, end: i64, failures: &mut Failures) -> Option<Streak> {
    let misses = failures
        .attempt("malchance", reads::misses(conn, start, end))
        .await?;
    let (user, spawn, misses, chance) = rank::unluckiest_streak(&misses)?;
    let species = failures
        .attempt("malchance", reads::species_of(conn, spawn))
        .await
        .flatten()
        .and_then(species_id)?;
    Some(Streak {
        user,
        species,
        misses,
        chance,
    })
}

/// Les captures par espèce, et combien de shiny et de légendaires.
fn tally(captures: &[(i64, bool, i64)]) -> (HashMap<u16, i64>, i64, i64) {
    let mut caught: HashMap<u16, i64> = HashMap::new();
    let (mut shiny, mut legendary) = (0, 0);
    for (id, is_shiny, count) in captures {
        let Some(id) = species_id(*id) else { continue };
        *caught.entry(id).or_default() += count;
        if *is_shiny {
            shiny += count;
        }
        if species::get(id).is_some_and(species::Species::is_legendary) {
            legendary += count;
        }
    }
    (caught, shiny, legendary)
}

async fn trainer_stats(
    conn: &mut Conn,
    config: &GameConfig,
    Window { season, start, end }: Window,
    failures: &mut Failures,
) -> TrainerStats {
    let recap = &config.pokemon.season_recap;
    let podium = recap.podium_size;
    let limit = top(podium);
    let champions = champions(conn, season, end, podium, failures).await;
    let luck = failures
        .attempt(
            "chance à la capture",
            trainers::capture_luck(conn, start, end),
        )
        .await
        .map(|rows| rank::capture_luck(&rows, recap.min_throws_for_luck, podium));
    let items = failures
        .attempt("chance aux objets", trainers::lucky_items(conn, start, end))
        .await
        .and_then(|rows| {
            let rows: Vec<(i64, String, ItemPool, i64)> = rows
                .into_iter()
                .map(|(user, key, lottery, quantity)| {
                    let pool = if lottery {
                        ItemPool::Lottery
                    } else {
                        ItemPool::Drop
                    };
                    (user, key, pool, quantity)
                })
                .collect();
            rank::item_luck(&config.pokemon, season, &rows, podium)
        });
    // La saison 1 lit les compteurs cumulés : tout l'historique d'avant le journal lui appartient.
    let lottery = if season == 1 {
        failures
            .attempt("loterie", trainers::lottery_first(conn, end))
            .await
    } else {
        failures
            .attempt("loterie", trainers::lottery(conn, start, end))
            .await
    }
    .and_then(|rows| {
        let rows: Vec<Lottery> = rows
            .into_iter()
            .map(|(user, wins, draws)| Lottery { user, wins, draws })
            .collect();
        rank::lottery_losers(&rows, recap.min_lottery_draws, podium)
    });
    let users = |rows: Vec<(i64, i64)>| -> Option<Vec<UserCount>> {
        let list: Vec<UserCount> = rows
            .into_iter()
            .map(|(user, count)| UserCount { user, count })
            .collect();
        (!list.is_empty()).then_some(list)
    };
    let cleaners = failures
        .attempt("nettoyeurs", trainers::cleaners(conn, start, end, limit))
        .await
        .and_then(users);
    let safari = failures
        .attempt(
            "visiteurs du safari",
            trainers::visitors(conn, start, end, limit),
        )
        .await
        .and_then(|rows| {
            let list: Vec<Visitor> = rows
                .into_iter()
                .map(|(user, count, catches)| Visitor {
                    user,
                    count,
                    catches,
                })
                .collect();
            (!list.is_empty()).then_some(list)
        });
    let fishers = failures
        .attempt("pêcheurs", trainers::fishers(conn, start, end, limit))
        .await
        .and_then(users);
    let traders = failures
        .attempt("échangeurs", trainers::traders(conn, start, end, limit))
        .await
        .and_then(users);
    let (lucky, unlucky) = luck.unwrap_or_default();
    TrainerStats {
        champions,
        lucky: (!lucky.is_empty()).then_some(lucky),
        unlucky: (!unlucky.is_empty()).then_some(unlucky),
        item_luck: items,
        lottery,
        cleaners,
        safari,
        fishers,
        traders,
    }
}

async fn champions(
    conn: &mut Conn,
    season: u8,
    end: i64,
    podium: u32,
    failures: &mut Failures,
) -> Option<Champions> {
    let held = failures.attempt("champions", trainers::held(conn)).await?;
    let events = failures
        .attempt("champions", trainers::acquisitions(conn))
        .await?;
    let held: Vec<(i64, u16, i64)> = held
        .into_iter()
        .filter_map(|(user, s, at)| Some((user, species_id(s)?, at)))
        .collect();
    let events: HashMap<(i64, u16), i64> = events
        .into_iter()
        .filter_map(|(user, s, at)| Some(((user, species_id(s)?), at)))
        .collect();
    rank::champions(season, &held, &events, end, podium)
}
