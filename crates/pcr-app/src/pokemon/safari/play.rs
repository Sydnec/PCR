//! Une action de la visite : Safari Ball, appât ou fuite. Tout tient dans une transaction : la
//! garde (visite à soi, en cours, jeton de l'écran), l'action consommée, l'issue, la capture rangée
//! en boîte (paliers de starter et Charme Chroma compris), le journal, le Pokémon suivant, la fin de
//! la visite et le réveil de son direct. Un double-clic ne joue qu'une fois : le second jeton ne
//! correspond plus à rien.

use jiff::Timestamp;
use pcr_core::{
    clock::paris_date,
    pokemon::{
        display, locked_by_default,
        safari::{self as rules, Action, Outcome, text},
        species::{Sex, Species},
        weights::Draw,
    },
};
use pcr_db::{
    Conn, DbError,
    pokemon::{
        collection::{self, NewOwned},
        safari::{self as visits, Catch, Counted, Event, Session},
    },
    public_messages,
};
use rand::{Rng, RngExt as _};

use super::{LIVE_MESSAGE, Visit, read, species_of};
use crate::{
    App,
    error::UseCaseError,
    outbox::Outbox,
    pokemon::{charms, starter},
    stats::{Counter, DailyColumn, Highlight, HighlightKind, UserColumn},
};

/// Le Pokémon que l'action visait, même quand un autre a déjà été tiré derrière.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub species: &'static Species,
    pub shiny: bool,
    pub sex: Option<Sex>,
    pub form: Option<String>,
}

impl Target {
    pub fn name(&self) -> String {
        display::display_name(self.species, self.shiny, self.sex, self.form.as_deref())
    }
}

/// Ce qu'a donné une action.
#[derive(Debug, Clone, PartialEq)]
pub struct Played {
    pub outcome: Outcome,
    pub target: Target,
    pub visit: Visit,
    /// Les paliers de starter et les Charmes Chroma qu'une capture a fait tomber, à annoncer.
    pub starters: Vec<starter::Reward>,
    pub charms: Vec<u8>,
}

fn refused(text: impl Into<String>) -> UseCaseError {
    UseCaseError::refused(text)
}

/// Joue `action` sur la visite `id`, depuis l'écran dont le jeton est `token`.
pub async fn play(
    app: &App,
    user: i64,
    id: i64,
    token: i64,
    action: Action,
    rng: &mut (impl Rng + Send),
) -> Result<Played, UseCaseError> {
    let config = app.game_config();
    let pokemon = &config.pokemon;
    let generation = super::super::generation(app);
    let now = app.clock.now();
    let now_ms = now.as_millisecond();
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    let session = visits::session(&mut tx, id)
        .await?
        .filter(|session| session.user_id == user)
        .ok_or_else(|| refused(text::NOT_YOURS))?;
    if !session.active || session.expires_at <= now_ms {
        return Err(refused(text::OVER));
    }
    if session.actions_left != token {
        return Err(refused(text::REPLAYED));
    }
    let species = species_of(session.species_id).ok_or_else(|| refused(text::EMPTY_POOL))?;
    let stacks = u32::try_from(session.bait).unwrap_or_default();
    // Refusé avant de consommer : le bouton est déjà fermé au plafond, seul un écran périmé arrive
    // ici, et il ne doit pas coûter une action pour rien.
    if action == Action::Bait && rules::bait_capped(&pokemon.safari, stacks) {
        return Err(refused(text::not_hungry(species.name)));
    }
    let counted = match action {
        Action::Ball => Counted::Ball,
        Action::Bait => Counted::Bait,
        Action::Flee => Counted::Flee,
    };
    if !visits::consume(&mut tx, id, user, token, counted, now_ms).await? {
        return Err(refused(text::REPLAYED));
    }
    let catch_rate = session
        .catch_rate
        .and_then(|rate| u32::try_from(rate).ok())
        .unwrap_or(u32::from(species.catch_rate));
    let rolls = (rng.random(), rng.random());
    let outcome = rules::resolve(pokemon, action, catch_rate, stacks, rolls);
    let target = Target {
        species,
        shiny: session.shiny,
        sex: session.sex.as_deref().and_then(Sex::from_code),
        form: session.form.clone(),
    };
    let (starters, charms) = match outcome {
        Outcome::Bait => {
            visits::add_bait(&mut tx, id).await?;
            (Vec::new(), Vec::new())
        }
        Outcome::Catch => capture(&mut tx, app, &session, species, now_ms, rng).await?,
        _ => (Vec::new(), Vec::new()),
    };
    record(&mut tx, &session, outcome, now_ms).await?;
    if outcome.next_encounter() {
        next(&mut tx, app, &session, generation, rng).await?;
    }
    let after = visits::session(&mut tx, id)
        .await?
        .ok_or_else(|| refused(text::OVER))?;
    if after.actions_left <= 0 {
        visits::finish(&mut tx, id, now_ms).await?;
    }
    public_messages::touch(&mut tx, LIVE_MESSAGE, id, now_ms).await?;
    let after = visits::session(&mut tx, id)
        .await?
        .ok_or_else(|| refused(text::OVER))?;
    let visit = read(app, &mut tx, after).await?;
    tx.commit().await.map_err(DbError::from)?;
    app.public_messages_changed();
    if outcome == Outcome::Catch {
        record_catch(app, now, user, &target).await;
    }
    Ok(Played {
        outcome,
        target,
        visit,
        starters,
        charms,
    })
}

/// La capture : l'individu rejoint la boîte avec sa Safari Ball, puis les paliers de starter (leurs
/// récompenses comptent au Pokédex) et le Charme Chroma qu'il complète.
async fn capture(
    conn: &mut Conn,
    app: &App,
    session: &Session,
    species: &'static Species,
    now_ms: i64,
    rng: &mut (impl Rng + Send),
) -> Result<(Vec<starter::Reward>, Vec<u8>), DbError> {
    let config = app.game_config();
    let generation = super::super::generation(app);
    let pokemon_id = collection::insert(
        conn,
        &NewOwned {
            user: session.user_id,
            species: i64::from(species.id),
            shiny: session.shiny,
            sex: session.sex.as_deref(),
            form: session.form.as_deref(),
            ball: Some("safari"),
            origin: "safari",
            locked: locked_by_default(&config.pokemon, species, session.shiny),
            obtained_at: now_ms,
        },
    )
    .await?;
    visits::record_catch(
        conn,
        session.id,
        &Catch {
            pokemon_id: Some(pokemon_id),
            species_id: i64::from(species.id),
            shiny: session.shiny,
            form: session.form.clone(),
        },
        now_ms,
    )
    .await?;
    let user = session.user_id;
    let starters = starter::check(conn, &config, generation, user, now_ms, rng).await?;
    let charms = charms::check(conn, &config, generation, user, now_ms).await?;
    Ok((starters, charms))
}

/// Une ligne au journal, pour le direct : la rencontre d'avant l'action.
async fn record(
    conn: &mut Conn,
    session: &Session,
    outcome: Outcome,
    now_ms: i64,
) -> Result<(), DbError> {
    let Some(species_id) = session.species_id else {
        return Ok(());
    };
    visits::record_event(
        conn,
        session.id,
        &Event {
            outcome: outcome.key().to_owned(),
            species_id,
            shiny: session.shiny,
            sex: session.sex.clone(),
            form: session.form.clone(),
        },
        now_ms,
    )
    .await
}

/// Le Pokémon suivant, aux chances du visiteur (ses charmes, relus : une capture vient peut-être
/// de lui en donner un) et dans les générations qu'il vise.
async fn next(
    conn: &mut Conn,
    app: &App,
    session: &Session,
    generation: u8,
    rng: &mut (impl Rng + Send),
) -> Result<(), UseCaseError> {
    let config = app.game_config();
    let held = charms::held(conn, &config, session.user_id).await?;
    let targeted = session
        .generations
        .as_deref()
        .and_then(|value| rules::generations(value, generation));
    let draw = Draw::new(&config.pokemon, generation);
    let encounter = rules::roll(&draw, targeted.as_deref(), &held, rng)
        .ok_or_else(|| refused(text::EMPTY_POOL))?;
    visits::next_encounter(
        conn,
        session.id,
        &visits::Encounter {
            species_id: i64::from(encounter.species.id),
            shiny: encounter.shiny,
            catch_rate: i64::from(encounter.species.catch_rate),
            sex: encounter.sex.map(Sex::code),
            form: encounter.form,
        },
    )
    .await?;
    Ok(())
}

/// Une capture du parc dans les statistiques. Pas dans celles de l'espèce : sans apparition derrière
/// elle, elle gonflerait ses captures sans ses apparitions, et leur rapport ne voudrait plus rien
/// dire. Le Pokédex du dresseur, lui, ne fait pas la différence.
async fn record_catch(app: &App, now: Timestamp, user: i64, target: &Target) {
    let add = |counter, delta| app.stats.add(now, counter, delta);
    let column = |column| Counter::PokemonUser { user, column };
    add(column(UserColumn::Catches), 1);
    add(column(UserColumn::SafariCatches), 1);
    add(
        Counter::PokemonDaily {
            day: paris_date(now).to_string(),
            column: DailyColumn::Catches,
        },
        1,
    );
    let name = target.species.name;
    let mut highlights = Vec::new();
    if target.shiny {
        add(column(UserColumn::ShinyCatches), 1);
        highlights.push((
            HighlightKind::Shiny,
            format!("{name} shiny capturé au parc safari"),
        ));
    }
    if target.species.is_legendary() {
        add(column(UserColumn::LegendaryCatches), 1);
        highlights.push((
            HighlightKind::Legendary,
            format!("{name} capturé au parc safari"),
        ));
    }
    for (kind, detail) in highlights {
        let highlight = Highlight {
            kind,
            user: Some(user),
            species: Some(i64::from(target.species.id)),
            is_shiny: target.shiny,
            value: None,
            detail: Some(detail),
            created_at: now.as_millisecond(),
        };
        if let Err(error) = app.stats.highlight(now, &highlight).await {
            tracing::warn!(?error, "recording a safari highlight failed");
        }
    }
    tracing::info!(user, species = name, shiny = target.shiny, "safari catch");
}

/// Les paliers de starter et Charmes Chroma qu'une capture a fait tomber, annoncés après le commit.
pub async fn announce(app: &App, outbox: &dyn Outbox, user: i64, played: &Played) {
    starter::announce(app, outbox, user, &played.starters).await;
    charms::announce(app, outbox, user, &played.charms).await;
}
