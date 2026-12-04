//! Les phrases et les refus de la v1 (`buildTradeEmbed`, `shortageReason`).

use super::*;
use crate::config::GameConfig;

fn creature(species: u16, pokemon: Option<i64>) -> Creature {
    Creature {
        species,
        pokemon,
        shiny: false,
        sex: None,
        form: None,
        fertile: None,
    }
}

fn trade(offer: Side, request: Side, to: Option<i64>) -> Trade {
    Trade {
        id: 9,
        from: 1,
        to,
        open_offer: to.is_none(),
        offer,
        request,
        status: Status::Pending,
        counter_of: None,
        expires_at: 0,
    }
}

#[test]
fn an_offer_reads_like_v1() {
    let config = GameConfig::default();
    let swap = trade(
        Side::Pokemon(creature(19, Some(12))),
        Side::Pokemon(creature(16, None)),
        Some(2),
    );
    assert!(swap.needs_choice());
    assert_eq!(
        sentence(&config.pokemon, &swap),
        "<@1> propose **#12 Rattata**\ncontre **un Roucool** de <@2>, à son choix."
    );
    let gift = trade(
        Side::Pokemon(creature(19, Some(12))),
        Side::Points(0),
        Some(2),
    );
    assert_eq!(
        sentence(&config.pokemon, &gift),
        "<@1> offre **#12 Rattata** à <@2>."
    );
    let open = trade(Side::Points(3000), Side::Open, None);
    assert_eq!(
        sentence(&config.pokemon, &open),
        format!(
            "<@1> propose **{} points** à qui le veut, contre ce qu'on lui proposera.",
            crate::format::number(3000)
        )
    );
    assert_eq!(
        footer(&open),
        "Ouverte à tous : chacun peut faire sa proposition."
    );
}

#[test]
fn shortages_give_the_numbers() {
    assert_eq!(
        shortage(&Shortage::Points { have: 1, need: 2 }, true),
        "❌ Tu n'as plus assez de points : tu en as 1, il en faut 2."
    );
    assert_eq!(
        shortage(&Shortage::Points { have: 1, need: 2 }, false),
        "❌ L'initiateur n'a plus assez de points : il en a 1, il en faut 2."
    );
}

#[test]
fn statuses_read_back() {
    for status in [
        Status::Pending,
        Status::Accepted,
        Status::Declined,
        Status::Cancelled,
        Status::Failed,
        Status::Expired,
        Status::Countered,
        Status::Settled,
    ] {
        assert_eq!(Status::from_code(status.code()), Some(status));
    }
}

#[test]
fn v1_buttons_stay_readable() {
    assert_eq!(
        Button::parse("poke_trade_accept|42"),
        Some(Button::Accept { trade: 42 })
    );
    for button in [
        Button::Accept { trade: 1 },
        Button::Decline { trade: 1 },
        Button::Cancel { trade: 1 },
        Button::Counter { trade: 1 },
        Button::Pick { trade: 1 },
    ] {
        assert_eq!(Button::parse(&button.encode()), Some(button));
    }
}
