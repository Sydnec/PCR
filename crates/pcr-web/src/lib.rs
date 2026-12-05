//! Le site : API JSON, OAuth2 Discord, sessions, mises à jour en direct et front embarqué.

pub mod access;
mod api;
mod assets;
pub mod auth;
pub mod discord;
pub mod error;
pub mod guard;
mod health;
pub mod session;
mod trainers;

use std::{future::Future, ops::Deref, sync::Arc, time::Duration};

use axum::{Router, http::StatusCode, routing::get};
use pcr_app::App;
use tower_http::{timeout::TimeoutLayer, trace::TraceLayer};

use crate::{access::Access, discord::Discord, guard::Writes, trainers::Trainers};

/// Durée maximale d'une requête ; les flux SSE auront leur route, sans cette limite.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

/// L'état partagé des routes.
#[derive(Debug, Clone)]
pub struct Site(Arc<Inner>);

#[derive(Debug)]
pub struct Inner {
    pub app: App,
    pub discord: Arc<dyn Discord>,
    pub access: Access,
    pub writes: Writes,
    pub trainers: Trainers,
    origin: String,
}

impl Deref for Site {
    type Target = Inner;

    fn deref(&self) -> &Inner {
        &self.0
    }
}

impl Site {
    pub fn new(app: App, discord: Arc<dyn Discord>) -> Self {
        let origin = origin_of(&app.instance.web.public_url);
        Self(Arc::new(Inner {
            app,
            discord,
            access: Access::default(),
            writes: Writes::default(),
            trainers: Trainers::default(),
            origin,
        }))
    }
}

impl Inner {
    /// Derrière HTTPS, les cookies ne voyagent que chiffrés.
    pub fn secure(&self) -> bool {
        self.app.instance.web.public_url.starts_with("https://")
    }

    /// L'origine du site (`https://hôte[:port]`), seule admise dans l'en-tête `Origin` d'une écriture.
    pub fn origin(&self) -> &str {
        &self.origin
    }
}

/// `scheme://hôte[:port]` : l'URL publique sans son chemin.
fn origin_of(public_url: &str) -> String {
    let (scheme, rest) = public_url.split_once("://").unwrap_or(("", public_url));
    let host = rest.split('/').next().unwrap_or_default();
    format!("{scheme}://{host}")
}

pub fn router(site: Site) -> Router {
    let app = site.app.clone();
    Router::new()
        .route("/healthz", get(health::healthz).with_state(app))
        .merge(api::routes())
        .fallback(assets::serve)
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            REQUEST_TIMEOUT,
        ))
        .layer(TraceLayer::new_for_http())
        .with_state(site)
}

/// Sert jusqu'à ce que `shutdown` se résolve, puis laisse finir les requêtes en cours.
pub async fn serve(
    app: App,
    discord: Arc<dyn Discord>,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> std::io::Result<()> {
    let listen = app.instance.web.listen;
    let listener = tokio::net::TcpListener::bind(listen).await?;
    tracing::info!(%listen, "web server listening");
    axum::serve(listener, router(Site::new(app, discord)))
        .with_graceful_shutdown(shutdown)
        .await
}
