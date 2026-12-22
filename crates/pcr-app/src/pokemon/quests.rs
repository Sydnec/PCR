//! Les quêtes du jour et de la semaine : ce qu'un dresseur en voit, et la réclamation des
//! récompenses (une transaction : revendication, objets et journal, ou rien).
//!
//! Le tirage est paresseux : la première lecture d'une période le fait et le fige, pour tous. Rien
//! ne s'accroche aux lancers, captures ou œufs : la progression se relit dans leurs journaux.

use jiff::Timestamp;
use pcr_core::{
    config::Pokemon,
    pokemon::{
        bag::{self, DISABLED, Overflow},
        items as catalogue,
        quests::{self as rules, Activity, Capture, Kind, Period, Quest, Reward, Scope},
    },
};
use pcr_db::{
    Conn, DbError,
    pokemon::{
        quests::{self as store, Row},
        shop,
    },
};
use rand::Rng;

use super::items;
use crate::{App, error::UseCaseError};

mod announce;

pub use announce::{DAILY_JOB, WEEKLY_JOB};

/// La source d'une récompense dans le journal des objets.
const SOURCE: &str = "quete";

/// Une quête, vue par un dresseur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    slot: i64,
    pub quest: Quest,
    pub progress: i64,
    pub claimed: bool,
}

impl Entry {
    pub fn done(&self) -> bool {
        self.progress >= i64::from(self.quest.target)
    }

    /// Finie, et sa récompense attend.
    pub fn claimable(&self) -> bool {
        self.done() && !self.claimed
    }
}

/// Les quêtes d'une période.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Board {
    period: Period,
    pub entries: Vec<Entry>,
}

impl Board {
    pub fn scope(&self) -> Scope {
        self.period.scope
    }

    pub fn ends_at(&self) -> Timestamp {
        self.period.end
    }
}

/// Le panneau d'un dresseur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    /// Aujourd'hui, puis cette semaine.
    pub current: Vec<Board>,
    /// Hier et la semaine dernière, réduites à ce qui se réclame encore.
    pub late: Vec<Board>,
}

impl View {
    pub fn claimable(&self) -> usize {
        self.current
            .iter()
            .chain(&self.late)
            .flat_map(|board| &board.entries)
            .filter(|entry| entry.claimable())
            .count()
    }
}

fn from_row(row: Row) -> Option<(i64, Quest)> {
    Some((
        row.slot,
        Quest {
            kind: Kind::from_key(&row.kind)?,
            target: u32::try_from(row.target).ok()?,
            param: row.param,
            reward: serde_json::from_str(&row.reward).ok()?,
        },
    ))
}

async fn drawn(conn: &mut Conn, period: Period) -> Result<Vec<(i64, Quest)>, DbError> {
    let rows = store::drawn(conn, period.scope.key(), &period.key()).await?;
    Ok(rows.into_iter().filter_map(from_row).collect())
}

/// Tire les quêtes des périodes en cours qui ne le sont pas encore. La lecture d'abord : le cas
/// courant ne prend pas l'écrivain unique.
async fn ensure_drawn(app: &App, rng: &mut (impl Rng + ?Sized)) -> Result<(), DbError> {
    let now = app.clock.now();
    for scope in [Scope::Day, Scope::Week] {
        let period = Period::at(scope, now);
        let key = period.key();
        {
            let mut conn = app.db.reader().acquire().await?;
            if !store::drawn(&mut conn, scope.key(), &key).await?.is_empty() {
                continue;
            }
        }
        let mut tx = app.db.writer().begin().await?;
        // Un autre dresseur a pu les tirer entre-temps.
        if !store::drawn(&mut tx, scope.key(), &key).await?.is_empty() {
            continue;
        }
        let last: Vec<(Kind, Reward)> = store::last_rewards(&mut tx, scope.key())
            .await?
            .into_iter()
            .filter_map(|(kind, reward)| {
                Some((Kind::from_key(&kind)?, serde_json::from_str(&reward).ok()?))
            })
            .collect();
        let config = app.game_config();
        let quests = rules::draw(&config.pokemon, super::generation(app), scope, &last, rng);
        for (slot, quest) in (0_i64..).zip(quests) {
            let row = Row {
                slot,
                kind: quest.kind.key().to_owned(),
                target: i64::from(quest.target),
                param: quest.param,
                reward: serde_json::json!(quest.reward).to_string(),
            };
            store::insert(&mut tx, scope.key(), &key, &row).await?;
        }
        tx.commit().await?;
    }
    Ok(())
}

async fn activity(conn: &mut Conn, user: i64, period: Period) -> Result<Activity, DbError> {
    let (start, end) = (period.start.as_millisecond(), period.end.as_millisecond());
    let counts = store::counts(conn, user, start, end).await?;
    let captures = store::captures(conn, user, start, end).await?;
    Ok(Activity {
        throws: counts.throws,
        lottery: counts.lottery,
        fishing: counts.fishing,
        evolutions: counts.evolutions,
        laid: counts.laid,
        hatched: counts.hatched,
        captures: captures
            .into_iter()
            .map(|capture| Capture {
                species: capture.species,
                shiny: capture.shiny,
                new: capture.new,
                safari: capture.safari,
            })
            .collect(),
        daily_quests: 0,
    })
}

/// Les quêtes du jour finies pendant la semaine, réclamées ou non.
async fn daily_done(
    conn: &mut Conn,
    config: &Pokemon,
    user: i64,
    week: Period,
) -> Result<i64, DbError> {
    let mut done = 0;
    for day in week.days() {
        let quests: Vec<Quest> = drawn(conn, day)
            .await?
            .into_iter()
            .map(|(_, quest)| quest)
            .filter(|quest| quest.kind != Kind::Bonus)
            .collect();
        if quests.is_empty() {
            continue;
        }
        let activity = activity(conn, user, day).await?;
        done += rules::board(config, &quests, &activity)
            .iter()
            .zip(&quests)
            .filter(|(progress, quest)| **progress >= i64::from(quest.target))
            .map(|_| 1)
            .sum::<i64>();
    }
    Ok(done)
}

async fn board(
    conn: &mut Conn,
    config: &Pokemon,
    user: i64,
    period: Period,
) -> Result<Board, DbError> {
    let (slots, quests): (Vec<i64>, Vec<Quest>) = drawn(conn, period).await?.into_iter().unzip();
    if quests.is_empty() {
        return Ok(Board {
            period,
            entries: Vec::new(),
        });
    }
    let mut activity = activity(conn, user, period).await?;
    if quests.iter().any(|quest| quest.kind == Kind::DailyQuests) {
        activity.daily_quests = daily_done(conn, config, user, period).await?;
    }
    let claimed = store::claimed(conn, user, period.scope.key(), &period.key()).await?;
    let progress = rules::board(config, &quests, &activity);
    Ok(Board {
        period,
        entries: slots
            .into_iter()
            .zip(quests)
            .zip(progress)
            .map(|((slot, quest), progress)| Entry {
                slot,
                quest,
                progress,
                claimed: claimed.contains(&slot),
            })
            .collect(),
    })
}

async fn read(conn: &mut Conn, app: &App, config: &Pokemon, user: i64) -> Result<View, DbError> {
    let now = app.clock.now();
    let periods = [Scope::Day, Scope::Week].map(|scope| Period::at(scope, now));
    let mut view = View {
        current: Vec::new(),
        late: Vec::new(),
    };
    for period in periods {
        view.current.push(board(conn, config, user, period).await?);
        let mut late = board(conn, config, user, period.previous()).await?;
        late.entries.retain(Entry::claimable);
        if !late.entries.is_empty() {
            view.late.push(late);
        }
    }
    Ok(view)
}

fn check_open(config: &Pokemon) -> Result<(), UseCaseError> {
    if !config.enabled {
        return Err(UseCaseError::refused(DISABLED));
    }
    if !config.quests.enabled {
        return Err(UseCaseError::refused(rules::CLOSED));
    }
    Ok(())
}

/// Les quêtes de `user` ; tire celles de la période si personne ne les a encore lues.
pub async fn view(
    app: &App,
    user: i64,
    rng: &mut (impl Rng + ?Sized),
) -> Result<View, UseCaseError> {
    let config = app.game_config();
    check_open(&config.pokemon)?;
    ensure_drawn(app, rng).await?;
    let mut conn = app.db.reader().acquire().await.map_err(DbError::from)?;
    Ok(read(&mut conn, app, &config.pokemon, user).await?)
}

/// Combien de récompenses attendent `user` : 0 quand les quêtes sont coupées. Ne tire rien.
pub async fn pending(app: &App, user: i64) -> Result<usize, DbError> {
    let config = app.game_config();
    if check_open(&config.pokemon).is_err() {
        return Ok(0);
    }
    let mut conn = app.db.reader().acquire().await?;
    Ok(read(&mut conn, app, &config.pokemon, user)
        .await?
        .claimable())
}

/// Ce qu'une réclamation a donné.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claimed {
    /// Une récompense par quête, en toutes lettres.
    pub rewards: Vec<String>,
    /// Ce qu'une limite de détention a changé ou vendu d'office.
    pub notices: Vec<String>,
}

impl Claimed {
    pub fn text(&self) -> String {
        let mut text = format!("🎁 Tu reçois {}.", self.rewards.join(", "));
        for notice in &self.notices {
            text.push(' ');
            text.push_str(notice);
        }
        text
    }
}

/// Réclame toutes les récompenses qui attendent `user`.
pub async fn claim(app: &App, user: i64) -> Result<Claimed, UseCaseError> {
    let config = app.game_config();
    let config = &config.pokemon;
    check_open(config)?;
    let now_ms = app.clock.now_ms();
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    let view = read(&mut tx, app, config, user).await?;
    let mut claimed = Claimed {
        rewards: Vec::new(),
        notices: Vec::new(),
    };
    for board in view.late.iter().chain(&view.current) {
        for entry in board.entries.iter().filter(|entry| entry.claimable()) {
            let (scope, period) = (board.period.scope.key(), board.period.key());
            if !store::claim(&mut tx, user, scope, &period, entry.slot, now_ms).await? {
                continue;
            }
            for (key, quantity) in &entry.quest.reward {
                let notice = give(&mut tx, config, user, key, i64::from(*quantity), now_ms).await?;
                claimed.notices.extend(notice);
            }
            claimed
                .rewards
                .push(rules::reward_text(config, &entry.quest.reward));
        }
    }
    if claimed.rewards.is_empty() {
        return Err(UseCaseError::refused(rules::NOTHING));
    }
    tx.commit().await.map_err(DbError::from)?;
    Ok(claimed)
}

/// Donne un objet du catalogue, ou des balls de la boutique. Celles-ci passent au-dessus du plafond
/// en poche : il borne les achats, et une récompense gagnée ne se perd pas.
async fn give(
    conn: &mut Conn,
    config: &Pokemon,
    user: i64,
    key: &str,
    quantity: i64,
    now_ms: i64,
) -> Result<Option<String>, DbError> {
    if let Some(item) = catalogue::get(config, key) {
        let granted = items::grant(
            conn,
            config,
            user,
            key,
            quantity,
            Overflow::Sell,
            SOURCE,
            now_ms,
        )
        .await?;
        return Ok(granted.and_then(|granted| bag::overflow_notice(config, &item, &granted)));
    }
    let specials = config.capture.special_balls.entries();
    if specials.iter().any(|(ball, _)| *ball == key) {
        shop::deliver(conn, user, key, quantity, now_ms).await?;
    }
    Ok(None)
}

#[cfg(test)]
mod tests;
