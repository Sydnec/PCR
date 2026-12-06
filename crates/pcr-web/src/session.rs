//! Le cookie de session : un jeton aléatoire de 32 octets, dont seule l'empreinte SHA-256 est en
//! base (`pcr_app::site`). Rien n'est signé : il n'y a pas de secret à garder ni à changer, et
//! fermer une session l'efface vraiment.

use std::fmt::Write as _;

use axum::http::{HeaderMap, header};
use ring::{
    digest,
    rand::{SecureRandom as _, SystemRandom},
};

pub const COOKIE: &str = "pcr_session";
pub const STATE_COOKIE: &str = "pcr_oauth_state";

/// `n` octets aléatoires, en hexadécimal.
pub fn random_hex(n: usize) -> Option<String> {
    let mut bytes = vec![0_u8; n];
    SystemRandom::new().fill(&mut bytes).ok()?;
    Some(
        bytes
            .iter()
            .fold(String::with_capacity(n * 2), |mut hex, b| {
                let _ = write!(hex, "{b:02x}");
                hex
            }),
    )
}

/// L'empreinte d'un jeton, telle que la base la garde.
pub fn hash(token: &str) -> Vec<u8> {
    digest::digest(&digest::SHA256, token.as_bytes())
        .as_ref()
        .to_vec()
}

/// La valeur d'un cookie de la requête.
pub fn read(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| value.to_owned())
}

/// Un cookie du site : `HttpOnly` et `SameSite=Lax`, `Secure` derrière HTTPS. La valeur est déjà sûre
/// (hexadécimal, ou encodée par l'appelant).
pub fn cookie(name: &str, value: &str, max_age_seconds: i64, secure: bool) -> String {
    let mut parts = vec![
        format!("{name}={value}"),
        "Path=/".to_owned(),
        "HttpOnly".to_owned(),
        "SameSite=Lax".to_owned(),
        format!("Max-Age={}", max_age_seconds.max(0)),
    ];
    if secure {
        parts.push("Secure".to_owned());
    }
    parts.join("; ")
}

/// Le cookie qui efface la session. Sans `Secure` : effacer n'a pas besoin de la connexion chiffrée,
/// et la même réponse vaut en local.
pub fn clear_cookie() -> String {
    cookie(COOKIE, "", 0, false)
}
