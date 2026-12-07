//! Valeurs de référence de la v1 (`test/evolution.test.js`, describeEvolution et sacrificeFill).

use super::*;
use crate::pokemon::species;

fn named(name: &str) -> &'static Species {
    species::all_data()
        .iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("{name}"))
}

fn id(name: &str) -> u16 {
    named(name).id
}

/// La génération 1 seule : le coût d'Évoli et les objets sont ceux du jeu d'origine.
fn gen1(name: &str, chosen: Option<&str>, helper: Option<&str>) -> Result<Plan, Blocked> {
    plan(
        &Pokemon::default(),
        1,
        named(name),
        chosen.map(id),
        helper,
        false,
    )
}

#[test]
fn a_first_evolution_costs_the_stage_2_fare() {
    let config = Pokemon::default();
    let plan = gen1("Rattata", None, None).expect("plan");
    assert_eq!(plan.target.map(|s| s.name), Some("Rattatac"));
    assert_eq!(plan.points, config.evolution.to_stage_2.points);
    assert_eq!(plan.sacrifices, config.evolution.to_stage_2.duplicates - 1);
    assert_eq!(plan.required, plan.sacrifices + 2);
    assert!(!plan.branching);
    assert!(plan.helper.is_none());
    let second = gen1("Reptincel", None, None).expect("plan");
    assert_eq!(second.target.map(|s| s.name), Some("Dracaufeu"));
    assert_eq!(second.points, config.evolution.to_stage_3.points);
}

#[test]
fn no_evolution_or_end_of_line_refuses() {
    assert!(
        gen1("Dracaufeu", None, None)
            .expect_err("blocked")
            .text
            .contains("Dracaufeu n'a pas d'évolution")
    );
    assert!(
        gen1("Mewtwo", None, None)
            .expect_err("blocked")
            .text
            .contains("n'a pas d'évolution")
    );
    assert!(
        gen1("Mackogneur", None, None)
            .expect_err("blocked")
            .text
            .contains("évoluer")
    );
}

#[test]
fn a_branch_draws_at_the_stage_fare_and_choosing_costs_more() {
    let config = Pokemon::default();
    let random = gen1("Évoli", None, None).expect("plan");
    assert!(random.branching);
    assert!(random.target.is_none());
    let mut names: Vec<&str> = random.targets.iter().map(|s| s.name).collect();
    names.sort_unstable();
    assert_eq!(names, ["Aquali", "Pyroli", "Voltali"]);
    assert_eq!(random.points, config.evolution.to_stage_2.points);
    let chosen = gen1("Évoli", Some("Voltali"), None).expect("plan");
    assert_eq!(chosen.target.map(|s| s.name), Some("Voltali"));
    assert_eq!(chosen.points, config.evolution.branch_choice_points);
    assert!(
        gen1("Évoli", Some("Dracaufeu"), None)
            .expect_err("blocked")
            .text
            .contains("ne peut pas évoluer en cette forme")
    );
    // Choisir sur une lignée sans embranchement ne coûte pas le supplément.
    assert_eq!(
        gen1("Rattata", Some("Rattatac"), None)
            .expect("plan")
            .points,
        config.evolution.to_stage_2.points
    );
}

#[test]
fn helpers_replace_sacrifices_or_give_the_choice() {
    let plain = gen1("Rattata", None, None).expect("plan");
    let candy = gen1("Rattata", None, Some("super_bonbon")).expect("plan");
    assert_eq!(candy.sacrifices, plain.sacrifices - 1);
    assert_eq!(candy.points, plain.points);
    assert_eq!(candy.helper.map(|h| h.quantity), Some(3));
    assert_eq!(candy.required, 2);

    let mut generous = Pokemon::default();
    generous.evolution.to_stage_2.duplicates = 1;
    let never_negative = plan(
        &generous,
        1,
        named("Rattata"),
        None,
        Some("super_bonbon"),
        false,
    )
    .expect("plan");
    assert_eq!((never_negative.sacrifices, never_negative.required), (0, 2));

    let evolyte = gen1("Évoli", Some("Pyroli"), Some("evolyte")).expect("plan");
    assert_eq!(evolyte.target.map(|s| s.name), Some("Pyroli"));
    assert_eq!(evolyte.points, 0);
    assert!(evolyte.helper.is_some_and(|h| h.choose));

    let wrong = gen1("Rattata", None, Some("evolyte"))
        .expect_err("blocked")
        .text;
    assert!(
        wrong.contains("Évolyte") && wrong.contains("ne s'utilise que sur Évoli"),
        "{wrong}"
    );
    assert!(
        gen1("Rattata", None, Some("ball_super"))
            .expect_err("blocked")
            .text
            .contains("ne sert pas aux évolutions")
    );
    assert!(
        gen1("Rattata", None, Some("n_importe_quoi"))
            .expect_err("blocked")
            .text
            .contains("ne sert pas aux évolutions")
    );

    let mut broken = Pokemon::default();
    broken
        .items
        .super_bonbon
        .evolution
        .as_mut()
        .expect("plan")
        .quantity = 0;
    assert!(
        helper(&broken, "super_bonbon", named("Rattata"))
            .expect_err("blocked")
            .contains("mal configuré")
    );
}

#[test]
fn item_only_forms_need_their_item() {
    let config = Pokemon::default();
    let onix = plan(&config, 2, named("Onix"), None, None, false).expect_err("blocked");
    assert!(
        onix.text.contains("n'évolue qu'avec **Catalyseur**"),
        "{}",
        onix.text
    );
    assert_eq!(onix.needs, ["Catalyseur"]);
    let steelix = plan(&config, 2, named("Onix"), None, Some("catalyseur"), false).expect("plan");
    assert_eq!(steelix.target.map(|s| s.name), Some("Steelix"));
    // Ortide sans pierre devient Rafflesia ; Joliflor demande la Pierre Soleil.
    let ortide = plan(&config, 2, named("Ortide"), None, None, false).expect("plan");
    assert_eq!(ortide.target.map(|s| s.name), Some("Rafflesia"));
    let joliflor = plan(
        &config,
        2,
        named("Ortide"),
        Some(id("Joliflor")),
        None,
        false,
    )
    .expect_err("blocked");
    assert!(
        joliflor
            .text
            .contains("Pour cette forme, il faut **Pierre Soleil**"),
        "{}",
        joliflor.text
    );
    // Avant la 2ᵉ génération, la pierre n'a pas de forme à donner.
    assert!(
        plan(
            &config,
            1,
            named("Ortide"),
            None,
            Some("pierre_soleil"),
            false
        )
        .expect_err("blocked")
        .text
        .contains("ne peut pas encore évoluer avec")
    );
}

#[test]
fn helpers_on_offer_are_the_lineage_s_and_the_universal_ones() {
    let config = Pokemon::default();
    let keys = |name: &str| -> Vec<&str> {
        helpers(&config, 1, named(name))
            .iter()
            .map(|i| i.key)
            .collect()
    };
    assert!(keys("Rattata").contains(&"super_bonbon"));
    assert!(!keys("Rattata").contains(&"evolyte"));
    assert!(keys("Évoli").contains(&"evolyte"));
    assert!(keys("Évoli").contains(&"super_bonbon"));
    assert!(
        !keys("Onix").contains(&"catalyseur"),
        "fermé en génération 1"
    );
}

#[test]
fn a_traded_evolution_is_free_but_keeps_one_behind() {
    let config = Pokemon::default();
    let traded = plan(&config, 1, named("Machopeur"), None, None, true).expect("plan");
    assert_eq!(
        (
            traded.points,
            traded.sacrifices,
            traded.required,
            traded.traded
        ),
        (0, 0, 2, true)
    );
    let normal = plan(&config, 1, named("Machopeur"), None, None, false).expect("plan");
    assert!(!normal.traded && normal.points > 0);
    let rattata = plan(&config, 1, named("Rattata"), None, None, true).expect("plan");
    assert!(
        !rattata.traded && rattata.points > 0,
        "seule l'évolution d'échange est gratuite"
    );
}

#[test]
fn sacrifice_fill_takes_copies_then_dittos() {
    let mut config = Pokemon::default();
    assert_eq!(
        fill(&config, 2, 5, 5),
        Fill {
            real: 2,
            missing: 0,
            dittos: 0
        }
    );
    assert_eq!(
        fill(&config, 2, 3, 3),
        Fill {
            real: 1,
            missing: 1,
            dittos: 1
        }
    );
    assert_eq!(
        fill(&config, 1, 4, 0),
        Fill {
            real: 0,
            missing: 1,
            dittos: 1
        }
    );
    config.evolution.dittos_per_copy = 2;
    assert_eq!(
        fill(&config, 2, 3, 3),
        Fill {
            real: 1,
            missing: 1,
            dittos: 2
        }
    );
}

#[test]
fn the_shortage_says_how_many_and_who_is_locked() {
    let plan = gen1("Rattata", None, None).expect("plan");
    let text = |owned| shortage(plan.species.name, plan.required, plan.sacrifices, owned);
    let unlocked = text(Some((2, 2)));
    assert!(unlocked.contains("Il te faut **3** Rattata"), "{unlocked}");
    assert!(unlocked.contains("1 sacrifice non verrouillé"));
    assert!(unlocked.contains("Tu en as **2**."));
    assert!(!unlocked.contains("🛡️"));
    assert!(text(Some((3, 1))).contains("dont **2** verrouillés 🛡️"));
    assert!(text(Some((2, 1))).contains("dont **1** verrouillé 🛡️"));
    assert!(!text(None).contains("Tu en as"));
}

#[test]
fn ditto_fills_only_when_copies_fall_short_and_one_ditto_remains() {
    let config = Pokemon::default();
    let plan = gen1("Rattata", None, None).expect("plan");
    let stock = |total, free| Stock {
        total,
        sacrificeable: free,
        sacrificeable_normal: free,
        ..Stock::default()
    };
    assert!(can_pay(&plan, &stock(3, 2)));
    assert!(!can_pay(&plan, &stock(2, 1)));
    let dittos = Stock {
        dittos: 2,
        ditto_free: 2,
        ..stock(2, 1)
    };
    assert_eq!(
        ditto_fill(&config, &plan, &dittos),
        Some(Fill {
            real: 0,
            missing: 1,
            dittos: 1
        })
    );
    // Un seul Métamorph : il resterait seul, il ne sert pas.
    let alone = Stock {
        dittos: 1,
        ditto_free: 1,
        ..stock(2, 1)
    };
    assert_eq!(ditto_fill(&config, &plan, &alone), None);
    assert_eq!(
        ditto_fill(
            &config,
            &plan,
            &Stock {
                dittos: 2,
                ditto_free: 2,
                ..stock(3, 2)
            }
        ),
        None
    );
}

#[test]
fn a_universal_helper_never_opens_an_item_only_form() {
    let config = Pokemon::default();
    let onix = plan(&config, 2, named("Onix"), None, Some("super_bonbon"), false);
    assert!(
        onix.expect_err("blocked")
            .text
            .contains("n'évolue qu'avec **Catalyseur**")
    );
}

#[test]
fn texts_match_the_v1() {
    assert_eq!(
        evolved(
            12,
            "Rattata ♂",
            "Rattatac ♂",
            "Rattata",
            Spent {
                sacrifices: 1,
                points: 1500,
                ..Spent::default()
            }
        ),
        "✨ Félicitations ! Ton #12 **Rattata ♂** a évolué en **Rattatac ♂** ! (-1 Rattata, -1\u{202f}500 points)"
    );
    assert_eq!(
        too_poor(1500),
        "Solde insuffisant : cette évolution coûte **1\u{202f}500** points."
    );
    assert_eq!(
        missing_item(3, "🍬", "Super Bonbon"),
        "Il te faut **3** 🍬 Super Bonbon pour cette évolution."
    );
    assert!(ditto_shortage(1, "Métamorph", Some((1, 1))).starts_with("Il te faut **2** Métamorph"));
    assert_eq!(
        choose_prompt(3000, 1, None),
        "🎯 Choisis l'évolution (**3\u{202f}000** points, 1 sacrifice) :"
    );
    assert_eq!(
        helper_hint(3, "🍬", "Super Bonbon", 1),
        "3× 🍬 Super Bonbon tiennent lieu d'un sacrifice."
    );
}

#[test]
fn buttons_round_trip() {
    for button in [
        Button::Open {
            pokemon: 12,
            species: 19,
            filter: 0,
            page: 2,
        },
        Button::Cancel {
            pokemon: 12,
            species: 19,
            filter: 0,
            page: 0,
        },
        Button::Run {
            pokemon: 12,
            species: 133,
            filter: 0,
            page: 1,
            target: Target::Choose,
            path: Path::Item("evolyte"),
            confirmed: false,
        },
        Button::Run {
            pokemon: 12,
            species: 133,
            filter: 0,
            page: 1,
            target: Target::Form(135),
            path: Path::Ditto,
            confirmed: true,
        },
        Button::Run {
            pokemon: 12,
            species: 19,
            filter: 0,
            page: 0,
            target: Target::Random,
            path: Path::Plain,
            confirmed: false,
        },
    ] {
        assert_eq!(Button::parse(&button.encode()), Some(button));
    }
    assert_eq!(Button::parse("pk:evo|0|19|0|0"), None);
}

#[test]
fn nincada_becomes_ninjask_and_feebas_evolves_by_sacrifice() {
    let config = Pokemon::default();
    // Munja sort de la mue, il n'est jamais la cible : Ningale n'a plus d'embranchement.
    let nincada = plan(&config, 3, named("Ningale"), None, None, false).expect("plan");
    assert_eq!(nincada.target.map(|s| s.name), Some("Ninjask"));
    assert!(!nincada.branching);
    assert!(plan(&config, 3, named("Ningale"), Some(id("Munja")), None, false).is_err());
    // Barpau : le tarif d'un stade 2, même reçu en échange.
    for traded in [false, true] {
        let feebas = plan(&config, 3, named("Barpau"), None, None, traded).expect("plan");
        assert_eq!(feebas.target.map(|s| s.name), Some("Milobellus"));
        assert!(!feebas.traded);
        assert_eq!(feebas.points, config.evolution.to_stage_2.points);
    }
}
