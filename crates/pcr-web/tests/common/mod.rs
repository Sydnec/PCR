//! Le site de test : le vrai routeur sur une base jetable, Discord remplacé par un faux.

#![allow(dead_code)] // Chaque fichier de tests n'en prend qu'une partie.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use axum::{
    Json, Router,
    body::Body,
    http::{HeaderMap, Request, header},
    response::Response,
    routing::{get, post},
};
use http_body_util::BodyExt as _;
use pcr_app::App;
use pcr_core::{clock::FixedClock, instance::Instance};
use pcr_web::{
    Site,
    auth::Admin,
    discord::{Discord, DiscordFuture, Identity},
    guard::Write,
    session,
};
use serde_json::Value;
use tower::ServiceExt as _;

pub const INSTANCE: &str = include_str!("../../../../deploy/instance.example.toml");
pub const NOW: &str = "2026-11-02T12:00:00Z";
pub const ROLE: i64 = 555_555_555_555_555_555;
pub const ADMIN: i64 = 333_333_333_333_333_333;
pub const MEMBER: i64 = 111_111_111_111_111_111;
pub const ORIGIN: &str = "https://dev.example.org";

/// Discord pour les tests : des membres et leurs rôles, un compte au bout de la connexion.
#[derive(Debug, Default)]
pub struct FakeDiscord {
    pub members: Mutex<HashMap<i64, Option<Vec<i64>>>>,
    pub down: Mutex<bool>,
    pub identity: Mutex<Option<Identity>>,
    pub cards: Mutex<Vec<pcr_app::members::Card>>,
}

impl Discord for FakeDiscord {
    fn member_roles(&self, user: i64) -> DiscordFuture<'_, Option<Vec<i64>>> {
        let down = *self.down.lock().expect("lock");
        let roles = self.members.lock().expect("lock").get(&user).cloned();
        Box::pin(async move {
            if down {
                return Err("down".to_owned());
            }
            Ok(roles.flatten())
        })
    }

    fn cards(&self) -> DiscordFuture<'_, Vec<pcr_app::members::Card>> {
        let cards = self.cards.lock().expect("lock").clone();
        Box::pin(async move { Ok(cards) })
    }

    fn identify<'a>(&'a self, _code: &'a str) -> DiscordFuture<'a, Identity> {
        let identity = self.identity.lock().expect("lock").clone();
        Box::pin(async move { identity.ok_or_else(|| "refused".to_owned()) })
    }
}

pub struct Harness {
    dir: std::path::PathBuf,
    pub app: App,
    pub discord: Arc<FakeDiscord>,
    pub router: Router,
}

pub async fn harness(name: &str) -> Harness {
    harness_at(name, NOW).await
}

pub async fn harness_at(name: &str, now: &str) -> Harness {
    let dir = std::env::temp_dir().join(format!("pcr-web-{name}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).expect("temp dir");
    let db = pcr_db::Db::open(&dir.join("pcr.db")).await.expect("open");
    let mut instance = Instance::from_toml(INSTANCE).expect("example instance");
    instance.data_dir.clone_from(&dir);
    let clock = FixedClock(now.parse().expect("timestamp"));
    let app = App::new(db, Arc::new(clock), instance);
    let discord = Arc::new(FakeDiscord::default());
    for user in [ADMIN, MEMBER] {
        discord
            .members
            .lock()
            .expect("lock")
            .insert(user, Some(vec![ROLE]));
    }
    let site = Site::new(app.clone(), discord.clone());
    let router = pcr_web::router(site.clone()).merge(
        Router::new()
            .route("/test/admin", get(|Admin(_): Admin| async { "ok" }))
            .route(
                "/test/write",
                post(|write: Write<Value>| async move { Json(write.body) }),
            )
            .with_state(site),
    );
    Harness {
        dir,
        app,
        discord,
        router,
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.dir).ok();
    }
}

impl Harness {
    /// Une session ouverte pour `user` ; rend le cookie à envoyer.
    pub async fn login(&self, user: i64) -> String {
        let token = session::random_hex(32).expect("random");
        pcr_app::site::open(
            &self.app,
            &session::hash(&token),
            user,
            "Sacha".into(),
            None,
        )
        .await
        .expect("session");
        format!("{}={token}", session::COOKIE)
    }

    pub async fn send(&self, request: Request<Body>) -> Response {
        self.router
            .clone()
            .oneshot(request)
            .await
            .expect("response")
    }

    /// Une écriture du site : un corps JSON, à la bonne origine.
    pub async fn post(&self, path: &str, cookie: &str, body: &Value) -> Response {
        let request = Request::post(path)
            .header(header::COOKIE, cookie)
            .header(header::ORIGIN, ORIGIN)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .expect("request");
        self.send(request).await
    }

    pub async fn get(&self, path: &str, cookie: Option<&str>) -> Response {
        let mut request = Request::get(path);
        if let Some(cookie) = cookie {
            request = request.header(header::COOKIE, cookie);
        }
        self.send(request.body(Body::empty()).expect("request"))
            .await
    }
}

pub async fn json_of(response: Response) -> Value {
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    serde_json::from_slice(&bytes).expect("JSON body")
}

pub fn set_cookies(headers: &HeaderMap) -> Vec<String> {
    headers
        .get_all(header::SET_COOKIE)
        .iter()
        .map(|value| value.to_str().expect("ASCII").to_owned())
        .collect()
}
