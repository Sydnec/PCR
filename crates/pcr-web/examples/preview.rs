//! Aperçu local du site : le vrai routeur sur une base jetable garnie d'une collection d'exemple,
//! Discord remplacé par un faux. Sert à regarder le front sans bot ni compte Discord :
//! `cargo run -p pcr-web --example preview`, puis ouvrir l'adresse affichée (elle pose le cookie).
//!
//! Le jour est figé après l'ouverture de la 3ᵉ génération, pour que ses espèces s'affichent.

use std::{net::SocketAddr, sync::Arc};

use axum::{
    Router,
    extract::State,
    http::header,
    response::{IntoResponse, Redirect},
    routing::get,
};
use pcr_app::{App, members::Card};
use pcr_core::{clock::FixedClock, instance::Instance};
use pcr_web::{
    Site,
    discord::{Discord, DiscordFuture, Identity},
    session,
};

const INSTANCE: &str = include_str!("../../../deploy/instance.example.toml");
const NOW: &str = "2027-01-05T18:00:00Z";
const ROLE: i64 = 555_555_555_555_555_555;
const ME: i64 = 111_111_111_111_111_111;
/// L'admin de l'instance d'exemple : le second dresseur, celui des échanges.
const FRIEND: i64 = 333_333_333_333_333_333;
const LISTEN: &str = "127.0.0.1:8080";

#[derive(Debug)]
struct FakeDiscord;

impl Discord for FakeDiscord {
    fn member_roles(&self, _user: i64) -> DiscordFuture<'_, Option<Vec<i64>>> {
        Box::pin(async { Ok(Some(vec![ROLE])) })
    }

    fn identify<'a>(&'a self, _code: &'a str) -> DiscordFuture<'a, Identity> {
        Box::pin(async { Err("preview".to_owned()) })
    }

    fn cards(&self) -> DiscordFuture<'_, Vec<Card>> {
        Box::pin(async {
            Ok(vec![
                card(ME, "Sacha"),
                card(FRIEND, "Ondine"),
                card(222_222_222_222_222_222, "Pierre"),
            ])
        })
    }
}

fn card(id: i64, name: &str) -> Card {
    Card {
        id,
        name: name.to_owned(),
        avatar: format!("https://cdn.discordapp.com/embed/avatars/{}.png", id % 6),
    }
}

/// La collection d'exemple : des espèces des trois générations, quelques shiny et verrouillés.
const SEED: &str = "
INSERT INTO points (user_id, balance) VALUES (111111111111111111, 18450), (333333333333333333, 9200);
INSERT INTO pokemon_inventory (user_id, item_key, count) VALUES
  (111111111111111111, 'ball_poke', 12), (111111111111111111, 'ball_great', 4),
  (111111111111111111, 'pepite', 3), (111111111111111111, 'super_bonbon', 2);
";

/// Espèces données au dresseur, dans l'ordre de leurs cases.
const MINE: &[i64] = &[
    1, 4, 7, 16, 16, 19, 25, 25, 35, 39, 41, 52, 54, 60, 63, 66, 74, 81, 92, 129, 133, 133, 143,
    147, 152, 155, 158, 161, 172, 175, 179, 194, 196, 197, 246, 252, 255, 258, 261, 263, 270, 273,
    280, 280, 300, 304, 318, 333, 339, 349, 359, 371, 374, 132, 132, 132,
];

async fn seed(app: &App) {
    let mut conn = app.db.writer().acquire().await.expect("conn");
    for statement in SEED.split(';').filter(|s| !s.trim().is_empty()) {
        sqlx::query(statement)
            .execute(&mut *conn)
            .await
            .expect(statement);
    }
    for (pos, species) in MINE.iter().enumerate() {
        let id = i64::try_from(pos).expect("small") + 1;
        let sex = if id % 2 == 0 { "M" } else { "F" };
        sqlx::query(
            "INSERT INTO pokemon_owned (id, user_id, species_id, is_shiny, sex, origin, locked,
             obtained_at, pc_pos) VALUES (?, ?, ?, ?, ?, 'capture', ?, ?, ?)",
        )
        .bind(id)
        .bind(ME)
        .bind(species)
        .bind(i64::from(id % 11 == 0))
        .bind(sex)
        .bind(i64::from(id % 7 == 0))
        .bind(id * 1000)
        .bind(id - 1)
        .execute(&mut *conn)
        .await
        .expect("mine");
    }
    for (offset, species) in [25_i64, 133, 252, 280, 371].iter().enumerate() {
        let id = 1000 + i64::try_from(offset).expect("small");
        sqlx::query(
            "INSERT INTO pokemon_owned (id, user_id, species_id, sex, origin, obtained_at, pc_pos)
             VALUES (?, ?, ?, 'F', 'capture', ?, ?)",
        )
        .bind(id)
        .bind(FRIEND)
        .bind(species)
        .bind(id)
        .bind(id - 1000)
        .execute(&mut *conn)
        .await
        .expect("friend");
    }
}

/// Un Pikachu femelle dans le salon, pour que la Capture ait quelque chose à montrer.
async fn spawn(app: &App) {
    use pcr_db::pokemon::spawn::{NewSpawn, insert};
    let mut conn = app.db.writer().acquire().await.expect("conn");
    let spawned_at = app.clock.now_ms();
    insert(
        &mut conn,
        &NewSpawn {
            species_id: 282,
            is_shiny: false,
            charm_shiny: false,
            catch_rate: 45,
            rarity: "RARE",
            held_item: None,
            sex: Some("F"),
            form: None,
            spawned_at,
            flees_at: spawned_at + 3_600_000,
            announcement: None,
            pings_role: false,
        },
    )
    .await
    .expect("spawn");
}

/// Trois offres en cours : une reçue (Pikachu contre des points), une ouverte à tous (Évoli, à son
/// choix), une envoyée (Carapuce contre un Tarsal).
const TRADES: [&str; 3] = [
    "INSERT INTO pokemon_trades (from_user_id, to_user_id, open_offer, offer_pokemon_id,
     offer_species_id, request_points, created_at, expires_at)
     VALUES (333333333333333333, 111111111111111111, 0, 1000, 25, 2500, ?1, ?2)",
    "INSERT INTO pokemon_trades (from_user_id, to_user_id, open_offer, offer_pokemon_id,
     offer_species_id, request_open, created_at, expires_at)
     VALUES (333333333333333333, NULL, 1, 1001, 133, 1, ?1, ?2)",
    "INSERT INTO pokemon_trades (from_user_id, to_user_id, open_offer, offer_pokemon_id,
     offer_species_id, request_species_id, created_at, expires_at)
     VALUES (111111111111111111, 333333333333333333, 0, 3, 7, 280, ?1, ?2)",
];

async fn trades(app: &App) {
    let now = app.clock.now_ms();
    let mut conn = app.db.writer().acquire().await.expect("conn");
    for statement in TRADES {
        sqlx::query(statement)
            .bind(now)
            .bind(now + 20 * 3_600_000)
            .execute(&mut *conn)
            .await
            .expect("trade");
    }
}

async fn enter(State(cookie): State<String>) -> impl IntoResponse {
    ([(header::SET_COOKIE, cookie)], Redirect::to("/capture"))
}

#[tokio::main]
async fn main() {
    let dir = std::env::temp_dir().join("pcr-preview");
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).expect("temp dir");
    let db = pcr_db::Db::open(&dir.join("pcr.db")).await.expect("open");
    let mut instance = Instance::from_toml(INSTANCE).expect("example instance");
    instance.data_dir.clone_from(&dir);
    instance.web.public_url = format!("http://{LISTEN}");
    instance.web.listen = LISTEN.parse::<SocketAddr>().expect("address");
    let clock = FixedClock(NOW.parse().expect("timestamp"));
    let app = App::new(db, Arc::new(clock), instance);
    seed(&app).await;
    spawn(&app).await;
    trades(&app).await;

    let token = session::random_hex(32).expect("random");
    pcr_app::site::open(&app, &session::hash(&token), ME, "Sacha".into(), None)
        .await
        .expect("session");
    let cookie = session::cookie(session::COOKIE, &token, 86_400, false);

    let site = Site::new(app, Arc::new(FakeDiscord));
    let router = pcr_web::router(site).merge(
        Router::new()
            .route("/preview", get(enter))
            .with_state(cookie),
    );
    let listener = tokio::net::TcpListener::bind(LISTEN).await.expect("bind");
    // L'adresse à ouvrir est le seul message de l'outil : il ne journalise rien d'autre.
    #[allow(clippy::print_stdout)]
    {
        println!("http://{LISTEN}/preview");
    }
    axum::serve(listener, router).await.expect("serve");
}
