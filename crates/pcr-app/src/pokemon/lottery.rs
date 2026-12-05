//! La loterie quotidienne (`/pk loterie` en v1) : un tirage par dresseur et par jour de Paris. La
//! revendication du jour, le tirage, le lot (sous sa limite de détention) et le journal tiennent dans
//! une transaction : une panne rend la journée (la v1 la rendait après coup), et dix clics simultanés
//! n'obtiennent qu'un tirage.

use std::fmt::Write as _;

use jiff::Timestamp;
use pcr_core::pokemon::{
    bag::{self, DISABLED, Overflow},
    lottery as rules,
};
use pcr_db::{
    DbError,
    pokemon::{items as inventory, lottery as draws},
};
use rand::Rng;

use super::items;
use crate::{App, error::UseCaseError};

/// La source d'un lot dans le journal des objets, celle de la v1.
const SOURCE: &str = "loterie";

/// L'issue d'un tirage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Le tirage du jour était déjà joué : c'est la règle, pas une erreur.
    Played,
    Nothing,
    Won(Prize),
}

/// Un lot gagné, prêt à dire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prize {
    pub emoji: String,
    pub label: String,
    pub quantity: u32,
    pub description: Option<String>,
    /// Ce que la limite de détention a changé ou vendu d'office (phrase de la v1).
    pub notice: Option<String>,
}

/// Un tirage, avec l'heure du suivant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawn {
    pub outcome: Outcome,
    pub next_at: Timestamp,
}

impl Outcome {
    /// L'issue en toutes lettres, textes de la v1 : Discord et le site la disent pareil, chacun
    /// ajoute l'heure du prochain tirage à sa façon.
    pub fn text(&self) -> String {
        match self {
            Self::Played => rules::PLAYED.to_owned(),
            Self::Nothing => rules::NOTHING.to_owned(),
            Self::Won(prize) => {
                let mut text = rules::won(&prize.emoji, prize.quantity, &prize.label);
                if let Some(notice) = &prize.notice {
                    let _ = write!(text, " {notice}");
                }
                if let Some(description) = &prize.description {
                    let _ = write!(text, "\n*{description}*");
                }
                text
            }
        }
    }

    /// Le nom de l'issue que le site reçoit.
    pub fn status(&self) -> &'static str {
        match self {
            Self::Played => "played",
            Self::Nothing => "nothing",
            Self::Won(_) => "won",
        }
    }
}

/// Le tirage du jour de `user`. Refusé quand le jeu ou la loterie sont coupés.
pub async fn play(
    app: &App,
    user: i64,
    rng: &mut (impl Rng + ?Sized),
) -> Result<Drawn, UseCaseError> {
    let config = app.game_config();
    let config = &config.pokemon;
    if !config.enabled {
        return Err(UseCaseError::refused(DISABLED));
    }
    if !config.lottery.enabled {
        return Err(UseCaseError::refused(rules::CLOSED));
    }
    let now = app.clock.now();
    let next_at = rules::next_draw(now);
    let now_ms = now.as_millisecond();
    let generation = super::generation(app);
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    if !draws::claim(&mut tx, user, &rules::day(now), now_ms).await? {
        return Ok(Drawn {
            outcome: Outcome::Played,
            next_at,
        });
    }
    // Le sac écarte du lot ce que le dresseur a déjà au complet (les deux cannes).
    let held = inventory::inventory(&mut tx, user).await?;
    let outcome = match rules::draw(config, generation, &held, rng) {
        None => Outcome::Nothing,
        Some(prize) => {
            let granted = items::grant(
                &mut tx,
                config,
                user,
                prize.item.key,
                i64::from(prize.quantity),
                Overflow::Sell,
                SOURCE,
                now_ms,
            )
            .await?
            // Le lot vient du catalogue de cette même config : il y est toujours.
            .unwrap_or_default();
            Outcome::Won(Prize {
                emoji: prize.item.emoji.to_owned(),
                label: prize.item.label.to_owned(),
                quantity: prize.quantity,
                description: prize.item.item.description.clone(),
                notice: bag::overflow_notice(config, &prize.item, &granted),
            })
        }
    };
    draws::record(&mut tx, user, matches!(outcome, Outcome::Won(_)), now_ms).await?;
    tx.commit().await.map_err(DbError::from)?;
    Ok(Drawn { outcome, next_at })
}

/// Le tirage du jour reste-t-il à faire ? La règle de la revendication, lue sans rien écrire : faux
/// quand le jeu ou la loterie sont coupés (le tirage serait refusé).
pub async fn pending(app: &App, user: i64) -> Result<bool, DbError> {
    let config = app.game_config();
    if !config.pokemon.enabled || !config.pokemon.lottery.enabled {
        return Ok(false);
    }
    let mut conn = app.db.reader().acquire().await?;
    let last = draws::last_day(&mut conn, user).await?;
    Ok(last.as_deref() != Some(rules::day(app.clock.now()).as_str()))
}

#[cfg(test)]
mod tests;
