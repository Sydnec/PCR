//! Domaine pur : règles du jeu, formules, types de configuration et horloge.
//!
//! Ni I/O ni async ici : chaque règle se teste avec une horloge figée et un RNG à graine fixe.
//! Les adaptateurs (Discord, site) vivent dans leurs propres crates.

pub mod advent;
pub mod bets;
pub mod birthdays;
pub mod build;
pub mod changelog;
pub mod clock;
pub mod config;
pub mod cotd;
pub mod ecaflip;
pub mod format;
pub mod ids;
pub mod instance;
pub mod links;
pub mod points;
pub mod pokemon;
pub mod polls;
pub mod purge;
pub mod randomizabaise;
pub mod recap;
pub mod redistribution;
pub mod refusal;
pub mod reminders;
pub mod roles;
pub mod schedule;
pub mod stats;
pub mod threads;
