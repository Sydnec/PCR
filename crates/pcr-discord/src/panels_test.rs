//! Chaque panneau passe la validation de twilight, celle qui refuse l'envoi avant même Discord
//! (« request fields have invalid values ») : rendus sur une base remplie au maximum, pour qu'un
//! bouton de trop, un libellé trop long ou un texte qui déborde casse un test plutôt que le serveur.
//!
//! Les panneaux sont rendus par les mêmes fonctions que le bot, à partir des mêmes lectures ; seul
//! le nom du dresseur (lu sur Discord) est remplacé par le plus long qu'accepte Discord.

use std::{fmt::Write as _, path::PathBuf, sync::Arc};

use pcr_app::{
    App,
    pokemon::{self as cases, dex::Change},
};
use pcr_core::{clock::FixedClock, instance::Instance, pokemon::items};
use pcr_db::Db;
use twilight_model::channel::message::{Component, Embed};

use crate::{pokemon, public_messages};

const INSTANCE: &str = include_str!("../../../deploy/instance.example.toml");
const NOW: &str = "2026-12-05T12:00:00Z";
/// Le joueur qui a tout : toutes les espèces, chromatiques comprises, et tous les objets.
const RICH: i64 = 1;
/// Un pseudo Discord fait 32 caractères au plus.
const NAME_LEN: usize = 32;
/// Le texte d'un message en composants v2, tous blocs confondus.
const TEXT_MAX: usize = 4000;

struct Fixture {
    app: App,
    dir: PathBuf,
}

impl Fixture {
    async fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("pcr-panels-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).expect("temp dir");
        let db = Db::open(&dir.join("pcr.db")).await.expect("open");
        let mut instance = Instance::from_toml(INSTANCE).expect("example instance");
        instance.data_dir.clone_from(&dir);
        let now = NOW.parse().expect("RFC 3339");
        let app = App::new(db, Arc::new(FixedClock(now)), instance);
        let fixture = Self { app, dir };
        fixture.seed().await;
        fixture
    }

    async fn seed(&self) {
        let now = NOW
            .parse::<jiff::Timestamp>()
            .expect("RFC 3339")
            .as_second();
        let config = self.app.game_config();
        let mut sql = format!("INSERT INTO points (user_id, balance) VALUES ({RICH}, 999999999);");
        // Deux exemplaires de chaque espèce, dont un chromatique, avec un surnom au plus long.
        for species in 1..=1025 {
            for shiny in 0..=1 {
                let _ = write!(
                    sql,
                    "INSERT INTO pokemon_owned (user_id, species_id, is_shiny, sex, origin, \
                     obtained_at, nickname) VALUES ({RICH}, {species}, {shiny}, 'F', 'capture', \
                     {now}, '{}');",
                    "W".repeat(12)
                );
            }
        }
        for item in items::all(&config.pokemon) {
            let _ = write!(
                sql,
                "INSERT INTO pokemon_inventory (user_id, item_key, count) VALUES ({RICH}, '{}', \
                 99999);",
                item.key
            );
        }
        // Une apparition par issue : en cours, capturée, enfuie.
        for (id, status) in [(1, "ACTIVE"), (2, "CAUGHT"), (3, "FLED")] {
            let _ = write!(
                sql,
                "INSERT INTO pokemon_spawns (id, species_id, is_shiny, catch_rate, rarity, sex, \
                 status, spawned_at, caught_by, caught_at) VALUES ({id}, 25, 1, 3, 'LEGENDAIRE', \
                 'F', '{status}', {now}, {RICH}, {now});"
            );
        }
        sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
            .execute(self.app.db.writer())
            .await
            .expect("seed");
    }

    async fn close(self) {
        self.app.db.close().await;
        std::fs::remove_dir_all(&self.dir).ok();
    }
}

/// Le texte affiché d'un composant et de ce qu'il contient.
fn text(component: &Component) -> usize {
    match component {
        Component::TextDisplay(display) => display.content.chars().count(),
        Component::Container(container) => container.components.iter().map(text).sum(),
        Component::Section(section) => section.components.iter().map(text).sum(),
        _ => 0,
    }
}

/// Un message en composants v2, tel que le bot l'envoie.
fn assert_v2(name: &str, components: &[Component]) {
    if let Err(error) = twilight_validate::message::components(components, true) {
        panic!("{name} : {error}");
    }
    let total: usize = components.iter().map(text).sum();
    assert!(total <= TEXT_MAX, "{name} : {total} caractères de texte");
}

/// Un message classique : l'embed et les rangées de boutons dessous.
fn assert_classic(name: &str, embed: &Embed, components: &[Component]) {
    if let Err(error) = twilight_validate::message::embeds(std::slice::from_ref(embed)) {
        panic!("{name} : {error}");
    }
    if let Err(error) = twilight_validate::message::components(components, false) {
        panic!("{name} : {error}");
    }
}

#[tokio::test]
async fn every_panel_passes_discord_validation() {
    let fixture = Fixture::new().await;
    let app = &fixture.app;
    let config = app.game_config();
    let name = "W".repeat(NAME_LEN);

    // Les messages publics : le Centre, puis une apparition dans chacun de ses états.
    let center = public_messages::renderer(cases::center::MESSAGE).expect("center renderer");
    let rendered = center(app, 0).await.expect("center").expect("rendered");
    assert_v2("centre", &rendered.components);
    let spawn = public_messages::renderer(cases::spawn::MESSAGE).expect("spawn renderer");
    for id in 1..=3 {
        let rendered = spawn(app, id).await.expect("spawn").expect("rendered");
        // Message classique de la v1 : un embed et ses rangées de boutons.
        let [embed] = rendered.embeds.as_slice() else {
            panic!("apparition {id} : un embed attendu");
        };
        assert_classic(&format!("apparition {id}"), embed, &rendered.components);
    }

    // Les panneaux privés du joueur qui a tout.
    let shop = cases::shop::view(app, RICH).await.expect("shop");
    assert_v2("boutique", &[pokemon::shop::panel(&shop)]);
    let fishing = cases::fishing::view(app, RICH).await.expect("fishing");
    assert_v2("pêche", &[pokemon::fishing::panel(&fishing)]);
    let bag = cases::bag::view(app, RICH).await.expect("bag");
    assert_v2("sac", &[pokemon::bag::panel(&bag, RICH, Some(&name))]);
    let page = cases::pc::view(app, RICH, None, 0).await.expect("pc");
    assert_v2("boîte", &[pokemon::pc::panel(&config, &page, &name, true)]);
    let sheet = cases::sheet::for_species(app, RICH, "Pikachu")
        .await
        .expect("sheet");
    for owner in [
        pokemon::sheet::Owner::Reader,
        pokemon::sheet::Owner::Other(&name),
    ] {
        assert_v2("fiche", &[pokemon::sheet::panel(&config, &sheet, owner)]);
    }
    let summary = cases::adventure::summary(app, RICH).await;
    let adventure = pokemon::adventure::panel(&summary, RICH, None, Some(&name), true, true);
    assert_v2("aventure", &[adventure]);
    let mut quests = cases::quests::view(app, RICH, &mut App::rng())
        .await
        .expect("quests");
    assert_v2("quêtes", &[pokemon::quests::panel(&config, &quests)]);
    quests.late = quests.current.clone();
    assert_v2(
        "quêtes en retard",
        &[pokemon::quests::panel(&config, &quests)],
    );
    let starters = cases::starter::view(app, RICH).await.expect("starter");
    assert_v2("starter", &[pokemon::starter::panel(app, RICH, &starters)]);

    // Le Pokédex reste l'embed de la v1.
    let request = cases::dex::Request {
        user: RICH,
        filters: "",
        page: 0,
        change: Change::Keep,
    };
    let dex = cases::dex::view(app, request).await.expect("dex");
    let (embed, components) = pokemon::dex::panel(&dex, &name);
    assert_classic("pokédex", &embed, &components);

    fixture.close().await;
}
