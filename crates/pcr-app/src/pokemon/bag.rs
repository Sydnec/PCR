//! Le sac d'un dresseur (`/pk inventaire`, Mon aventure › Sac) : les objets qu'il a en poche, dans
//! l'ordre du catalogue, et les balls de la boutique, à part. Une lecture ratée des balls les omet
//! plutôt que d'afficher un zéro qui mentirait.

use pcr_core::pokemon::{bag::DISABLED, items, throw};
use pcr_db::{
    DbError,
    pokemon::{items as inventory, units},
};

use crate::{App, error::UseCaseError};

/// Un objet du sac. `known` : sa fiche du catalogue, `None` pour un objet que le catalogue a retiré.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub key: String,
    pub count: i64,
    pub known: Option<Known>,
}

/// Ce que le catalogue dit d'un objet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Known {
    pub label: String,
    pub emoji: String,
    pub description: Option<String>,
    /// Ce que rapporte un exemplaire revendu ; 0 : il ne se revend pas.
    pub sell_value: u32,
}

/// Une ball de la boutique en poche.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Special {
    pub label: String,
    pub emoji: String,
    pub held: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bag {
    pub items: Vec<Item>,
    /// `None` : leur lecture a échoué.
    pub specials: Option<Vec<Special>>,
}

/// Le sac de `user`. Refusé quand le jeu est coupé, comme `/pk inventaire`.
pub async fn view(app: &App, user: i64) -> Result<Bag, UseCaseError> {
    let config = app.game_config();
    let config = &config.pokemon;
    if !config.enabled {
        return Err(UseCaseError::refused(DISABLED));
    }
    let mut conn = app.db.reader().acquire().await.map_err(DbError::from)?;
    let rows = inventory::inventory(&mut conn, user).await?;
    // L'ordre du catalogue, puis les clés qu'il ne connaît plus, par ordre alphabétique (la base les
    // rend déjà triées).
    let rank = |key: &str| items::all(config).position(|item| item.key == key);
    let mut items: Vec<Item> = rows
        .into_iter()
        .map(|(key, count)| Item {
            known: items::get(config, &key).map(|item| Known {
                label: item.label.to_owned(),
                emoji: item.emoji.to_owned(),
                description: item.item.description.clone(),
                sell_value: item.sell_value(),
            }),
            key,
            count,
        })
        .collect();
    items.sort_by_key(|item| rank(&item.key).unwrap_or(usize::MAX));

    let generation = super::generation(app);
    let specials = match units::counts(&mut conn, user, app.clock.now().as_millisecond()).await {
        Ok(held) => Some(
            throw::open_specials(config, generation)
                .filter_map(|(key, ball)| {
                    let held = held.iter().find(|units| units.ball == key)?.held;
                    (held > 0).then(|| Special {
                        label: ball.label.clone(),
                        emoji: ball.emoji.clone(),
                        held,
                    })
                })
                .collect(),
        ),
        Err(error) => {
            tracing::warn!(?error, "reading shop balls failed");
            None
        }
    };
    Ok(Bag { items, specials })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TestApp;

    #[tokio::test]
    async fn the_bag_follows_the_catalogue_and_lists_shop_balls_apart() {
        let t = TestApp::new("bag", "2026-11-27T12:00:00Z").await;
        assert_eq!(
            view(&t.app, 1).await.expect("bag"),
            Bag {
                items: Vec::new(),
                specials: Some(Vec::new())
            }
        );
        let config = t.app.game_config();
        let mut keys: Vec<&str> = items::all(&config.pokemon).map(|item| item.key).collect();
        keys.truncate(2);
        let [first, second] = keys[..] else {
            panic!("two catalogue items")
        };
        t.sql(format!(
            "INSERT INTO pokemon_inventory (user_id, item_key, count, first_obtained_at, last_obtained_at)
             VALUES (1, 'zzz_retire', 1, 1, 1), (1, '{second}', 3, 1, 1), (1, '{first}', 0, 1, 1),
                    (2, '{first}', 5, 1, 1);
             INSERT INTO pokemon_ball_units (user_id, ball, bought_at) VALUES (1, 'appat', 1), (1, 'appat', 2);",
        ))
        .await;
        let bag = view(&t.app, 1).await.expect("bag");
        let listed: Vec<(&str, i64, bool)> = bag
            .items
            .iter()
            .map(|item| (item.key.as_str(), item.count, item.known.is_some()))
            .collect();
        // L'objet épuisé n'apparaît pas, l'objet retiré du catalogue vient en dernier.
        assert_eq!(listed, [(second, 3, true), ("zzz_retire", 1, false)]);
        let appat = &config.pokemon.capture.special_balls.appat;
        assert_eq!(
            bag.specials,
            Some(vec![Special {
                label: appat.label.clone(),
                emoji: appat.emoji.clone(),
                held: 2
            }])
        );
        // Le jeu coupé, le sac se refuse comme `/pk inventaire`.
        crate::config::set(&t.app, "pokemon.enabled", "false", 1)
            .await
            .expect("config");
        assert!(matches!(
            view(&t.app, 1).await,
            Err(UseCaseError::Refused(refusal)) if refusal.text() == DISABLED
        ));
        t.close().await;
    }
}
