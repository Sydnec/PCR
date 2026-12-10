//! La boutique des balls spéciales (`/pk boutique` en v1) : ce qu'elle montre à un dresseur, et
//! l'achat. Le plafond en poche, le quota du jour, le débit, la livraison et le journal tiennent dans
//! une transaction : tout ou rien (la v1 livrait ball par ball et remboursait ce qui ne passait plus),
//! et deux achats simultanés ne dépassent ni le plafond ni le quota.

use jiff::Timestamp;
use pcr_core::pokemon::{lottery, shop as rules, throw};
use pcr_db::{
    DbError,
    points::{self, Overdraft, Source},
    pokemon::{shop, units},
    stats::{Counter, UserColumn},
};

use crate::{App, error::UseCaseError};

/// Une ball en vente, et ce que le dresseur en a.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ball {
    pub key: &'static str,
    pub label: String,
    pub emoji: String,
    /// Le nom de son image (`items::image_url`).
    pub sprite: String,
    pub price: u32,
    pub effect: String,
    pub held: i64,
    pub bought_today: i64,
}

/// Ce que montre la boutique : le solde, le plafond, le quota du jour et quand il repart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    pub balance: i64,
    pub limit: u32,
    pub daily_limit: u32,
    pub resets_at: Timestamp,
    pub balls: Vec<Ball>,
}

/// Les balls de la génération ouverte, pour `user`. Une seule lecture pour Discord et le site.
pub async fn view(app: &App, user: i64) -> Result<View, DbError> {
    let config = app.game_config();
    let config = &config.pokemon;
    let now = app.clock.now();
    let mut conn = app.db.reader().acquire().await?;
    let balance = points::balance_in(&mut conn, user).await?;
    let held = units::counts(&mut conn, user, now.as_millisecond()).await?;
    let daily = shop::daily(&mut conn, user, &lottery::day(now)).await?;
    let specials = &config.capture.special_balls;
    let generation = super::generation(app);
    Ok(View {
        balance,
        limit: specials.max_held,
        daily_limit: specials.daily_limit,
        resets_at: lottery::next_draw(now),
        balls: throw::open_specials(config, generation)
            .map(|(key, ball)| Ball {
                key,
                label: ball.label.clone(),
                emoji: ball.emoji.clone(),
                sprite: ball.sprite.clone(),
                price: ball.price,
                effect: rules::effect(config, ball, generation),
                held: held
                    .iter()
                    .find(|units| units.ball == key)
                    .map_or(0, |units| units.held),
                bought_today: daily
                    .iter()
                    .find(|(ball, _)| ball == key)
                    .map_or(0, |(_, bought)| *bought),
            })
            .collect(),
    })
}

/// Un achat conclu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bought {
    pub emoji: String,
    pub label: String,
    pub quantity: i64,
    pub cost: i64,
}

/// Achète `quantity` balls `key` pour `user`.
pub async fn buy(app: &App, user: i64, key: &str, quantity: i64) -> Result<Bought, UseCaseError> {
    let config = app.game_config();
    let config = &config.pokemon;
    let (key, ball) = throw::open_specials(config, super::generation(app))
        .find(|(ball, _)| *ball == key)
        .ok_or_else(|| UseCaseError::refused(rules::NOT_FOR_SALE))?;
    if quantity < 1 {
        return Err(UseCaseError::refused(rules::BAD_QUANTITY));
    }
    let specials = &config.capture.special_balls;
    let cost = i64::from(ball.price).saturating_mul(quantity);
    let now = app.clock.now();
    let now_ms = now.as_millisecond();
    let day = lottery::day(now);

    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    let held = units::counts(&mut tx, user, now_ms)
        .await?
        .into_iter()
        .find(|units| units.ball == key)
        .map_or(0, |units| units.held);
    if held.saturating_add(quantity) > i64::from(specials.max_held) {
        return Err(UseCaseError::refused(rules::pocket_full(
            held,
            specials.max_held,
            quantity,
        )));
    }
    let daily_limit = i64::from(specials.daily_limit);
    if !shop::claim_daily(&mut tx, user, key, &day, quantity, daily_limit).await? {
        let bought = shop::daily(&mut tx, user, &day)
            .await?
            .into_iter()
            .find(|(ball, _)| ball == key)
            .map_or(0, |(_, bought)| bought);
        return Err(UseCaseError::refused(rules::daily_full(
            bought,
            specials.daily_limit,
            quantity,
        )));
    }
    if points::move_balance(
        &mut tx,
        user,
        -cost,
        Overdraft::Refused,
        Source::Shop,
        now_ms,
    )
    .await?
    .is_none()
    {
        let balance = points::balance_in(&mut tx, user).await?;
        return Err(UseCaseError::refused(rules::too_expensive(cost, balance)));
    }
    shop::deliver(&mut tx, user, key, quantity, now_ms).await?;
    shop::record(&mut tx, user, key, quantity, cost, now_ms).await?;
    tx.commit().await.map_err(DbError::from)?;
    // Les points dépensés en boutique comptent dans ceux du dresseur, comme ceux d'un lancer.
    app.stats.add(
        now,
        Counter::PokemonUser {
            user,
            column: UserColumn::PointsSpent,
        },
        cost,
    );
    Ok(Bought {
        emoji: ball.emoji.clone(),
        label: ball.label.clone(),
        quantity,
        cost,
    })
}

#[cfg(test)]
mod tests;
