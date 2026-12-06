//! Le parc safari côté cas d'usage : l'ouverture d'un parc et son tirage horaire (`park`), l'entrée
//! offerte ou payante (`entry`), les actions (`play`), le bilan et le direct publiés (`share`), et la
//! visite telle que les écrans la lisent (ici).
//!
//! Chaque cas d'usage tient dans une transaction de l'écrivain unique : la v1 enchaînait débit,
//! insertion et remboursement en cas de course ; ici tout passe, ou rien. Les messages publics (le
//! parc, le direct) se réécrivent depuis la base après le commit : un direct suit donc la partie sans
//! minuteur en mémoire, et le worker fond une salve de clics en une seule réécriture.

use pcr_core::pokemon::{
    safari as rules,
    species::{self, Sex, Species},
};
use pcr_db::{
    Conn, DbError,
    pokemon::safari::{self as visits},
    public_messages,
};

use super::sheet::{self, Sheet};
use crate::App;

pub mod entry;
mod park;
mod play;
mod share;

pub use entry::{Entered, Offer, Payment, buy, enter_park, offer, resume};
pub use park::{Opened, Opening, open, run, sweep};
pub use pcr_db::pokemon::safari::{Catch, Event, Park, Session};
pub use play::{Played, Target, announce, play};
pub use share::{go_live, share};

/// Le message public d'un parc.
pub const PARK_MESSAGE: &str = "safari_park";
/// Le message public d'une visite : son direct, puis son bilan (ou le bilan seul, partagé à la fin).
pub const LIVE_MESSAGE: &str = "safari_live";

/// La signature d'une visite publiée, figée au partage : le message ne change pas de nom en route.
/// Le JSON est celui de la v1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Author {
    pub name: String,
    pub avatar: Option<String>,
}

impl Author {
    pub(crate) fn to_json(&self) -> String {
        serde_json::json!({ "displayName": self.name, "avatarURL": self.avatar }).to_string()
    }

    fn from_json(json: &str) -> Option<Self> {
        let value: serde_json::Value = serde_json::from_str(json).ok()?;
        Some(Self {
            name: value.get("displayName")?.as_str()?.to_owned(),
            avatar: value
                .get("avatarURL")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned),
        })
    }
}

/// Le Pokémon en face du visiteur.
#[derive(Debug, Clone, PartialEq)]
pub struct Encounter {
    pub species: &'static Species,
    pub shiny: bool,
    pub sex: Option<Sex>,
    pub form: Option<String>,
    pub catch_rate: u32,
    pub bait: u32,
    /// Ce que le visiteur a de sa lignée ; ses lectures ratées en omettent des parties.
    pub sheet: Sheet,
}

/// Une visite telle que les écrans la montrent.
#[derive(Debug, Clone, PartialEq)]
pub struct Visit {
    pub session: Session,
    /// La rencontre en cours ; `None` une fois la visite finie (son bilan s'affiche alors).
    pub encounter: Option<Encounter>,
    pub catches: Vec<Catch>,
    /// Le salon où la visite est publiée (direct ou bilan), tant que son message existe.
    pub published_in: Option<i64>,
    /// La visite peut encore se publier : jamais publiée, ou son message a disparu.
    pub shareable: bool,
}

impl Visit {
    /// Plus une action à jouer : statut changé, actions épuisées ou grilles fermées.
    pub fn finished(&self, now_ms: i64) -> bool {
        rules::finished(self.session.active, self.session.actions_left)
            || self.session.expires_at <= now_ms
    }
}

/// Le Pokémon d'une rencontre, lu dans les données : `None` si elles ne le connaissent plus.
fn species_of(id: Option<i64>) -> Option<&'static Species> {
    id.and_then(|id| u16::try_from(id).ok())
        .and_then(species::get)
}

/// Lit ce que les écrans montrent d'une visite.
pub(crate) async fn read(app: &App, conn: &mut Conn, session: Session) -> Result<Visit, DbError> {
    let now_ms = app.clock.now().as_millisecond();
    let finished =
        rules::finished(session.active, session.actions_left) || session.expires_at <= now_ms;
    let encounter = match species_of(session.species_id).filter(|_| !finished) {
        Some(species) => {
            let catch_rate = session
                .catch_rate
                .and_then(|rate| u32::try_from(rate).ok())
                .unwrap_or(u32::from(species.catch_rate));
            let sheet = sheet::read(
                app,
                conn,
                session.user_id,
                species,
                session.shiny,
                catch_rate,
                session.form.clone(),
            )
            .await;
            Some(Encounter {
                species,
                shiny: session.shiny,
                sex: session.sex.as_deref().and_then(Sex::from_code),
                form: session.form.clone(),
                catch_rate,
                bait: u32::try_from(session.bait).unwrap_or_default(),
                sheet,
            })
        }
        None => None,
    };
    let catches = visits::catches(conn, session.id).await?;
    let vanished = public_messages::vanished(conn, LIVE_MESSAGE, session.id).await?;
    let published_in = if vanished {
        None
    } else {
        public_messages::channel(conn, LIVE_MESSAGE, session.id).await?
    };
    Ok(Visit {
        shareable: session.shared_at.is_none() || vanished,
        session,
        encounter,
        catches,
        published_in,
    })
}

/// La visite `id`, pour qui la consulte.
pub async fn visit(app: &App, id: i64) -> Result<Option<Visit>, DbError> {
    let mut conn = app.db.reader().acquire().await?;
    match visits::session(&mut conn, id).await? {
        Some(session) => Ok(Some(read(app, &mut conn, session).await?)),
        None => Ok(None),
    }
}

/// Une visite publiée, telle que le salon la voit : sa signature et ses dernières actions.
#[derive(Debug, Clone, PartialEq)]
pub struct Published {
    pub visit: Visit,
    pub author: Option<Author>,
    pub events: Vec<Event>,
}

/// La visite publiée `id`, pour son message public.
pub async fn published(app: &App, id: i64) -> Result<Option<Published>, DbError> {
    let limit = i64::from(app.game_config().pokemon.safari.live_recent_actions);
    let mut conn = app.db.reader().acquire().await?;
    let Some(session) = visits::session(&mut conn, id).await? else {
        return Ok(None);
    };
    let author = session.live_author.as_deref().and_then(Author::from_json);
    let events = visits::recent_events(&mut conn, id, limit).await?;
    let visit = read(app, &mut conn, session).await?;
    Ok(Some(Published {
        visit,
        author,
        events,
    }))
}

/// Le parc `id`, pour son message public.
pub async fn park(app: &App, id: i64) -> Result<Option<Park>, DbError> {
    let mut conn = app.db.reader().acquire().await?;
    visits::park(&mut conn, id).await
}

/// Clôt les visites échues de `user` (ou de tous) et réveille leur direct, qui devient leur bilan.
pub(crate) async fn expire(
    conn: &mut Conn,
    user: Option<i64>,
    now_ms: i64,
) -> Result<bool, DbError> {
    let expired = visits::expire_stale(conn, user, now_ms).await?;
    for id in &expired {
        public_messages::touch(conn, LIVE_MESSAGE, *id, now_ms).await?;
    }
    Ok(!expired.is_empty())
}

#[cfg(test)]
mod tests;
