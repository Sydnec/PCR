//! Entrer au parc : par le bouton d'un parc ouvert (offert), ou en achetant une visite (un Ticket
//! Safari s'il y en a un, des points sinon). Une visite en cours passe avant tout : elle se rouvre,
//! sans rien débiter, même une fois son parc fermé — l'éphémère se ferme d'un geste et personne ne
//! peut le rouvrir à la place de son destinataire.
//!
//! Le débit et la visite tiennent dans la même transaction : plus de remboursement après coup (la
//! v1 rendait les points ou le ticket quand l'insertion échouait).

use pcr_core::{
    config::GameConfig,
    pokemon::{
        items as catalogue,
        safari::{self as rules, GenerationChoice, text},
        species::Sex,
        weights::Draw,
    },
};
use pcr_db::{
    Conn, DbError,
    points::{self, Overdraft, Source},
    pokemon::{
        items as inventory,
        safari::{self as visits, NewSession, Park},
    },
    public_messages,
};
use rand::Rng;

use super::{PARK_MESSAGE, Visit, expire, read};
use crate::{
    App,
    error::UseCaseError,
    pokemon::charms,
    stats::{Counter, UserColumn},
};

/// La clé de l'objet qui ouvre le parc.
const TICKET: &str = "ticket_safari";

/// Ce que l'entrée a coûté.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Payment {
    /// L'entrée d'un parc ouvert.
    Free,
    /// Un Ticket Safari, dont voici le nom.
    Ticket(String),
    /// Le prix en points.
    Points(i64),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Entered {
    Started {
        visit: Box<Visit>,
        payment: Payment,
    },
    /// Une visite courait déjà : la voici, rien n'a été débité.
    Resumed(Box<Visit>),
}

/// Ce qu'un dresseur peut faire du parc en ce moment, dans l'ordre où l'entrée payante le décide :
/// reprendre sa visite, entrer gratuitement dans un parc ouvert, ou acheter une entrée.
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub enabled: bool,
    pub ongoing: Option<Visit>,
    pub free_park: Option<Park>,
    pub price: i64,
    pub balance: i64,
    pub tickets: i64,
    /// Le refus qu'un achat rencontrerait (délai, solde), dit avant de demander confirmation. Jamais
    /// avec un ticket, qui passe outre les deux.
    pub refusal: Option<String>,
    /// La prochaine entrée achetable (ms), délai en cours ; ticket ou pas.
    pub retry_at: Option<i64>,
    /// Ce qui bloque l'achat en points, pour le site (`refusal` en est le texte).
    pub blocked: Option<Blocked>,
    pub choices: Vec<GenerationChoice>,
}

/// Pourquoi l'entrée payante est refusée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blocked {
    Cooldown,
    Balance,
}

impl Blocked {
    /// La clé du site (`blocked`), celle de la v1.
    pub fn key(self) -> &'static str {
        match self {
            Self::Cooldown => "cooldown",
            Self::Balance => "balance",
        }
    }
}

fn enabled(config: &GameConfig) -> bool {
    config.pokemon.enabled && config.pokemon.safari.enabled
}

/// Les Tickets Safari de `user`, s'ils existent au catalogue.
async fn tickets(conn: &mut Conn, config: &GameConfig, user: i64) -> Result<i64, DbError> {
    if catalogue::get(&config.pokemon, TICKET).is_none() {
        return Ok(0);
    }
    inventory::count(conn, user, TICKET).await
}

/// Le refus d'un achat en points : le délai entre deux, puis le solde.
async fn paid_refusal(
    conn: &mut Conn,
    config: &GameConfig,
    user: i64,
    now_ms: i64,
) -> Result<Option<String>, DbError> {
    let safari = &config.pokemon.safari;
    let last = visits::last_paid(conn, user).await?;
    if let Some(retry_at) = rules::paid_retry_at(safari, last, now_ms) {
        return Ok(Some(text::cooldown(retry_at)));
    }
    let price = rules::entry_price(safari);
    let balance = points::balance_in(conn, user).await?;
    Ok((balance < price).then(|| text::too_expensive(price, balance)))
}

/// L'offre du moment, pour le Centre et le site.
pub async fn offer(app: &App, user: i64) -> Result<Offer, DbError> {
    let config = app.game_config();
    let now_ms = app.clock.now().as_millisecond();
    let generation = super::super::generation(app);
    let mut conn = app.db.reader().acquire().await?;
    let ongoing = match visits::ongoing(&mut conn, user, now_ms).await? {
        Some(session) => Some(read(app, &mut conn, session).await?),
        None => None,
    };
    let free_park = visits::free_park_for(&mut conn, user, now_ms).await?;
    let tickets = tickets(&mut conn, &config, user).await?;
    let safari = &config.pokemon.safari;
    let last = visits::last_paid(&mut conn, user).await?;
    let retry_at = rules::paid_retry_at(safari, last, now_ms);
    let price = rules::entry_price(safari);
    let balance = points::balance_in(&mut conn, user).await?;
    let blocked = if tickets > 0 {
        None
    } else if retry_at.is_some() {
        Some(Blocked::Cooldown)
    } else {
        (balance < price).then_some(Blocked::Balance)
    };
    // Le texte du refus se tire des mêmes lectures : l'offre ne se contredit jamais.
    let refusal = match (blocked, retry_at) {
        (Some(Blocked::Cooldown), Some(retry_at)) => Some(text::cooldown(retry_at)),
        (Some(Blocked::Balance), _) => Some(text::too_expensive(price, balance)),
        _ => None,
    };
    Ok(Offer {
        enabled: enabled(&config),
        ongoing,
        free_park,
        price,
        balance,
        tickets,
        refusal,
        retry_at,
        blocked,
        choices: rules::generation_choices(&Draw::new(&config.pokemon, generation)),
    })
}

/// La visite en cours de `user`, à rouvrir.
pub async fn resume(app: &App, user: i64) -> Result<Option<Visit>, DbError> {
    let now_ms = app.clock.now().as_millisecond();
    let mut conn = app.db.reader().acquire().await?;
    match visits::ongoing(&mut conn, user, now_ms).await? {
        Some(session) => Ok(Some(read(app, &mut conn, session).await?)),
        None => Ok(None),
    }
}

/// Ouvre la visite dans la transaction : la première rencontre se tire aux chances du visiteur.
#[allow(clippy::too_many_arguments)] // L'entrée reprend tout ce qui la décide.
async fn start(
    conn: &mut Conn,
    config: &GameConfig,
    generation: u8,
    user: i64,
    park: Option<&Park>,
    cost: i64,
    generations: &str,
    now_ms: i64,
    rng: &mut (impl Rng + ?Sized),
) -> Result<i64, UseCaseError> {
    let safari = &config.pokemon.safari;
    let held = charms::held(conn, config, user).await?;
    let targeted = rules::generations(generations, generation);
    let draw = Draw::new(&config.pokemon, generation);
    let encounter = rules::roll(&draw, targeted.as_deref(), &held, rng)
        .ok_or_else(|| UseCaseError::refused(text::EMPTY_POOL))?;
    let encoded = targeted.as_deref().map(rules::encode_generations);
    let id = visits::insert(
        conn,
        &NewSession {
            park_id: park.map(|park| park.id),
            user_id: user,
            actions: i64::from(safari.actions_per_session),
            entry_cost: cost,
            started_at: now_ms,
            expires_at: rules::session_expiry(safari, now_ms, park.map(|park| park.expires_at)),
            generations: encoded.as_deref(),
            encounter: visits::Encounter {
                species_id: i64::from(encounter.species.id),
                shiny: encounter.shiny,
                catch_rate: i64::from(encounter.species.catch_rate),
                sex: encounter.sex.map(Sex::code),
                form: encounter.form,
            },
        },
    )
    .await?;
    Ok(id)
}

/// La visite en cours, rouverte dans la transaction (les visites échues de `user` closes d'abord).
async fn ongoing(
    app: &App,
    conn: &mut Conn,
    user: i64,
    now_ms: i64,
) -> Result<Option<Visit>, DbError> {
    // Un direct réveillé ici s'écrit après le commit : l'appelant prévient toujours le worker.
    expire(conn, Some(user), now_ms).await?;
    match visits::ongoing(conn, user, now_ms).await? {
        Some(session) => Ok(Some(read(app, conn, session).await?)),
        None => Ok(None),
    }
}

/// Termine une entrée : relit la visite ouverte, valide, et compte l'entrée.
async fn finish(
    app: &App,
    mut tx: pcr_db::Transaction,
    id: i64,
    payment: Payment,
    user: i64,
) -> Result<Entered, UseCaseError> {
    let session = visits::session(&mut tx, id)
        .await?
        .ok_or_else(|| UseCaseError::refused(text::OVER))?;
    let visit = read(app, &mut tx, session).await?;
    tx.commit().await.map_err(DbError::from)?;
    app.public_messages_changed();
    let now = app.clock.now();
    let cost = match payment {
        Payment::Points(price) => price,
        _ => 0,
    };
    let add = |column, delta| {
        app.stats
            .add(now, Counter::PokemonUser { user, column }, delta);
    };
    add(UserColumn::SafariSessions, 1);
    add(UserColumn::SafariPointsSpent, cost);
    add(UserColumn::PointsSpent, cost);
    add(UserColumn::PointsBurned, cost);
    tracing::info!(user, session = id, ?payment, "safari entry");
    Ok(Entered::Started {
        visit: Box::new(visit),
        payment,
    })
}

/// Entre dans le parc `park` (son bouton), en visant `generations` (« 1,2 », vide pour toutes).
pub async fn enter_park(
    app: &App,
    user: i64,
    park: i64,
    generations: &str,
    rng: &mut (impl Rng + Send),
) -> Result<Entered, UseCaseError> {
    let config = app.game_config();
    let generation = super::super::generation(app);
    let now_ms = app.clock.now().as_millisecond();
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    if let Some(visit) = ongoing(app, &mut tx, user, now_ms).await? {
        tx.commit().await.map_err(DbError::from)?;
        app.public_messages_changed();
        return Ok(Entered::Resumed(Box::new(visit)));
    }
    let park = visits::park(&mut tx, park)
        .await?
        .filter(|park| park.open && park.expires_at > now_ms)
        .ok_or_else(|| UseCaseError::refused(text::PARK_CLOSED))?;
    if park.reserved_for.is_some_and(|owner| owner != user) {
        return Err(UseCaseError::refused(text::RESERVED));
    }
    if visits::entered(&mut tx, user, park.id).await? {
        return Err(UseCaseError::refused(text::ALREADY_ENTERED));
    }
    let id = start(
        &mut tx,
        &config,
        generation,
        user,
        Some(&park),
        0,
        generations,
        now_ms,
        rng,
    )
    .await?;
    visits::count_entry(&mut tx, park.id).await?;
    public_messages::touch(&mut tx, PARK_MESSAGE, park.id, now_ms).await?;
    finish(app, tx, id, Payment::Free, user).await
}

/// Achète une visite hors parc : un Ticket Safari d'abord (il ignore le délai entre deux entrées :
/// ce délai borne ce qu'on peut s'acheter, et un ticket se trouve), des points sinon. Un parc offert
/// qui attend le dresseur se dit au lieu de le faire payer.
pub async fn buy(
    app: &App,
    user: i64,
    generations: &str,
    rng: &mut (impl Rng + Send),
) -> Result<Entered, UseCaseError> {
    let config = app.game_config();
    if !enabled(&config) {
        return Err(UseCaseError::refused(text::DISABLED));
    }
    let safari = &config.pokemon.safari;
    let generation = super::super::generation(app);
    let now_ms = app.clock.now().as_millisecond();
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    if let Some(visit) = ongoing(app, &mut tx, user, now_ms).await? {
        tx.commit().await.map_err(DbError::from)?;
        app.public_messages_changed();
        return Ok(Entered::Resumed(Box::new(visit)));
    }
    if visits::free_park_for(&mut tx, user, now_ms)
        .await?
        .is_some()
    {
        return Err(UseCaseError::refused(text::free_park(safari)));
    }
    let ticket = catalogue::get(&config.pokemon, TICKET);
    let payment = match ticket {
        Some(ticket) if inventory::consume(&mut tx, user, TICKET, 1, "safari", now_ms).await? => {
            Payment::Ticket(ticket.label.to_owned())
        }
        _ => {
            if let Some(refusal) = paid_refusal(&mut tx, &config, user, now_ms).await? {
                return Err(UseCaseError::refused(refusal));
            }
            let price = rules::entry_price(safari);
            let debited = points::move_balance(
                &mut tx,
                user,
                -price,
                Overdraft::Refused,
                Source::Safari,
                now_ms,
            )
            .await?;
            if debited.is_none() {
                let balance = points::balance_in(&mut tx, user).await?;
                return Err(UseCaseError::refused(text::too_expensive(price, balance)));
            }
            Payment::Points(price)
        }
    };
    let cost = match payment {
        Payment::Points(price) => price,
        _ => 0,
    };
    let id = start(
        &mut tx,
        &config,
        generation,
        user,
        None,
        cost,
        generations,
        now_ms,
        rng,
    )
    .await?;
    finish(app, tx, id, payment, user).await
}
