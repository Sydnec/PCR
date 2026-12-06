//! Les erreurs de l'API : `{ "error": "message lisible" }` avec le statut qui va, comme en v1. Une
//! panne interne se journalise et ne dit rien de plus que « Erreur interne. » : jamais de détail
//! dans la réponse.

use axum::{
    Json,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use pcr_app::error::UseCaseError;
use serde_json::{Map, Value, json};

use crate::session;

/// Une réponse d'erreur de l'API.
#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub message: String,
    /// Des champs de plus, pour qu'une page reconnaisse un refus qui appelle une réponse.
    pub details: Map<String, Value>,
    /// L'accès est retiré : le cookie de session s'efface avec la réponse.
    pub clear_session: bool,
}

impl ApiError {
    pub fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
            details: Map::new(),
            clear_session: false,
        }
    }

    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, message)
    }

    /// Le jeu refuse (dernier exemplaire, solde insuffisant…) : le texte du refus.
    pub fn refused(message: impl Into<String>) -> Self {
        let message = message.into();
        Self::new(StatusCode::CONFLICT, site_text(&message))
    }

    pub fn not_found() -> Self {
        Self::not_found_with("Introuvable.")
    }

    pub fn not_found_with(message: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, message)
    }

    pub fn internal() -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, "Erreur interne.")
    }

    pub fn login_required() -> Self {
        Self::new(StatusCode::UNAUTHORIZED, "Connexion requise.")
    }

    pub fn discord_down() -> Self {
        Self::new(
            StatusCode::BAD_GATEWAY,
            "Discord ne répond pas, réessaie dans un instant.",
        )
    }
}

/// Un texte du jeu tel que le site le montre : les refus portent une croix sur Discord, que la v1
/// ajoutait au moment de répondre ; le site les recevait sans, et les affiche dans ses propres toasts.
pub fn site_text(text: &str) -> &str {
    text.strip_prefix("❌ ").unwrap_or(text)
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let mut body = self.details;
        body.insert("error".to_owned(), json!(self.message));
        let mut response = (self.status, Json(Value::Object(body))).into_response();
        let headers = response.headers_mut();
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        if self.clear_session
            && let Ok(cookie) = HeaderValue::from_str(&session::clear_cookie())
        {
            headers.append(header::SET_COOKIE, cookie);
        }
        response
    }
}

impl From<pcr_app::error::DbError> for ApiError {
    fn from(error: pcr_app::error::DbError) -> Self {
        tracing::error!(?error, "web request failed");
        Self::internal()
    }
}

impl From<UseCaseError> for ApiError {
    fn from(error: UseCaseError) -> Self {
        match error {
            UseCaseError::Refused(refusal) => Self::refused(refusal.text()),
            UseCaseError::Db(error) => error.into(),
        }
    }
}
