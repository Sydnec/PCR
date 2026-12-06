//! La connexion par Discord et les visiteurs connectés.
//!
//! - `login` envoie vers Discord avec un `state` aléatoire, gardé dans un cookie de 10 minutes avec
//!   la page où revenir : il lie le retour de Discord au navigateur qui a demandé la connexion.
//! - `callback` vérifie le `state`, lit le compte, vérifie l'accès, ouvre la session. Un échec
//!   renvoie sur l'accueil du site, qui l'explique (`/?connexion=expiree|refusee|discord|membre|role`) :
//!   le visiteur est dans un navigateur, pas devant un client d'API.
//! - `Member` : un visiteur connecté et toujours admis, revérifié à chaque requête. Un membre parti
//!   ou privé du rôle reçoit un 401 qui efface sa session.

use axum::{
    extract::{FromRequestParts, OptionalFromRequestParts, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header, request::Parts},
    response::{IntoResponse, Redirect, Response},
};
use serde::Deserialize;
use url::form_urlencoded;

use crate::{Site, discord, error::ApiError, session};

const STATE_SECONDS: i64 = 10 * 60;

/// Un visiteur connecté et admis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub id: i64,
    pub username: String,
    pub avatar: Option<String>,
    /// L'administrateur du site (`discord.admin_user_id`), relu à chaque requête.
    pub admin: bool,
}

/// L'administrateur du site, et lui seul (403 pour tout autre).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Admin(pub Member);

impl FromRequestParts<Site> for Member {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, site: &Site) -> Result<Self, ApiError> {
        let token = session::read(&parts.headers, session::COOKIE)
            .filter(|token| token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or_else(ApiError::login_required)?;
        let hash = session::hash(&token);
        let found = pcr_app::site::find(&site.app, &hash)
            .await?
            .ok_or_else(|| ApiError {
                clear_session: true,
                ..ApiError::login_required()
            })?;
        if site
            .access
            .check(&site.app, site.discord.as_ref(), found.user_id)
            .await?
            .is_some()
        {
            pcr_app::site::close(&site.app, &hash).await?;
            return Err(ApiError {
                clear_session: true,
                ..ApiError::new(StatusCode::UNAUTHORIZED, "Tu n'as plus accès au site.")
            });
        }
        let admin = u64::try_from(found.user_id)
            .is_ok_and(|id| id == site.app.instance.discord.admin_user_id);
        Ok(Self {
            id: found.user_id,
            username: found.username,
            avatar: found.avatar,
            admin,
        })
    }
}

/// Sur une route publique, le visiteur connecté s'il y en a un ; une session absente, échue ou
/// refusée vaut un visiteur anonyme, jamais une erreur.
impl OptionalFromRequestParts<Site> for Member {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        site: &Site,
    ) -> Result<Option<Self>, Self::Rejection> {
        if session::read(&parts.headers, session::COOKIE).is_none() {
            return Ok(None);
        }
        Ok(
            <Self as FromRequestParts<Site>>::from_request_parts(parts, site)
                .await
                .ok(),
        )
    }
}

impl FromRequestParts<Site> for Admin {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, site: &Site) -> Result<Self, ApiError> {
        let member = <Member as FromRequestParts<Site>>::from_request_parts(parts, site).await?;
        if member.admin {
            Ok(Self(member))
        } else {
            Err(admin_only())
        }
    }
}

/// Le refus d'une route d'administration à un autre membre.
pub fn admin_only() -> ApiError {
    ApiError::new(StatusCode::FORBIDDEN, "Réservé à l'administrateur du site.")
}

/// Un chemin du site, jamais une adresse complète : sans quoi la connexion servirait de tremplin
/// vers n'importe quel site.
pub fn safe_return_path(value: Option<&str>) -> String {
    match value {
        Some(path)
            if path.starts_with('/')
                && !path.starts_with("//")
                && !path
                    .chars()
                    .any(|c| c.is_whitespace() || c.is_control() || c == '\\') =>
        {
            path.to_owned()
        }
        _ => "/".to_owned(),
    }
}

#[derive(Debug, Deserialize)]
pub struct LoginQuery {
    back: Option<String>,
}

fn with_cookies(mut response: Response, cookies: &[String]) -> Response {
    for cookie in cookies {
        if let Ok(value) = HeaderValue::from_str(cookie) {
            response.headers_mut().append(header::SET_COOKIE, value);
        }
    }
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// `GET /api/auth/login?back=/page`.
pub async fn login(State(site): State<Site>, Query(query): Query<LoginQuery>) -> Response {
    let Some(state) = session::random_hex(16) else {
        return ApiError::internal().into_response();
    };
    let back: String =
        form_urlencoded::byte_serialize(safe_return_path(query.back.as_deref()).as_bytes())
            .collect();
    let instance = &site.app.instance;
    let url = discord::authorize_url(
        instance.discord.application_id,
        &instance.web.public_url,
        &state,
    );
    with_cookies(
        Redirect::to(&url).into_response(),
        &[session::cookie(
            session::STATE_COOKIE,
            &format!("{state}:{back}"),
            STATE_SECONDS,
            site.secure(),
        )],
    )
}

#[derive(Debug, Deserialize)]
pub struct CallbackQuery {
    code: Option<String>,
    state: Option<String>,
}

/// `GET /api/auth/callback`.
pub async fn callback(
    State(site): State<Site>,
    headers: HeaderMap,
    Query(query): Query<CallbackQuery>,
) -> Response {
    let public_url = site.app.instance.web.public_url.clone();
    let clear_state = session::cookie(session::STATE_COOKIE, "", 0, site.secure());
    let fail = |reason: &str| {
        with_cookies(
            Redirect::to(&format!("{public_url}/?connexion={reason}")).into_response(),
            std::slice::from_ref(&clear_state),
        )
    };
    let expected = session::read(&headers, session::STATE_COOKIE);
    let Some((state, back)) = expected.as_deref().and_then(|v| v.split_once(':')) else {
        return fail("expiree");
    };
    // Comparé à temps constant : le `state` est ce qui lie le retour au navigateur.
    let same = query.state.as_deref().is_some_and(|given| {
        given.len() == state.len()
            && given
                .bytes()
                .zip(state.bytes())
                .fold(0_u8, |diff, (a, b)| diff | (a ^ b))
                == 0
    });
    if !same {
        return fail("expiree");
    }
    let back: String = form_urlencoded::parse(format!("b={back}").as_bytes())
        .next()
        .map(|(_, value)| value.into_owned())
        .unwrap_or_default();
    let back = safe_return_path(Some(&back));
    let Some(code) = query.code.filter(|code| !code.is_empty()) else {
        return fail("refusee");
    };
    let identity = match site.discord.identify(&code).await {
        Ok(identity) => identity,
        Err(error) => {
            tracing::warn!(%error, "site login through Discord failed");
            return fail("discord");
        }
    };
    match site
        .access
        .check(&site.app, site.discord.as_ref(), identity.id)
        .await
    {
        Ok(None) => {}
        Ok(Some(denial)) => return fail(denial.reason()),
        Err(_) => return fail("discord"),
    }
    let Some(token) = session::random_hex(32) else {
        return fail("discord");
    };
    let opened = pcr_app::site::open(
        &site.app,
        &session::hash(&token),
        identity.id,
        identity.username,
        identity.avatar,
    )
    .await;
    let session = match opened {
        Ok(session) => session,
        Err(error) => {
            tracing::error!(?error, "opening a site session failed");
            return fail("discord");
        }
    };
    tracing::info!(user = identity.id, "site login");
    let max_age = (session.expires_at - site.app.clock.now_ms()) / 1000;
    with_cookies(
        Redirect::to(&format!("{public_url}{back}")).into_response(),
        &[
            clear_state,
            session::cookie(session::COOKIE, &token, max_age, site.secure()),
        ],
    )
}

/// `POST /api/auth/logout` : ferme la session de ce navigateur.
pub async fn logout(State(site): State<Site>, headers: HeaderMap) -> Result<Response, ApiError> {
    if let Some(token) = session::read(&headers, session::COOKIE) {
        pcr_app::site::close(&site.app, &session::hash(&token)).await?;
    }
    Ok(with_cookies(
        StatusCode::NO_CONTENT.into_response(),
        &[session::clear_cookie()],
    ))
}
