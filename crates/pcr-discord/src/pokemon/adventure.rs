//! Mon aventure (`/pokemon`, clic droit › Aventure, Centre › Mon aventure) : le résumé d'un dresseur
//! et ce qui s'ouvre de là : sa boîte, son sac, son Pokédex, la loterie, le parc safari, son starter de
//! génération et son œuf, sa vitrine, ses doublons.
//! Celle d'un autre dresseur se lit sans les boutons qui changeraient quelque chose ; le lien du site
//! n'est montré qu'à soi.

use pcr_app::pokemon::adventure as cases;
use pcr_core::{
    format,
    pokemon::{
        adventure::Button, center::Button as Center, dex::Nav, pc, starter::Button as Starter,
    },
};
use twilight_model::channel::message::{Component, component::ButtonStyle};
use twilight_util::builder::message::{
    ActionRowBuilder, ButtonBuilder, ContainerBuilder, TextDisplayBuilder,
};

use super::dex::trainer_name;
use crate::{
    Ctx,
    interactions::{Edit, Reply},
};

/// La couleur de Mon aventure.
const TEAL: u32 = 0x1a_bc_9c;

/// Ouvre l'aventure de `owner` pour `viewer`, dans un nouveau panneau privé.
pub(crate) fn open(ctx: &Ctx, viewer: i64, owner: i64) -> Reply {
    let ctx = ctx.clone();
    Reply::later(true, async move { Ok(show(&ctx, viewer, owner).await) })
}

/// L'aventure à la place du panneau (retour depuis la boîte ou le sac).
pub(crate) fn home(ctx: &Ctx, viewer: i64, owner: i64) -> Reply {
    let ctx = ctx.clone();
    Reply::later_update(async move { Ok(show(&ctx, viewer, owner).await) })
}

async fn show(ctx: &Ctx, viewer: i64, owner: i64) -> Edit {
    let summary = cases::summary(&ctx.app, owner).await;
    let name = (viewer != owner).then_some(trainer_name(ctx, owner).await);
    let site = (viewer == owner)
        .then(|| pcr_app::pokemon::center::view(&ctx.app).site)
        .flatten();
    // Le starter se choisit pour soi, dès qu'une génération ouverte en propose un.
    let starter = viewer == owner && pcr_app::pokemon::starter::open(&ctx.app);
    // Son œuf ne se regarde que chez soi, et seulement quand les œufs se pondent.
    let egg = viewer == owner && pcr_app::pokemon::eggs::open(&ctx.app);
    Edit::Panel(vec![panel(
        &summary,
        owner,
        name.as_deref(),
        site.as_deref(),
        starter,
        egg,
    )])
}

/// Le panneau : `name` est celui d'un autre dresseur (échappé), `None` pour sa propre aventure.
pub(crate) fn panel(
    summary: &cases::Summary,
    owner: i64,
    name: Option<&str>,
    site: Option<&str>,
    starter: bool,
    egg: bool,
) -> Component {
    let title = name.map_or_else(
        || "### 🧭 Mon aventure".to_owned(),
        |name| format!("### 🧭 Aventure de {name}"),
    );
    let mut parts = Vec::new();
    if let Some(pokemon) = summary.pokemon {
        parts.push(format!("📦 **{}** Pokémon", format::number(pokemon)));
    }
    if let Some((owned, total)) = summary.dex {
        let count = |n: usize| format::number(i64::try_from(n).unwrap_or(i64::MAX));
        parts.push(format!("📕 **{}**/{} espèces", count(owned), count(total)));
    }
    if let Some(items) = summary.items {
        let plural = if items > 1 { "s" } else { "" };
        parts.push(format!("🎒 **{}** objet{plural}", format::number(items)));
    }
    let text = if parts.is_empty() {
        title
    } else {
        format!("{title}\n{}", parts.join(" · "))
    };
    let button = |id: String, label: &str| {
        ButtonBuilder::new(ButtonStyle::Secondary)
            .custom_id(id)
            .label(label)
            .build()
    };
    let mut row = ActionRowBuilder::new()
        .component(button(
            pc::Button::Page {
                user: owner,
                species: 0,
                page: 0,
                nav: Nav::Open,
            }
            .encode(),
            "📦 Boîte",
        ))
        .component(button(Button::Bag { user: owner }.encode(), "🎒 Sac"))
        .component(button(
            Button::Pokedex { user: owner }.encode(),
            "📕 Pokédex",
        ));
    // Le tirage du jour se joue d'ici, pour soi seulement : celui d'un autre ne se joue pas.
    if name.is_none() {
        row = row.component(button(Center::Lottery.encode(), "🎰 Loterie"));
    }
    if starter {
        row = row.component(button(Starter::Status.encode(), "🌱 Starter"));
    }
    let mut container = ContainerBuilder::new()
        .accent_color(Some(TEAL))
        .component(TextDisplayBuilder::new(text).build())
        .component(row.build());
    // Cinq boutons par rangée au plus : la vitrine, les doublons, le parc, les quêtes, l'œuf et le lien du site
    // passent à la suivante. Le parc, comme la loterie, ne s'ouvre que pour soi : la visite et
    // l'entrée sont celles de qui clique.
    let more: Vec<_> = std::iter::once(super::showcase::adventure_button(owner))
        .chain(std::iter::once(super::duplicates::adventure_button(owner)))
        .chain(
            name.is_none()
                .then(|| button(Center::Safari.encode(), "🏕️ Parc safari")),
        )
        .chain(
            name.is_none()
                .then(|| button(Center::Quests.encode(), "📜 Quêtes")),
        )
        .chain(egg.then(super::eggs::view_button))
        .chain(site.map(site_button))
        .collect();
    for row in crate::ui::rows(more) {
        container = container.component(row);
    }
    container.build().into()
}

/// Le lien du site (`/pk web` en v1) : un bouton qui l'ouvre, sans aperçu dans le salon. Le site
/// vérifie lui-même, à la connexion, qu'on a le droit d'y entrer.
pub(crate) fn site_button(url: &str) -> twilight_model::channel::message::component::Button {
    ButtonBuilder::new(ButtonStyle::Link)
        .url(url)
        .label("🖥️ Site")
        .build()
}

/// Le bouton qui ramène à l'aventure de `owner`.
pub(crate) fn back(owner: i64) -> twilight_model::channel::message::component::Button {
    ButtonBuilder::new(ButtonStyle::Secondary)
        .custom_id(Button::Home { user: owner }.encode())
        .label("◀ Aventure")
        .build()
}
