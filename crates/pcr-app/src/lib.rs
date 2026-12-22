//! Cas d'usage partagés par le bot Discord et le site.
//!
//! Chaque module de fonctionnalité expose des fonctions qui tiennent dans une transaction et
//! renvoient ce qui s'est passé, plus les événements à publier une fois le commit fait. Les
//! adaptateurs se contentent de traduire les entrées et de rendre les résultats.

pub mod advent;
pub mod announcements;
pub mod bets;
pub mod birthdays;
pub mod config;
pub mod cotd;
pub mod emojis;
pub mod error;
pub mod health;
pub mod http;
pub mod jobs;
pub mod links;
pub mod members;
pub mod outbox;
pub mod points;
pub mod pokemon;
pub mod public_messages;
pub mod randomizabaise;
pub mod reactions;
pub mod recap;
pub mod reminders;
pub mod site;
pub mod stats;
#[cfg(test)]
mod testing;
pub mod voice;

use std::sync::Arc;

use arc_swap::ArcSwap;

use pcr_core::{clock::Clock, instance::Instance};
use pcr_db::Db;

pub use health::Health;

/// Tout ce dont un cas d'usage a besoin, peu coûteux à cloner.
#[derive(Debug, Clone)]
pub struct App {
    pub db: Db,
    pub clock: Arc<dyn Clock>,
    pub instance: Arc<Instance>,
    pub health: Arc<Health>,
    /// La configuration de jeu en service ; `config::reload` la (re)lit en base.
    pub config: Arc<ArcSwap<config::Snapshot>>,
    /// Une modification de la config à la fois : valider, écrire et recharger d'un tenant, pour
    /// qu'un rechargement lent ne remette pas en service une lecture antérieure à une autre écriture.
    pub(crate) config_writes: Arc<tokio::sync::Mutex<()>>,
    /// Les compteurs de l'année, écrits par lots (`stats::run`).
    pub stats: Arc<stats::Stats>,
    /// Réveille le worker des messages publics (`public_messages_changed`).
    pub public_messages: Arc<tokio::sync::Notify>,
    /// `/admin restart` : le binaire s'arrête proprement, et systemd le relance.
    pub restart: Arc<tokio::sync::Notify>,
    /// Le dernier lancer de chaque dresseur (apparition visée, ms) : un anti-spam, pas un état de
    /// jeu. Perdu au redémarrage sans dommage : paiement et capture restent gardés en base.
    pub(crate) last_throws: Arc<std::sync::Mutex<std::collections::HashMap<i64, (i64, i64)>>>,
    /// Les illustrations réduites des images du bot (vitrine, `/zarbi`) : un cache.
    pub(crate) sprites: Arc<pokemon::images::Sprites>,
    /// Les emojis d'application du bot (nom → `<:nom:id>`), relus sur Discord à chaque connexion :
    /// un cache, posé sur la config à chaque rechargement (`emojis`).
    pub emojis: Arc<ArcSwap<std::collections::BTreeMap<String, String>>>,
    /// Un compteur que chaque changement public fait monter : le site en tire son signal « relis ».
    /// Rien d'autre n'y vit, la base garde l'état.
    changes: Arc<tokio::sync::watch::Sender<u64>>,
}

impl App {
    pub fn new(db: Db, clock: Arc<dyn Clock>, instance: Instance) -> Self {
        let stats = Arc::new(stats::Stats::new(instance.data_dir.clone()));
        Self {
            db,
            clock,
            instance: Arc::new(instance),
            health: Arc::default(),
            config: Arc::default(),
            config_writes: Arc::default(),
            stats,
            public_messages: Arc::default(),
            restart: Arc::default(),
            last_throws: Arc::default(),
            sprites: Arc::default(),
            emojis: Arc::default(),
            changes: Arc::new(tokio::sync::watch::Sender::new(0)),
        }
    }

    /// La configuration de jeu à lire pour une action : une copie cohérente, même si un administrateur
    /// la modifie pendant ce temps, aux prix de la génération ouverte.
    pub fn game_config(&self) -> Arc<pcr_core::config::GameConfig> {
        self.config.load().at(self.clock.now())
    }

    /// Le hasard d'une action en service, tiré du système. Les cas d'usage le reçoivent en paramètre :
    /// les tests leur passent un générateur à graine fixe.
    pub fn rng() -> rand::rngs::StdRng {
        rand::make_rng()
    }

    /// Demande un arrêt propre (`/admin restart`) : le service le relance (`Restart=always`).
    pub fn request_restart(&self) {
        self.restart.notify_one();
    }

    /// À appeler après le commit d'un cas d'usage qui a créé ou changé un message public : le worker
    /// l'écrit sans attendre le rattrapage.
    pub fn public_messages_changed(&self) {
        self.public_messages.notify_one();
        // Ce qui change un message public change aussi ce que le site montre.
        self.changes
            .send_modify(|version| *version = version.wrapping_add(1));
    }

    /// Les changements publics à venir (apparition, lancer, objet au sol, parc…), pour les pages
    /// ouvertes du site.
    pub fn changes(&self) -> tokio::sync::watch::Receiver<u64> {
        self.changes.subscribe()
    }
}
