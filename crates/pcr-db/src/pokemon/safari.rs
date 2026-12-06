//! Le parc safari : parcs (`parks`), visites, captures et journal des actions. Chaque écriture qui
//! décide est un `UPDATE` gardé : une action consomme `actions_left = jeton` (un double-clic ne joue
//! qu'une fois), le partage revendique `shared_at IS NULL`.

use sqlx::SqliteConnection;

use crate::DbError;

mod parks;

pub use parks::{
    NewPark, Park, claim, close_expired, count_entry, free_park_for, park, pause_spawns,
    resume_spawns,
};

/// Une visite, rencontre en cours comprise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub id: i64,
    pub park_id: Option<i64>,
    pub user_id: i64,
    /// `ACTIVE`, `FINISHED` ou `EXPIRED`.
    pub active: bool,
    pub expired: bool,
    /// Les générations visées (« 1,2 »), `None` pour toutes.
    pub generations: Option<String>,
    pub actions_left: i64,
    pub entry_cost: i64,
    pub started_at: i64,
    pub expires_at: i64,
    /// La fin de la visite (finie ou échue) ; `None` tant qu'elle court ou n'est pas balayée.
    pub ended_at: Option<i64>,
    pub balls_thrown: i64,
    pub baits_used: i64,
    pub flees: i64,
    pub catches: i64,
    pub encounter_no: i64,
    pub species_id: Option<i64>,
    pub shiny: bool,
    pub catch_rate: Option<i64>,
    pub bait: i64,
    pub sex: Option<String>,
    pub form: Option<String>,
    pub shared_at: Option<i64>,
    /// La signature du direct ou du bilan publié (JSON v1 : `displayName`, `avatarURL`).
    pub live_author: Option<String>,
}

macro_rules! session_from {
    ($row:expr) => {{
        let row = $row;
        Session {
            id: row.id,
            park_id: row.park_id,
            user_id: row.user_id,
            active: row.status == "ACTIVE",
            expired: row.status == "EXPIRED",
            generations: row.generations,
            actions_left: row.actions_left,
            entry_cost: row.entry_cost,
            started_at: row.started_at,
            expires_at: row.expires_at,
            ended_at: row.ended_at,
            balls_thrown: row.balls_thrown,
            baits_used: row.baits_used,
            flees: row.flees,
            catches: row.catches,
            encounter_no: row.encounter_no,
            species_id: row.encounter_species_id,
            shiny: row.encounter_is_shiny != 0,
            catch_rate: row.encounter_catch_rate,
            bait: row.encounter_bait,
            sex: row.encounter_sex,
            form: row.encounter_form,
            shared_at: row.shared_at,
            live_author: row.live_author,
        }
    }};
}

pub async fn session(conn: &mut SqliteConnection, id: i64) -> Result<Option<Session>, DbError> {
    let row = sqlx::query!("SELECT * FROM pokemon_safari_sessions WHERE id = ?", id)
        .fetch_optional(conn)
        .await?;
    Ok(row.map(|row| session_from!(row)))
}

/// La visite en cours de `user`, si elle n'a pas expiré.
pub async fn ongoing(
    conn: &mut SqliteConnection,
    user: i64,
    now_ms: i64,
) -> Result<Option<Session>, DbError> {
    let row = sqlx::query!(
        "SELECT * FROM pokemon_safari_sessions
          WHERE user_id = ? AND status = 'ACTIVE' AND expires_at > ?",
        user,
        now_ms
    )
    .fetch_optional(conn)
    .await?;
    Ok(row.map(|row| session_from!(row)))
}

/// Clôt les visites échues (de tous, ou de `user`) : une visite abandonnée reste ACTIVE tant que
/// personne ne la ferme, et occupe l'index unique qui interdit d'en ouvrir une autre. Rend celles
/// que cet appel a closes.
pub async fn expire_stale(
    conn: &mut SqliteConnection,
    user: Option<i64>,
    now_ms: i64,
) -> Result<Vec<i64>, DbError> {
    Ok(sqlx::query_scalar!(
        "UPDATE pokemon_safari_sessions SET status = 'EXPIRED', ended_at = ?1
          WHERE status = 'ACTIVE' AND expires_at <= ?1 AND (?2 IS NULL OR user_id = ?2)
         RETURNING id",
        now_ms,
        user
    )
    .fetch_all(conn)
    .await?)
}

/// `user` a déjà visité ce parc : une visite par dresseur et par parc.
pub async fn entered(conn: &mut SqliteConnection, user: i64, park: i64) -> Result<bool, DbError> {
    Ok(sqlx::query_scalar!(
        "SELECT 1 AS entered FROM pokemon_safari_sessions WHERE user_id = ? AND park_id = ?",
        user,
        park
    )
    .fetch_optional(conn)
    .await?
    .is_some())
}

/// Le début de la dernière entrée achetée par `user`.
pub async fn last_paid(conn: &mut SqliteConnection, user: i64) -> Result<Option<i64>, DbError> {
    Ok(sqlx::query_scalar!(
        "SELECT MAX(started_at) FROM pokemon_safari_sessions WHERE user_id = ? AND entry_cost > 0",
        user
    )
    .fetch_one(conn)
    .await?)
}

/// La rencontre qui arrive devant le visiteur, figée dans la visite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Encounter<'a> {
    pub species_id: i64,
    pub shiny: bool,
    pub catch_rate: i64,
    pub sex: Option<&'a str>,
    pub form: Option<&'a str>,
}

/// Une visite à ouvrir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewSession<'a> {
    pub park_id: Option<i64>,
    pub user_id: i64,
    pub actions: i64,
    pub entry_cost: i64,
    pub started_at: i64,
    pub expires_at: i64,
    pub generations: Option<&'a str>,
    pub encounter: Encounter<'a>,
}

pub async fn insert(conn: &mut SqliteConnection, new: &NewSession<'_>) -> Result<i64, DbError> {
    let encounter = new.encounter;
    let shiny = i64::from(encounter.shiny);
    Ok(sqlx::query_scalar!(
        "INSERT INTO pokemon_safari_sessions
           (park_id, user_id, actions_left, entry_cost, started_at, expires_at, encounter_no,
            encounter_species_id, encounter_is_shiny, encounter_catch_rate, encounter_sex,
            encounter_form, generations)
         VALUES (?, ?, ?, ?, ?, ?, 1, ?, ?, ?, ?, ?, ?)
         RETURNING id",
        new.park_id,
        new.user_id,
        new.actions,
        new.entry_cost,
        new.started_at,
        new.expires_at,
        encounter.species_id,
        shiny,
        encounter.catch_rate,
        encounter.sex,
        encounter.form,
        new.generations
    )
    .fetch_one(conn)
    .await?)
}

/// Le Pokémon suivant : l'appât repart de zéro.
pub async fn next_encounter(
    conn: &mut SqliteConnection,
    id: i64,
    encounter: &Encounter<'_>,
) -> Result<(), DbError> {
    let shiny = i64::from(encounter.shiny);
    sqlx::query!(
        "UPDATE pokemon_safari_sessions
            SET encounter_no = encounter_no + 1, encounter_species_id = ?, encounter_is_shiny = ?,
                encounter_catch_rate = ?, encounter_sex = ?, encounter_form = ?, encounter_bait = 0
          WHERE id = ?",
        encounter.species_id,
        shiny,
        encounter.catch_rate,
        encounter.sex,
        encounter.form,
        id
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Le compteur d'une action, au bilan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Counted {
    Ball,
    Bait,
    Flee,
}

/// Consomme une action : `token` (le `actions_left` de l'écran) est la garde, si bien qu'un seul
/// appelant passe. La garde `user_id` reste indispensable : les `custom_id` se devinent.
pub async fn consume(
    conn: &mut SqliteConnection,
    id: i64,
    user: i64,
    token: i64,
    counted: Counted,
    now_ms: i64,
) -> Result<bool, DbError> {
    let (ball, bait, flee) = match counted {
        Counted::Ball => (1, 0, 0),
        Counted::Bait => (0, 1, 0),
        Counted::Flee => (0, 0, 1),
    };
    let done = sqlx::query!(
        "UPDATE pokemon_safari_sessions
            SET actions_left = actions_left - 1, balls_thrown = balls_thrown + ?,
                baits_used = baits_used + ?, flees = flees + ?
          WHERE id = ? AND user_id = ? AND status = 'ACTIVE' AND actions_left = ? AND expires_at > ?",
        ball,
        bait,
        flee,
        id,
        user,
        token,
        now_ms
    )
    .execute(conn)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Un appât de plus avalé par le Pokémon en face.
pub async fn add_bait(conn: &mut SqliteConnection, id: i64) -> Result<(), DbError> {
    sqlx::query!(
        "UPDATE pokemon_safari_sessions SET encounter_bait = encounter_bait + 1 WHERE id = ?",
        id
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Une capture, au bilan de la visite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Catch {
    /// L'individu de la boîte ; `None` pour une prise v1 d'avant ce lien.
    pub pokemon_id: Option<i64>,
    pub species_id: i64,
    pub shiny: bool,
    pub form: Option<String>,
}

pub async fn record_catch(
    conn: &mut SqliteConnection,
    id: i64,
    catch: &Catch,
    now_ms: i64,
) -> Result<(), DbError> {
    let shiny = i64::from(catch.shiny);
    sqlx::query!(
        "INSERT INTO pokemon_safari_catches (session_id, species_id, is_shiny, form, caught_at, pokemon_id)
         VALUES (?, ?, ?, ?, ?, ?)",
        id,
        catch.species_id,
        shiny,
        catch.form,
        now_ms,
        catch.pokemon_id
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        "UPDATE pokemon_safari_sessions SET catches = catches + 1 WHERE id = ?",
        id
    )
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn catches(conn: &mut SqliteConnection, id: i64) -> Result<Vec<Catch>, DbError> {
    let rows = sqlx::query!(
        "SELECT species_id, is_shiny, form, pokemon_id FROM pokemon_safari_catches
          WHERE session_id = ? ORDER BY id",
        id
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| Catch {
            pokemon_id: row.pokemon_id,
            species_id: row.species_id,
            shiny: row.is_shiny != 0,
            form: row.form,
        })
        .collect())
}

/// Une action au journal : la rencontre qu'elle visait, même quand un autre Pokémon a déjà été tiré
/// derrière.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub outcome: String,
    pub species_id: i64,
    pub shiny: bool,
    pub sex: Option<String>,
    pub form: Option<String>,
}

pub async fn record_event(
    conn: &mut SqliteConnection,
    id: i64,
    event: &Event,
    now_ms: i64,
) -> Result<(), DbError> {
    let shiny = i64::from(event.shiny);
    sqlx::query!(
        "INSERT INTO pokemon_safari_events
           (session_id, outcome, species_id, is_shiny, sex, form, played_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
        id,
        event.outcome,
        event.species_id,
        shiny,
        event.sex,
        event.form,
        now_ms
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Les `limit` dernières actions, la plus récente en tête.
pub async fn recent_events(
    conn: &mut SqliteConnection,
    id: i64,
    limit: i64,
) -> Result<Vec<Event>, DbError> {
    let rows = sqlx::query!(
        "SELECT outcome, species_id, is_shiny, sex, form FROM pokemon_safari_events
          WHERE session_id = ? ORDER BY id DESC LIMIT ?",
        id,
        limit
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| Event {
            outcome: row.outcome,
            species_id: row.species_id,
            shiny: row.is_shiny != 0,
            sex: row.sex,
            form: row.form,
        })
        .collect())
}

/// Clôt une visite dont les actions sont épuisées.
pub async fn finish(conn: &mut SqliteConnection, id: i64, now_ms: i64) -> Result<(), DbError> {
    sqlx::query!(
        "UPDATE pokemon_safari_sessions SET status = 'FINISHED', ended_at = ?
          WHERE id = ? AND status = 'ACTIVE'",
        now_ms,
        id
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Revendique le droit de publier la visite (bilan ou direct), une fois pour toutes : le verrou est
/// en base, deux clics rapprochés n'en publient qu'un. `author` : la signature, figée ici.
/// `reclaim` reprend un partage dont le message a disparu.
pub async fn claim_share(
    conn: &mut SqliteConnection,
    id: i64,
    author: &str,
    reclaim: bool,
    now_ms: i64,
) -> Result<bool, DbError> {
    let done = sqlx::query!(
        "UPDATE pokemon_safari_sessions SET shared_at = ?, live_author = ?
          WHERE id = ? AND (shared_at IS NULL OR ?)",
        now_ms,
        author,
        id,
        reclaim
    )
    .execute(conn)
    .await?;
    Ok(done.rows_affected() == 1)
}
