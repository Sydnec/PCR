//! Valeurs de référence de la v1 (`test/eggs.test.js` : describeEgg, facteur de shiny, affichage).

use super::*;

fn named(name: &str) -> &'static Species {
    species::all_data()
        .iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("{name}"))
}

fn side(name: &str, sex: Option<Sex>) -> Parent {
    Parent {
        species: named(name),
        sex,
    }
}

const M: Option<Sex> = Some(Sex::Male);
const F: Option<Sex> = Some(Sex::Female);

#[test]
fn a_male_and_a_female_of_a_family_give_its_baby_in_any_order() {
    let families = families(2);
    let egg = describe(&families, side("Pikachu", M), side("Raichu", F)).expect("egg");
    assert_eq!(egg.baby.name, "Pichu");
    assert!(egg.first_is_father);
    let swapped = describe(&families, side("Pikachu", F), side("Pikachu", M)).expect("egg");
    assert!(!swapped.first_is_father);
}

#[test]
fn ditto_replaces_either_parent_never_both() {
    let families = families(2);
    let with_male = describe(&families, side("Pikachu", M), side("Métamorph", None)).expect("egg");
    assert_eq!(with_male.baby.name, "Pichu");
    assert!(
        with_male.first_is_father,
        "Métamorph prend le rôle de la mère"
    );
    let with_female =
        describe(&families, side("Métamorph", None), side("Pikachu", F)).expect("egg");
    assert!(
        with_female.first_is_father,
        "Métamorph prend le rôle du père"
    );
    assert_eq!(
        describe(&families, side("Métamorph", None), side("Métamorph", None)),
        Err(TWO_DITTOS.to_owned())
    );
}

#[test]
fn refusals_say_why() {
    let families = families(2);
    assert_eq!(
        describe(&families, side("Pikachu", M), side("Pikachu", M)),
        Err(MALE_AND_FEMALE.to_owned())
    );
    let mixed = describe(&families, side("Pikachu", M), side("Rondoudou", F)).expect_err("mixed");
    assert!(
        mixed.contains("ne sont pas de la même famille. Métamorph peut remplacer l'un des deux")
    );
    let none = describe(&families, side("Roucool", M), side("Pikachu", F)).expect_err("none");
    assert!(none.contains("**Roucool** n'a pas de bébé, il ne pond pas. Seules les familles de"));
    assert!(none.contains("Pichu"));
    let baby = describe(&families, side("Pichu", M), side("Pikachu", F)).expect_err("baby");
    assert!(
        baby.contains("**Pichu** n'a pas de bébé"),
        "le bébé ne pond pas"
    );
    assert!(super::families(1).is_empty());
    let first_gen =
        describe(&super::families(1), side("Pikachu", M), side("Pikachu", F)).expect_err("gen 1");
    assert!(first_gen.contains("les œufs arrivent avec la génération 2"));
}

#[test]
fn partners_are_the_other_sex_of_the_family_and_dittos() {
    let families = families(2);
    let pikachu = Some(side("Pikachu", M));
    assert!(breeds_with(&families, named("Raichu"), F, pikachu));
    assert!(breeds_with(&families, named("Métamorph"), None, pikachu));
    assert!(!breeds_with(&families, named("Rondoudou"), F, pikachu));
    assert!(!breeds_with(&families, named("Raichu"), M, pikachu));
    assert!(!breeds_with(&families, named("Roucool"), F, None));
}

#[test]
fn shiny_factor_doubles_per_shiny_parent() {
    let mut config = Pokemon::default();
    for (parents, factor) in [(0, 1.0), (1, 2.0), (2, 4.0)] {
        assert!((shiny_factor(&config, parents) - factor).abs() < f64::EPSILON);
    }
    config.eggs.shiny_parent_multiplier = 3.0;
    assert!((shiny_factor(&config, 2) - 9.0).abs() < f64::EPSILON);
    config.eggs.shiny_parent_multiplier = 0.5;
    assert!((shiny_factor(&config, 2) - 1.0).abs() < f64::EPSILON);
    config.eggs.shiny_parent_multiplier = f64::NAN;
    assert!((shiny_factor(&config, 2) - 1.0).abs() < f64::EPSILON);
    let odds = f64::from(config.spawn.shiny_odds);
    assert!(hatches_shiny(&config, 4.0, 3.9 / odds));
    assert!(!hatches_shiny(&config, 4.0, 4.1 / odds));
}

#[test]
fn the_egg_text_says_baby_parents_deadline_and_odds() {
    let base = EggText {
        baby: "Pichu",
        father: "Pikachu ♂",
        mother: "Raichu ♀",
        hatch_at_ms: 1_000_000,
        messages_left: 50,
        shiny_parents: 0,
        parent_factor: 1.0,
        charm: 1.0,
    };
    let plain = egg(&base);
    assert!(plain.contains("Un œuf de **Pichu**, pondu par **Pikachu ♂** et **Raichu ♀**"));
    assert!(plain.contains("<t:1000:R>, ou dans **50** messages de ta part"));
    assert!(!plain.contains("shiny"));
    assert!(
        egg(&EggText {
            messages_left: 1,
            ..base
        })
        .contains("**1** message de ta part")
    );
    assert!(
        egg(&EggText {
            messages_left: -3,
            ..base
        })
        .contains("**0** message de ta part")
    );
    let one = EggText {
        shiny_parents: 1,
        parent_factor: 2.0,
        ..base
    };
    assert!(egg(&one).contains("Un parent shiny : chances de shiny ×2."));
    let two = EggText {
        shiny_parents: 2,
        parent_factor: 4.0,
        charm: 2.0,
        ..base
    };
    assert!(egg(&two).contains("Ses deux parents sont shiny : chances de shiny ×4."));
    assert!(egg(&two).contains("Ton Charme Chroma : chances de shiny ×2, ×8 en tout."));
    assert!(
        egg(&EggText { charm: 2.0, ..base }).contains("Ton Charme Chroma : chances de shiny ×2.")
    );
    assert_eq!(
        hatched(7, "Pichu ♀", false),
        "### 🐣 Un œuf a éclos !\n<@7> accueille **Pichu ♀** !"
    );
    assert!(hatched(7, "✨ Pichu ♂", true).ends_with("Et il brille… ✨"));
}

#[test]
fn buttons_and_choices_round_trip() {
    for button in [
        Button::View,
        Button::Lay {
            pokemon: 12,
            filter: 25,
            page: 1,
        },
        Button::Partner {
            pokemon: 12,
            filter: 0,
            page: 0,
        },
    ] {
        assert_eq!(Button::parse(&button.encode()), Some(button));
    }
    for choice in [
        Choice {
            species: 26,
            shiny: true,
            sex: F,
        },
        Choice {
            species: 132,
            shiny: false,
            sex: None,
        },
    ] {
        assert_eq!(Choice::parse(&choice.encode()), Some(choice));
    }
    assert_eq!(Choice::parse("26:2:F"), None);
    assert_eq!(Choice::parse("26:1:X"), None);
}
