//! Valeurs de référence de la v1 (`cleanName` de `modules/pokemon/pc.js`, textes de `/pk verrou` et
//! `/pk renommer`, `provenanceOf` de la boîte).

use super::*;

#[test]
fn a_nickname_is_cleaned_like_the_site_does() {
    let clean = |input: &str, max| {
        let nickname = clean_nickname(input, max);
        (nickname.value, nickname.cut)
    };
    assert_eq!(clean("Pipou", 12), (Some("Pipou".to_owned()), false));
    assert_eq!(
        clean("  Pi\t\n pou  ", 12),
        (Some("Pi pou".to_owned()), false),
        "blancs et contrôles résumés"
    );
    assert_eq!(
        clean("a\u{0}b\u{feff}c", 12),
        (Some("a b c".to_owned()), false)
    );
    assert_eq!(
        clean("Grosbisou d'amour", 12),
        (Some("Grosbisou d'".to_owned()), true)
    );
    // Des caractères, pas des octets : un accent ou un emoji compte pour un.
    assert_eq!(
        clean("Éléonore🌸", 9),
        (Some("Éléonore🌸".to_owned()), false)
    );
    assert_eq!(clean("   ", 12), (None, false), "vide : plus de surnom");
    assert_eq!(clean("", 12), (None, false));
    assert_eq!(
        clean("abc", 0),
        (Some("a".to_owned()), true),
        "la limite vaut au moins 1"
    );
}

#[test]
fn provenance_is_the_ball_or_else_the_origin() {
    let config = Pokemon::default();
    let poke = &config.capture.balls.poke;
    assert_eq!(
        provenance(&config, Some("poke"), "capture"),
        format!("{} {}", poke.emoji, poke.label)
    );
    let safari = &config.safari.ball;
    assert_eq!(
        provenance(&config, Some("safari"), "safari"),
        format!("{} {}", safari.emoji, safari.label)
    );
    assert_eq!(provenance(&config, None, "oeuf"), "éclos d'un œuf");
    assert_eq!(
        provenance(&config, None, "evolution"),
        "obtenu par évolution"
    );
    assert_eq!(
        provenance(&config, None, "starter"),
        "starter de génération"
    );
    assert_eq!(provenance(&config, None, "migration"), "ball inconnue");
    assert_eq!(provenance(&config, Some("inconnue"), "capture"), "—");
}

#[test]
fn the_arrival_date_is_a_paris_day() {
    // 2026-11-04 23:30 UTC : déjà le 5 à Paris.
    assert_eq!(short_date(1_793_835_000_000), "05/11/2026");
    assert_eq!(short_date(0), "01/01/1970");
}

#[test]
fn lock_and_rename_say_what_v1_said() {
    let name = label(123, "Roucool ♂");
    assert_eq!(
        lock_text(&name, true),
        "🛡️ **#123 Roucool ♂** est verrouillé : il ne sera ni revendu, ni échangé, ni sacrifié. \
         Il peut encore évoluer, après confirmation, et pondre."
    );
    assert_eq!(
        lock_text(&name, false),
        "🔓 **#123 Roucool ♂** est déverrouillé : il peut être revendu, échangé ou sacrifié."
    );
    assert_eq!(
        lock_gone(123),
        "❌ Le Pokémon #123 n'est plus dans ta boîte."
    );
    assert_eq!(rename_refused(123), "❌ Le Pokémon #123 n'est pas à toi.");
    assert_eq!(
        not_in_box(123),
        "❌ Le Pokémon #123 n'est pas dans cette boîte."
    );
    assert_eq!(
        rename_text(&name, Some("Pipou"), None, None),
        "✅ **#123 Roucool ♂** s'appelle désormais **Pipou**."
    );
    assert_eq!(
        rename_text(&name, Some("Grosbisou d'"), Some("Pipou"), Some(12)),
        "✅ **#123 Roucool ♂** s'appelle désormais **Grosbisou d'**. (avant : **Pipou**) ✂️ \
         Rogné à 12 caractères."
    );
    assert_eq!(
        rename_text(&name, None, Some("Pipou"), None),
        "✅ **#123 Roucool ♂** n'a plus de surnom. (avant : **Pipou**)"
    );
}
