//! L'API JSON du site, aux formes de la v1 (`docs/api.md`) : le front repris de la v1 la lit sans
//! changement. Une route = une fonction ; les fonctionnalités vivent dans des modules du même nom
//! que leurs cas d'usage.
//!
//! Les identifiants Discord sortent en chaînes : ils dépassent la précision des nombres de JS.

mod admin;
mod collection;
mod drops;
mod eggs;
mod events;
mod evolution;
mod fishing;
mod lottery;
mod me;
mod pc;
mod quests;
mod rules;
mod safari;
mod sell;
mod shop;
mod showcase;
mod spawn;
mod species;
mod throw;
mod trades;
mod types;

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
        .route("/api/species", get(species::list))
        .route("/api/species/{species}", get(species::one))
        .route("/api/catalogue", get(species::catalogue))
        .route("/api/rules", get(rules::rules))
        .route("/api/me/lineage/{species}", get(species::mine))
        .route("/api/users/{user}/pokedex", get(collection::pokedex))
        .route("/api/users/{user}/box", get(collection::boxed))
        .route("/api/users/{user}/inventory", get(collection::inventory))
        .route("/api/me/egg", get(collection::egg))
        .route("/api/me/egg/parents", get(collection::egg_parents))
        .route("/api/me/pokemon", get(collection::pokemon))
        .route("/api/me/pc", get(pc::view))
        .route("/api/me/pc/move", post(pc::move_one))
        .route("/api/me/pc/move-many", post(pc::move_many))
        .route("/api/me/pc/sort", post(pc::sort))
        .route("/api/me/pc/boxes/{box}/move", post(pc::move_box))
        .route("/api/me/pc/boxes/{box}/name", post(pc::rename_box))
        .route("/api/me/pc/boxes/{box}/archive", post(pc::archive_box))
        .route("/api/me/pokemon/lock-many", post(pc::lock_many))
        .route("/api/me/pokemon/{pokemon}/lock", post(pc::lock))
        .route("/api/me/pokemon/{pokemon}/nickname", post(pc::nickname))
        .route("/api/users/{user}/showcase", get(showcase::view))
        .route("/api/me/showcase", post(showcase::change))
        .route("/api/me/showcase/order", post(showcase::order))
        .route("/api/trainers", get(showcase::trainers))
        .route("/api/shop", get(shop::view))
        .route("/api/shop/buy", post(shop::buy))
        .route("/api/me/trades", get(trades::list).post(trades::propose))
        .route("/api/me/trades/{trade}/accept", post(trades::accept))
        .route("/api/me/trades/{trade}/decline", post(trades::decline))
        .route("/api/me/trades/{trade}/cancel", post(trades::cancel))
        .route("/api/me/lottery", get(lottery::status).post(lottery::play))
        .route("/api/me/quests", get(quests::view).post(quests::claim))
        .route("/api/me/sell", post(sell::pokemon))
        .route("/api/me/sell-many", post(sell::many))
        .route("/api/me/sell-item", post(sell::item))
        .route("/api/me/evolve", post(evolution::run))
        .route("/api/me/eggs", post(eggs::lay))
        .route("/api/spawn", get(spawn::spawn))
        .route("/api/safari", get(safari::view))
        .route("/api/safari/enter", post(safari::enter))
        .route("/api/safari/buy", post(safari::buy))
        .route("/api/safari/action", post(safari::action))
        .route("/api/safari/share", post(safari::share))
        .route("/api/safari/live", post(safari::live))
        .route("/api/events", get(events::events))
        .route("/api/spawn/throw", post(throw::throw))
        .route("/api/fishing/cast", post(fishing::cast))
        .route("/api/drops/{drop}/claim", post(drops::claim))
        .route("/api/species/{species}/evolution", get(evolution::plan))
        .route("/api/admin/config", get(admin::view).post(admin::set))
        .route("/api/admin/points", get(admin::points))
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
