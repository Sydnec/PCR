//! L'inflation : à l'ouverture d'une génération, des prix en points renchérissent
//! (`pokemon.inflation`). Les gains (messages, reventes, surplus d'objets) ne bougent pas : c'est
//! tout l'effet recherché.
//!
//! Elle s'applique à la configuration entière plutôt qu'à chaque achat : ce qui s'affiche et ce qui
//! se débite lisent le même prix, sans qu'aucun écran ait à y penser.

use std::collections::BTreeMap;

use crate::config::Pokemon;

/// La configuration aux prix de `generation`.
pub fn apply(config: &Pokemon, generation: u8) -> Pokemon {
    let mut inflated = config.clone();
    let inflation = &config.inflation;
    if let Some(rate) = rate(&inflation.rates, generation) {
        for price in prices_mut(&mut inflated) {
            *price = raise(*price, rate, inflation.round_to);
        }
    }
    if let Some(rate) = rate(&inflation.safari_rates, generation) {
        let entry = &mut inflated.safari.entry_price;
        *entry = raise(*entry, rate, inflation.round_to);
    }
    inflated
}

/// Le taux de la plus haute génération ouverte qui en porte un : chaque taux part des prix réglés,
/// ils ne se cumulent pas.
fn rate(rates: &BTreeMap<u8, f64>, generation: u8) -> Option<f64> {
    rates
        .range(..=generation)
        .next_back()
        .map(|(_, rate)| *rate)
        .filter(|rate| *rate > 0.0)
}

/// `price` renchéri, arrondi au multiple de `round_to` le plus proche ; jamais sous le prix de
/// départ, que l'arrondi d'un petit prix pourrait faire baisser.
fn raise(price: u32, rate: f64, round_to: u32) -> u32 {
    let step = f64::from(round_to.max(1));
    let raised = (f64::from(price) * (1.0 + rate) / step).round() * step;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // borné au type
    let raised = raised.min(f64::from(u32::MAX)) as u32;
    raised.max(price)
}

/// Les prix qui suivent `inflation.rates` : balls et cannes. Restent dehors, par choix, la Master
/// Ball (son prix monte déjà à chaque achat, `priceGrowth`) et les évolutions (déjà chères) ; le
/// parc safari a son propre taux.
fn prices_mut(config: &mut Pokemon) -> Vec<&mut u32> {
    let balls = &mut config.capture.balls;
    let special = &mut config.capture.special_balls;
    let items = &mut config.items;
    let mut prices = vec![
        &mut balls.poke.price,
        &mut balls.super_.price,
        &mut balls.hyper.price,
        &mut special.appat.price,
        &mut special.catalyseur.price,
    ];
    prices.extend(
        [
            &mut items.canne,
            &mut items.super_canne,
            &mut items.mega_canne,
        ]
        .into_iter()
        .filter_map(|item| item.rod.as_mut().map(|rod| &mut rod.price)),
    );
    prices
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_third_generation_raises_its_prices_and_nothing_else() {
        let base = Pokemon::default();
        assert_eq!(apply(&base, 2), base, "rien ne bouge avant la 3ᵉ");

        let mut inflated = apply(&base, 3);
        let prices: Vec<u32> = prices_mut(&mut inflated).into_iter().map(|p| *p).collect();
        assert_eq!(prices, [110, 220, 440, 250, 330, 110, 110, 110]);
        assert_eq!(inflated.safari.entry_price, 6000);

        // Ces prix remis à ceux de départ, tout le reste (Master Ball, évolutions, reventes) est
        // identique.
        let mut original = base.clone();
        for (price, before) in prices_mut(&mut inflated)
            .into_iter()
            .zip(prices_mut(&mut original))
        {
            *price = *before;
        }
        inflated.safari.entry_price = base.safari.entry_price;
        assert_eq!(inflated, base);
    }

    #[test]
    fn a_raise_is_rounded_but_never_lowers_a_price() {
        assert_eq!(raise(230, 0.1, 10), 250);
        assert_eq!(raise(230, 0.1, 1), 253);
        assert_eq!(raise(4, 0.1, 10), 4);
        assert_eq!(raise(0, 0.1, 10), 0);
        assert_eq!(raise(u32::MAX, 1.0, 10), u32::MAX);
    }

    #[test]
    fn a_zero_rate_turns_it_off() {
        let mut config = Pokemon::default();
        config.inflation.rates.insert(3, 0.0);
        config.inflation.safari_rates.insert(3, 0.0);
        assert_eq!(apply(&config, 3), config);
    }
}
