//! Ce que le site demande à Discord : qui est le visiteur (OAuth2, portée `identify` seulement :
//! l'identifiant, le pseudo et l'avatar, ni serveurs ni e-mail) et s'il est membre du serveur avec
//! le rôle par défaut. Un port, pour que les tests n'appellent jamais Discord.

use std::{future::Future, pin::Pin, sync::Arc, time::Duration};

use pcr_app::{
    http::Http,
    members::{Card, Directory},
    outbox::Outbox,
};
use serde::Deserialize;
use url::form_urlencoded;

pub type DiscordFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, String>> + Send + 'a>>;

/// Le compte Discord d'un visiteur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub id: i64,
    /// Le nom d'affichage du compte, à défaut son nom d'utilisateur.
    pub username: String,
    pub avatar: Option<String>,
}

pub trait Discord: Send + Sync + std::fmt::Debug {
    /// Les rôles d'un membre du serveur ; `None` s'il n'y est pas. Une erreur : Discord ne répond
    /// pas, rien n'est décidé.
    fn member_roles(&self, user: i64) -> DiscordFuture<'_, Option<Vec<i64>>>;
    /// Échange le code du retour OAuth2 contre le compte du visiteur. Le jeton d'accès ne sert qu'à
    /// cette lecture : ni gardé, ni renvoyé.
    fn identify<'a>(&'a self, code: &'a str) -> DiscordFuture<'a, Identity>;
    /// Tous les membres du serveur, avec pseudo et avatar.
    fn cards(&self) -> DiscordFuture<'_, Vec<Card>>;
    /// Le bot, pour les annonces qu'une action du site déclenche (Charme Chroma, paliers de
    /// starter) ; `None` : elles ne partent pas.
    fn outbox(&self) -> Option<Arc<dyn Outbox>> {
        None
    }
}

const API: &str = "https://discord.com/api/v10";
const AUTHORIZE: &str = "https://discord.com/oauth2/authorize";
const USER_AGENT: &str = "DiscordBot (pcr, 2)";
const TIMEOUT: Duration = Duration::from_secs(10);

/// L'adresse de retour de Discord, sous l'adresse publique du site.
pub fn redirect_uri(public_url: &str) -> String {
    format!("{public_url}/api/auth/callback")
}

/// L'adresse où envoyer le visiteur pour qu'il se connecte.
pub fn authorize_url(client_id: u64, public_url: &str, state: &str) -> String {
    let query = form_urlencoded::Serializer::new(String::new())
        .append_pair("client_id", &client_id.to_string())
        .append_pair("response_type", "code")
        .append_pair("redirect_uri", &redirect_uri(public_url))
        .append_pair("scope", "identify")
        .append_pair("state", state)
        .append_pair("prompt", "none")
        .finish();
    format!("{AUTHORIZE}?{query}")
}

/// Discord pour de vrai : le bot pour les membres, le client HTTP pour la connexion.
#[derive(Debug)]
pub struct Live {
    pub outbox: Arc<dyn Outbox>,
    pub directory: Arc<dyn Directory>,
    pub http: Option<Http>,
    pub client_id: u64,
    /// `DISCORD_CLIENT_SECRET` ; sans lui, personne ne se connecte (le site sert quand même).
    pub client_secret: Option<String>,
    pub public_url: String,
}

#[derive(Deserialize)]
struct Token {
    access_token: String,
}

#[derive(Deserialize)]
struct User {
    id: String,
    username: String,
    global_name: Option<String>,
    avatar: Option<String>,
}

impl Discord for Live {
    fn member_roles(&self, user: i64) -> DiscordFuture<'_, Option<Vec<i64>>> {
        self.outbox.member_roles(user)
    }

    fn cards(&self) -> DiscordFuture<'_, Vec<Card>> {
        self.directory.cards()
    }

    fn outbox(&self) -> Option<Arc<dyn Outbox>> {
        Some(Arc::clone(&self.outbox))
    }

    fn identify<'a>(&'a self, code: &'a str) -> DiscordFuture<'a, Identity> {
        Box::pin(async move {
            let (Some(http), Some(secret)) = (&self.http, &self.client_secret) else {
                return Err("no HTTP client or no DISCORD_CLIENT_SECRET".to_owned());
            };
            let form = form_urlencoded::Serializer::new(String::new())
                .append_pair("client_id", &self.client_id.to_string())
                .append_pair("client_secret", secret)
                .append_pair("grant_type", "authorization_code")
                .append_pair("code", code)
                .append_pair("redirect_uri", &redirect_uri(&self.public_url))
                .finish();
            let token = http
                .post_form(&format!("{API}/oauth2/token"), form, USER_AGENT, TIMEOUT)
                .await?
                .ok()
                .map_err(|e| format!("code exchange refused: {e}"))?;
            let token: Token = serde_json::from_str(&token).map_err(|e| e.to_string())?;
            let user = http
                .get_authorized(
                    &format!("{API}/users/@me"),
                    &format!("Bearer {}", token.access_token),
                    USER_AGENT,
                    TIMEOUT,
                )
                .await?
                .ok()
                .map_err(|e| format!("account read refused: {e}"))?;
            let user: User = serde_json::from_str(&user).map_err(|e| e.to_string())?;
            Ok(Identity {
                id: user.id.parse().map_err(|_| "invalid user id".to_owned())?,
                username: user.global_name.unwrap_or(user.username),
                avatar: user.avatar,
            })
        })
    }
}
