//! Le classement des dresseurs, ouvert depuis le Pokédex : par espèces distinctes du Pokédex ouvert,
//! puis par shiny. Textes de la v1 ; il s'ouvre dans un panneau privé à part, sous le Pokédex.

use pcr_core::format;
use twilight_util::builder::message::{ContainerBuilder, TextDisplayBuilder};

use super::RED;
use crate::{Ctx, commands::classement, interactions::Edit};

const MEDALS: [&str; 3] = ["🥇", "🥈", "🥉"];
const READ_FAILED: &str = "❌ Impossible de lire le classement.";

/// Le classement.
pub(crate) async fn show(ctx: &Ctx) -> Edit {
    let ranking = match pcr_app::pokemon::dex::leaderboard(&ctx.app).await {
        Ok(ranking) => ranking,
        Err(error) => {
            tracing::error!(?error, "reading the pokedex leaderboard failed");
            return Edit::Notice(READ_FAILED.to_owned());
        }
    };
    let total = format::number(i64::try_from(ranking.total).unwrap_or(i64::MAX));
    let mut lines = Vec::with_capacity(ranking.rows.len());
    for (rank, row) in ranking.rows.iter().enumerate() {
        let medal = MEDALS
            .get(rank)
            .map_or_else(|| format!("{}.", rank + 1), |medal| (*medal).to_owned());
        let shinies = if row.shinies > 0 {
            format!(" · ✨ {}", format::number(row.shinies))
        } else {
            String::new()
        };
        lines.push(format!(
            "{medal} {} — {}/{total} espèces{shinies} · {} captures",
            classement::name(ctx, row.user).await,
            format::number(row.species),
            format::number(row.total),
        ));
    }
    let text = if lines.is_empty() {
        "### 🏆 Classement des dresseurs\nAucun Pokémon n'a encore été capturé.".to_owned()
    } else {
        format!(
            "### 🏆 Classement des dresseurs\n{}\n-# Classé par espèces distinctes, puis shinies",
            lines.join("\n")
        )
    };
    Edit::Panel(vec![
        ContainerBuilder::new()
            .accent_color(Some(RED))
            .component(TextDisplayBuilder::new(text).build())
            .build()
            .into(),
    ])
}
