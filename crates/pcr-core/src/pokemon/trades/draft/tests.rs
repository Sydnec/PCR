//! Les côtés du brouillon (`trade-draft.test.js`, `parseChoice` en v1) : écriture en base, montants
//! tapés, contre-offre inversée, offres sans objet, boutons.

use super::*;
use crate::pokemon::trades::{Creature, Status};

#[test]
fn a_side_reads_the_v1_json_and_writes_it_back() {
    let v1 = r##"{"kind":"pk","id":"16","individual":"#12"}"##;
    let choice = Choice::from_json(v1).expect("v1 side");
    assert_eq!(
        choice,
        Choice::Pokemon {
            species: 16,
            individual: Some(12)
        }
    );
    for choice in [
        choice,
        Choice::Pokemon {
            species: 19,
            individual: None,
        },
        Choice::Points(0),
        Choice::Points(3000),
        Choice::Item {
            key: "ball_master".to_owned(),
            quantity: 1,
        },
        Choice::Open,
    ] {
        assert_eq!(Choice::from_json(&choice.to_json()), Some(choice));
    }
    assert_eq!(Choice::from_json("null"), None);
    assert_eq!(Choice::from_json(r#"{"kind":"?"}"#), None);
}

#[test]
fn a_typed_amount_reads_like_v1() {
    for (text, amount) in [
        ("3000", Some(3000)),
        ("3 000", Some(3000)),
        ("3000 points", Some(3000)),
        ("12pts", Some(12)),
        ("Rien", Some(0)),
        ("0", Some(0)),
        ("abc", None),
        ("-5", None),
        ("3 bonbons", None),
        ("", None),
    ] {
        assert_eq!(parse_amount(text), amount, "{text}");
    }
}

#[test]
fn a_counter_offer_starts_from_the_reversed_sides() {
    let creature = Creature {
        species: 16,
        pokemon: Some(4),
        shiny: false,
        sex: None,
        form: None,
        fertile: Some(true),
    };
    let mut trade = Trade {
        id: 1,
        from: 1,
        to: Some(2),
        open_offer: false,
        offer: Side::Pokemon(creature),
        request: Side::Points(50),
        status: Status::Pending,
        counter_of: None,
        expires_at: 0,
    };
    let reversed = (
        Some(Choice::Points(50)),
        Choice::Pokemon {
            species: 16,
            individual: Some(4),
        },
    );
    assert_eq!(counter_sides(&trade), reversed);
    trade.request = Side::Open;
    assert_eq!(counter_sides(&trade).0, None);
}

#[test]
fn an_offer_without_anything_to_trade_is_refused() {
    assert_eq!(
        empty_problem(&Side::Points(0), &Side::Open),
        Some(EMPTY_OPEN)
    );
    assert_eq!(
        empty_problem(&Side::Points(0), &Side::Points(0)),
        Some(EMPTY_ZERO)
    );
    assert_eq!(empty_problem(&Side::Points(1), &Side::Open), None);
}

#[test]
fn draft_buttons_round_trip() {
    for button in [
        Button::Side {
            draft: 3,
            which: Which::Get,
        },
        Button::Back { draft: 3 },
        Button::Go { draft: 3 },
        Button::Cancel { draft: 3 },
        Button::Kind {
            draft: 3,
            which: Which::Give,
        },
        Button::Pick {
            draft: 3,
            which: Which::Give,
            kind: Kind::Item,
            quantity: 2,
        },
        Button::Individual { draft: 3 },
        Button::Target { draft: 3 },
        Button::PointsForm {
            draft: 3,
            which: Which::Get,
        },
        Button::FindForm {
            draft: 3,
            which: Which::Get,
            kind: Kind::Pokemon,
        },
        Button::FromPokemon { pokemon: 8 },
    ] {
        assert_eq!(Button::parse(&button.encode()), Some(button));
    }
}
