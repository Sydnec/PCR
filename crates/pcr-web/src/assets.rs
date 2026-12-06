//! Les fichiers du site (`web/`, embarqués par `build.rs`), servis par le même serveur que l'API :
//! une seule adresse, un cookie de session sans CORS.
//!
//! Une adresse sans extension sert `index.html` : les pages (/boite, /pokedex…) sont dessinées par
//! `app.js`, qui lit l'adresse. Une adresse inconnue avec extension est un 404.

use axum::{
    body::Body,
    http::{HeaderMap, HeaderValue, Method, StatusCode, Uri, header},
    response::{IntoResponse, Response},
};

use crate::error::ApiError;

pub struct Asset {
    pub path: &'static str,
    pub bytes: &'static [u8],
    pub etag: &'static str,
}

static ASSETS: &[Asset] = include!(concat!(env!("OUT_DIR"), "/assets.rs"));

/// Scripts et styles du site seulement ; images du dépôt de sprites et du CDN de Discord (avatars,
/// emoji du serveur). Une injection de HTML, si elle passait un jour, ne pourrait exécuter aucun
/// script ni envoyer la page ailleurs.
const CSP: &str = "default-src 'self'; script-src 'self'; style-src 'self'; \
    img-src 'self' data: https://raw.githubusercontent.com https://cdn.discordapp.com; \
    connect-src 'self'; object-src 'none'; base-uri 'none'; form-action 'self'; \
    frame-ancestors 'none'";

fn content_type(path: &str) -> Option<&'static str> {
    Some(match path.rsplit_once('.')?.1 {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        _ => return None,
    })
}

fn find(path: &str) -> Option<&'static Asset> {
    let last = path.rsplit('/').next().unwrap_or_default();
    let path = if last.contains('.') {
        path
    } else {
        "/index.html"
    };
    ASSETS.iter().find(|asset| asset.path == path)
}

fn common(headers: &mut HeaderMap) {
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(CSP),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("same-origin"),
    );
    // Revalidé à chaque visite : une release se voit aussitôt, et l'ETag évite de retélécharger ce
    // qui n'a pas changé. Cloudflare ne garde pas une réponse `no-cache`.
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
}

/// Le repli du routeur : tout ce qui n'est pas sous `/api/`.
pub async fn serve(method: Method, uri: Uri, request_headers: HeaderMap) -> Response {
    let mut headers = HeaderMap::new();
    common(&mut headers);
    if method != Method::GET && method != Method::HEAD {
        return ApiError::new(StatusCode::METHOD_NOT_ALLOWED, "Méthode non autorisée.")
            .into_response();
    }
    let Some(asset) = find(uri.path()) else {
        headers.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("text/plain; charset=utf-8"),
        );
        return (StatusCode::NOT_FOUND, headers, "Introuvable.").into_response();
    };
    headers.insert(header::ETAG, HeaderValue::from_static(asset.etag));
    if let Some(kind) = content_type(asset.path) {
        headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
    }
    let fresh = request_headers
        .get(header::IF_NONE_MATCH)
        .is_some_and(|tag| tag.as_bytes() == asset.etag.as_bytes());
    if fresh {
        return (StatusCode::NOT_MODIFIED, headers).into_response();
    }
    let body = if method == Method::HEAD {
        Body::empty()
    } else {
        Body::from(asset.bytes)
    };
    (StatusCode::OK, headers, body).into_response()
}
