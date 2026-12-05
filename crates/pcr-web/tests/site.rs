//! Les autorisations du site : sessions, accès des membres, administrateur, garde des écritures,
//! connexion par Discord. Discord est remplacé par un faux ; le reste est le vrai site sur une base
//! jetable.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use axum::{
    Json, Router,
    body::Body,
    http::{HeaderMap, Request, StatusCode, header},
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
use serde_json::{Value, json};
use tower::ServiceExt as _;

const INSTANCE: &str = include_str!("../../../deploy/instance.example.toml");
const NOW: &str = "2026-11-02T12:00:00Z";
const ROLE: i64 = 555_555_555_555_555_555;
const ADMIN: i64 = 333_333_333_333_333_333;
const MEMBER: i64 = 111_111_111_111_111_111;
const ORIGIN: &str = "https://dev.example.org";

/// Discord pour les tests : des membres et leurs rôles, un compte au bout de la connexion.
#[derive(Debug, Default)]
struct FakeDiscord {
    members: Mutex<HashMap<i64, Option<Vec<i64>>>>,
    down: Mutex<bool>,
    identity: Mutex<Option<Identity>>,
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

    fn identify<'a>(&'a self, _code: &'a str) -> DiscordFuture<'a, Identity> {
        let identity = self.identity.lock().expect("lock").clone();
        Box::pin(async move { identity.ok_or_else(|| "refused".to_owned()) })
    }
}

struct Harness {
    dir: std::path::PathBuf,
    app: App,
    discord: Arc<FakeDiscord>,
    router: Router,
}

async fn harness(name: &str) -> Harness {
    harness_at(name, NOW).await
}

async fn harness_at(name: &str, now: &str) -> Harness {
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
    async fn login(&self, user: i64) -> String {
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

    async fn send(&self, request: Request<Body>) -> Response {
        self.router
            .clone()
            .oneshot(request)
            .await
            .expect("response")
    }

    async fn get(&self, path: &str, cookie: Option<&str>) -> Response {
        let mut request = Request::get(path);
        if let Some(cookie) = cookie {
            request = request.header(header::COOKIE, cookie);
        }
        self.send(request.body(Body::empty()).expect("request"))
            .await
    }
}

async fn json_of(response: Response) -> Value {
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    serde_json::from_slice(&bytes).expect("JSON body")
}

fn set_cookies(headers: &HeaderMap) -> Vec<String> {
    headers
        .get_all(header::SET_COOKIE)
        .iter()
        .map(|value| value.to_str().expect("ASCII").to_owned())
        .collect()
}

#[tokio::test]
async fn me_needs_a_session() {
    let h = harness("me-anon").await;
    let response = h.get("/api/me", None).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(json_of(response).await["error"], "Connexion requise.");
    let forged = h
        .get(
            "/api/me",
            Some(&format!("{}={}", session::COOKIE, "ab".repeat(32))),
        )
        .await;
    assert_eq!(forged.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn me_shows_the_member_with_ids_as_strings() {
    let h = harness("me-ok").await;
    let cookie = h.login(MEMBER).await;
    let response = h.get("/api/me", Some(&cookie)).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    let body = json_of(response).await;
    assert_eq!(body["user"]["id"], MEMBER.to_string());
    assert_eq!(body["user"]["admin"], false);
    assert_eq!(body["balance"], 0);
    assert_eq!(body["egg"], Value::Null);
}

#[tokio::test]
async fn a_departed_member_loses_the_session() {
    let h = harness("departed").await;
    let cookie = h.login(MEMBER).await;
    h.discord.members.lock().expect("lock").insert(MEMBER, None);
    let response = h.get("/api/me", Some(&cookie)).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert!(
        set_cookies(response.headers())
            .iter()
            .any(|c| c.starts_with("pcr_session=;") && c.contains("Max-Age=0"))
    );
    // La session est fermée : revenir sur le serveur ne la rouvre pas.
    h.discord
        .members
        .lock()
        .expect("lock")
        .insert(MEMBER, Some(vec![ROLE]));
    let again = h.get("/api/me", Some(&cookie)).await;
    assert_eq!(again.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_member_without_the_role_is_refused() {
    let h = harness("no-role").await;
    let cookie = h.login(MEMBER).await;
    h.discord
        .members
        .lock()
        .expect("lock")
        .insert(MEMBER, Some(vec![]));
    let response = h.get("/api/me", Some(&cookie)).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn discord_down_is_not_a_closed_door() {
    let h = harness("discord-down").await;
    let cookie = h.login(MEMBER).await;
    *h.discord.down.lock().expect("lock") = true;
    let response = h.get("/api/me", Some(&cookie)).await;
    assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
    assert!(set_cookies(response.headers()).is_empty());
}

#[tokio::test]
async fn an_expired_session_is_refused() {
    let h = harness("expired").await;
    let cookie = h.login(MEMBER).await;
    // `web.sessionHours` vaut 168 : huit jours plus tard, la session est échue.
    let later = FixedClock("2026-11-10T12:00:00Z".parse().expect("timestamp"));
    let app = App::new(h.app.db.clone(), Arc::new(later), (*h.app.instance).clone());
    let site = Site::new(app, h.discord.clone());
    let response = pcr_web::router(site)
        .oneshot(
            Request::get("/api/me")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn admin_routes_are_for_the_admin_only() {
    let h = harness("admin").await;
    let member = h.login(MEMBER).await;
    let admin = h.login(ADMIN).await;
    assert_eq!(
        h.get("/test/admin", Some(&member)).await.status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        h.get("/test/admin", Some(&admin)).await.status(),
        StatusCode::OK
    );
    let me = json_of(h.get("/api/me", Some(&admin)).await).await;
    assert_eq!(me["user"]["admin"], true);
}

fn write(
    cookie: &str,
    origin: Option<&str>,
    kind: Option<&str>,
    body: impl Into<Body>,
) -> Request<Body> {
    let mut request = Request::post("/test/write").header(header::COOKIE, cookie);
    if let Some(origin) = origin {
        request = request.header(header::ORIGIN, origin);
    }
    if let Some(kind) = kind {
        request = request.header(header::CONTENT_TYPE, kind);
    }
    request.body(body.into()).expect("request")
}

#[tokio::test]
async fn writes_are_guarded() {
    let h = harness("writes").await;
    let cookie = h.login(MEMBER).await;
    let json = Some("application/json");
    let cases = [
        (
            write(&cookie, Some("https://evil.example"), json, "{}"),
            StatusCode::FORBIDDEN,
        ),
        (
            write(&cookie, Some(ORIGIN), Some("text/plain"), "{}"),
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
        ),
        (
            write(&cookie, Some(ORIGIN), json, "{"),
            StatusCode::BAD_REQUEST,
        ),
        (
            write(&cookie, Some(ORIGIN), json, "[]"),
            StatusCode::BAD_REQUEST,
        ),
        (
            write(&cookie, Some(ORIGIN), json, "x".repeat(17 * 1024)),
            StatusCode::PAYLOAD_TOO_LARGE,
        ),
        (write(&cookie, None, json, r#"{"a":1}"#), StatusCode::OK),
    ];
    for (request, expected) in cases {
        assert_eq!(h.send(request).await.status(), expected);
    }
    let anonymous = Request::post("/test/write")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from("{}"))
        .expect("request");
    assert_eq!(h.send(anonymous).await.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn writes_are_rate_limited() {
    let h = harness("rate").await;
    pcr_app::config::set(&h.app, "web.writesPerMinute", "2", 1)
        .await
        .expect("config");
    let cookie = h.login(MEMBER).await;
    for expected in [
        StatusCode::OK,
        StatusCode::OK,
        StatusCode::TOO_MANY_REQUESTS,
    ] {
        let request = write(&cookie, Some(ORIGIN), Some("application/json"), "{}");
        assert_eq!(h.send(request).await.status(), expected);
    }
}

#[tokio::test]
async fn login_goes_to_discord_and_back() {
    let h = harness("login").await;
    let response = h.get("/api/auth/login?back=/boite", None).await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    let location = response.headers()[header::LOCATION]
        .to_str()
        .expect("ASCII");
    assert!(location.starts_with("https://discord.com/oauth2/authorize?"));
    let state_cookie = set_cookies(response.headers())
        .into_iter()
        .find(|c| c.starts_with("pcr_oauth_state="))
        .expect("state cookie");
    let pair = state_cookie.split(';').next().expect("pair").to_owned();
    let state = pair
        .trim_start_matches("pcr_oauth_state=")
        .split(':')
        .next()
        .expect("state");
    assert!(location.contains(&format!("state={state}")));

    // Un caractère de contrôle dans le retour ne fait pas tomber la connexion : il ramène à l'accueil.
    let control = h.get("/api/auth/login?back=/%01", None).await;
    assert_eq!(control.status(), StatusCode::SEE_OTHER);
    assert!(set_cookies(control.headers())[0].contains(":%2F;"));

    let mismatch = h
        .get("/api/auth/callback?code=x&state=nope", Some(&pair))
        .await;
    assert_eq!(
        mismatch.headers()[header::LOCATION],
        "https://dev.example.org/?connexion=expiree"
    );

    *h.discord.identity.lock().expect("lock") = Some(Identity {
        id: MEMBER,
        username: "Sacha".into(),
        avatar: None,
    });
    let back = h
        .get(
            &format!("/api/auth/callback?code=x&state={state}"),
            Some(&pair),
        )
        .await;
    assert_eq!(
        back.headers()[header::LOCATION],
        "https://dev.example.org/boite"
    );
    let session = set_cookies(back.headers())
        .into_iter()
        .find(|c| c.starts_with("pcr_session=") && !c.starts_with("pcr_session=;"))
        .expect("session cookie");
    assert!(session.contains("HttpOnly") && session.contains("Secure"));
    let cookie = session.split(';').next().expect("pair").to_owned();
    assert_eq!(
        h.get("/api/me", Some(&cookie)).await.status(),
        StatusCode::OK
    );
}

#[tokio::test]
async fn a_departed_member_cannot_log_in() {
    let h = harness("login-departed").await;
    h.discord.members.lock().expect("lock").insert(MEMBER, None);
    *h.discord.identity.lock().expect("lock") = Some(Identity {
        id: MEMBER,
        username: "Sacha".into(),
        avatar: None,
    });
    let cookie = format!("{}=abc:%2F", session::STATE_COOKIE);
    let response = h
        .get("/api/auth/callback?code=x&state=abc", Some(&cookie))
        .await;
    assert_eq!(
        response.headers()[header::LOCATION],
        "https://dev.example.org/?connexion=membre"
    );
}

#[tokio::test]
async fn the_front_and_unknown_api_routes() {
    let h = harness("front").await;
    let page = h.get("/boite", None).await;
    assert_eq!(page.status(), StatusCode::OK);
    assert!(
        page.headers()[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .expect("ASCII")
            .contains("script-src 'self'")
    );
    let etag = page.headers()[header::ETAG].clone();
    let again = h
        .send(
            Request::get("/boite")
                .header(header::IF_NONE_MATCH, etag)
                .body(Body::empty())
                .expect("request"),
        )
        .await;
    assert_eq!(again.status(), StatusCode::NOT_MODIFIED);
    assert_eq!(
        h.get("/nope.txt", None).await.status(),
        StatusCode::NOT_FOUND
    );
    let api = h.get("/api/nope", None).await;
    assert_eq!(api.status(), StatusCode::NOT_FOUND);
    assert_eq!(json_of(api).await, json!({ "error": "Introuvable." }));
    let health = json_of(h.get("/api/health", None).await).await;
    assert_eq!(health["ok"], true);
}
