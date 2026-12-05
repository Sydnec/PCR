//! L'API JSON du site, aux formes de la v1 (`docs/api.md`) : le front repris de la v1 la lit sans
//! changement. Une route = une fonction ; les fonctionnalités vivent dans des modules du même nom
//! que leurs cas d'usage.
//!
//! Les identifiants Discord sortent en chaînes : ils dépassent la précision des nombres de JS.

mod me;

use axum::{
    Json, Router,
    extract::State,
    http::{HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::Response,
    routing::{get, post},
};
use serde_json::{Value, json};

use crate::{Site, auth, error::ApiError};

pub fn routes() -> Router<Site> {
    Router::new()
        .route("/api/health", get(health))
        .route("/api/me", get(me::me))
        .route("/api/auth/login", get(auth::login))
        .route("/api/auth/callback", get(auth::callback))
        .route("/api/auth/logout", post(auth::logout))
        .route("/api/{*rest}", axum::routing::any(not_found))
        .method_not_allowed_fallback(method_not_allowed)
        .layer(middleware::from_fn(api_headers))
}

/// `GET /api/health` : le site répond, et quelle génération se joue.
async fn health(State(site): State<Site>) -> Json<Value> {
    Json(json!({ "ok": true, "generation": pcr_app::pokemon::generation(&site.app) }))
}

async fn not_found() -> ApiError {
    ApiError::not_found()
}

async fn method_not_allowed() -> ApiError {
    ApiError::new(StatusCode::METHOD_NOT_ALLOWED, "Méthode non autorisée.")
}

/// Rien de l'API ne se garde en cache (soldes, boîtes : tout bouge), ni ne se lit comme autre chose
/// que ce qu'il annonce.
async fn api_headers(request: axum::extract::Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers
        .entry(header::CACHE_CONTROL)
        .or_insert(HeaderValue::from_static("no-store"));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    response
}
