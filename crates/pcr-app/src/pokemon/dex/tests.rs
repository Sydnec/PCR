//! Valeurs de référence des tests v1 (`test/dex-filter.test.js`, `test/zarbis.test.js`).

use std::fmt::Write as _;

use pcr_core::pokemon::dex::{ALL, unown_closed};

use super::*;
use crate::testing::TestApp;

const ASH: i64 = 1;
const MISTY: i64 = 2;
/// La 2ᵉ génération est ouverte depuis le 30 octobre.
const NOW: &str = "2026-11-27T12:00:00Z";
const GEN1: &str = "2026-10-01T12:00:00Z";

fn page<'a>(user: i64, filters: &'a str, page: usize, change: Change<'a>) -> Request<'a> {
    Request {
        user,
        filters,
        page,
        change,
    }
}

fn ids(dex: &Dex) -> Vec<u16> {
    dex.entries.iter().map(|entry| entry.species.id).collect()
}

/// Ash : deux Rattata, un Roucool shiny, un Pichu ; Ondine : un Pikachu.
async fn collection(t: &TestApp) {
    t.sql(
        "INSERT INTO pokemon_owned (user_id, species_id, is_shiny, sex, origin, obtained_at) VALUES
           (1, 19, 0, 'M', 'capture', 1), (1, 19, 0, 'F', 'capture', 1), (1, 16, 1, 'M', 'capture', 1),
           (1, 172, 0, 'F', 'oeuf', 1), (2, 25, 0, 'M', 'capture', 1);",
    )
    .await;
}

#[tokio::test]
async fn the_pokedex_counts_the_open_species_and_pages_through_them() {
    let t = TestApp::new("dex-view", NOW).await;
    collection(&t).await;
    let dex = view(&t.app, page(ASH, "", 0, Change::Keep))
        .await
        .expect("dex");
    assert_eq!(
        (dex.total, dex.species, dex.shinies, dex.captures),
        (251, 3, 1, 4)
    );
    assert_eq!((dex.matching, dex.owned_here), (251, 3));
    let size = t.app.game_config().pokemon.pokedex.page_size;
    assert_eq!(dex.entries.len(), usize::try_from(size).expect("size"));
    assert_eq!(dex.page.pages, 251_usize.div_ceil(dex.entries.len()));
    let rattata = dex.entries[18];
    assert_eq!(
        (rattata.species.id, rattata.owned),
        (
            19,
            Owned {
                normal: 2,
                shiny: 0
            }
        )
    );
    assert!(dex.unown, "Zarbi arrive avec la 2ᵉ génération");

    // Une page trop loin revient dans les bornes.
    let far = view(&t.app, page(ASH, "", 99, Change::Keep))
        .await
        .expect("dex");
    assert_eq!(far.page.current, far.page.pages - 1);
    assert_eq!(far.entries.last().map(|entry| entry.species.id), Some(251));
    t.close().await;
}

#[tokio::test]
async fn a_filter_keeps_what_it_says_and_a_change_goes_back_to_the_first_page() {
    let t = TestApp::new("dex-filters", NOW).await;
    collection(&t).await;
    let owned = view(&t.app, page(ASH, "v:owned", 0, Change::Keep))
        .await
        .expect("dex");
    assert_eq!(ids(&owned), [16, 19, 172]);
    assert_eq!((owned.matching, owned.owned_here), (3, 3));
    // La progression du dessus reste celle du Pokédex entier.
    assert_eq!((owned.species, owned.total), (3, 251));

    let toggled = view(&t.app, page(ASH, "", 5, Change::Toggle(Key::View)))
        .await
        .expect("dex");
    assert_eq!(toggled.filters.encode(), "v:owned");
    assert_eq!(toggled.page.current, 0);
    let shiny = view(&t.app, page(ASH, "v:owned", 0, Change::Toggle(Key::Shiny)))
        .await
        .expect("dex");
    assert_eq!(ids(&shiny), [16]);

    let legendary = view(
        &t.app,
        page(ASH, "g:2", 3, Change::Set(Key::Rarity, Some("LEGENDAIRE"))),
    )
    .await
    .expect("dex");
    assert_eq!(legendary.filters.encode(), "r:LEGENDAIRE,g:2");
    assert_eq!(ids(&legendary), [243, 244, 245, 249, 250, 251]);
    assert_eq!(legendary.owned_here, 0);
    let cleared = view(
        &t.app,
        page(
            ASH,
            "r:LEGENDAIRE,g:2",
            0,
            Change::Set(Key::Rarity, Some(ALL)),
        ),
    )
    .await
    .expect("dex");
    assert_eq!(cleared.filters.encode(), "g:2");

    let nothing = view(&t.app, page(MISTY, "v:owned,s:1", 0, Change::Keep))
        .await
        .expect("dex");
    assert!(nothing.entries.is_empty());
    assert_eq!(nothing.page.pages, 1);
    t.close().await;
}

#[tokio::test]
async fn a_closed_generation_leaves_the_pokedex_and_the_leaderboard() {
    let t = TestApp::new("dex-closed", GEN1).await;
    collection(&t).await;
    // Celebi, reçu avant qu'on referme la 2ᵉ génération, reste dans la boîte.
    t.sql(
        "INSERT INTO pokemon_owned (user_id, species_id, is_shiny, sex, origin, obtained_at)
         VALUES (2, 251, 1, NULL, 'capture', 1);",
    )
    .await;
    let dex = view(&t.app, page(ASH, "g:2", 0, Change::Keep))
        .await
        .expect("dex");
    assert_eq!(
        (dex.total, dex.species, dex.shinies, dex.captures),
        (151, 2, 1, 3),
        "Pichu attend la réouverture"
    );
    assert!(
        dex.filters.is_empty(),
        "une génération fermée ne filtre plus"
    );
    assert!(!dex.unown);
    let ranking = leaderboard(&t.app).await.expect("ranking");
    assert_eq!(ranking.total, 151);
    let misty = ranking.rows.iter().find(|row| row.user == MISTY);
    assert_eq!(
        misty.map(|row| (row.species, row.shinies, row.total)),
        Some((1, 0, 1)),
        "Celebi ne compte pas"
    );
    t.close().await;
}

#[tokio::test]
async fn the_leaderboard_ranks_species_then_shinies_then_pokemon() {
    let t = TestApp::new("dex-ranking", NOW).await;
    assert!(leaderboard(&t.app).await.expect("ranking").rows.is_empty());
    // 3 : deux espèces ; 4 : deux espèces dont une shiny ; 5 : deux espèces, trois Pokémon ;
    // 6 : une espèce. Puis onze dresseurs d'un Rattata chacun, dont un seul entre au classement.
    let mut sql = String::from(
        "INSERT INTO pokemon_owned (user_id, species_id, is_shiny, sex, origin, obtained_at) VALUES
           (3, 1, 0, 'M', 'capture', 1), (3, 4, 0, 'M', 'capture', 1),
           (4, 1, 0, 'M', 'capture', 1), (4, 4, 1, 'M', 'capture', 1),
           (5, 1, 0, 'M', 'capture', 1), (5, 4, 0, 'M', 'capture', 1), (5, 4, 0, 'F', 'capture', 1),
           (6, 7, 1, 'M', 'capture', 1)",
    );
    for user in 10..21 {
        let _ = write!(sql, ", ({user}, 19, 0, 'M', 'capture', 1)");
    }
    t.sql(sql).await;
    let ranking = leaderboard(&t.app).await.expect("ranking");
    let order: Vec<(i64, i64, i64, i64)> = ranking
        .rows
        .iter()
        .map(|row| (row.user, row.species, row.shinies, row.total))
        .collect();
    assert_eq!(
        order[..5],
        [
            (4, 2, 1, 2),
            (5, 2, 0, 3),
            (3, 2, 0, 2),
            (6, 1, 1, 1),
            (10, 1, 0, 1)
        ]
    );
    assert_eq!(
        ranking.rows.len(),
        usize::try_from(LEADERBOARD_SIZE).expect("size")
    );
    t.close().await;
}

#[tokio::test]
async fn unown_letters_count_each_letter_and_its_shinies() {
    let t = TestApp::new("dex-letters", NOW).await;
    let unown = species::unown().expect("Zarbi");
    t.sql(format!(
        "INSERT INTO pokemon_owned (user_id, species_id, is_shiny, sex, form, origin, obtained_at) VALUES
           (1, {id}, 0, NULL, 'a', 'capture', 1), (1, {id}, 0, NULL, 'a', 'capture', 1),
           (1, {id}, 1, NULL, 'b', 'capture', 1), (2, {id}, 0, NULL, 'c', 'capture', 1);",
        id = unown.id
    ))
    .await;
    let found = letters(&t.app, ASH).await.expect("letters");
    assert_eq!(found.species.id, unown.id);
    assert_eq!(found.letters.len(), 26);
    let count = |key: &str| {
        found
            .letters
            .iter()
            .find(|letter| letter.form.key == key)
            .map(|letter| (letter.total, letter.shiny))
    };
    assert_eq!(count("a"), Some((2, 0)));
    assert_eq!(count("b"), Some((1, 1)));
    assert_eq!(count("c"), Some((0, 0)), "la lettre d'un autre dresseur");

    let october = t.at(GEN1);
    match letters(&october, ASH).await {
        Err(UseCaseError::Refused(refusal)) => {
            assert_eq!(refusal.text(), unown_closed(Some(unown)));
        }
        other => panic!("expected a refusal, got {other:?}"),
    }
    t.close().await;
}
