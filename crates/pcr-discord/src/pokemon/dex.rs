//! Le panneau du Pokédex (`/pokedex`, clic droit › Pokédex) : la progression, une page d'espèces, les
//! filtres du site (menus et bascules), et ses deux voisins, le classement des dresseurs (`ranking`)
//! et les lettres de Zarbi (`letters`). Textes et embed de la v1, à trois colonnes : seul un embed
//! en a, et un bloc de code est illisible sur téléphone. Tout se redessine depuis le `custom_id`
//! (dresseur, filtres, page) : un clic répond encore après un redémarrage.

pub(crate) mod letters;
pub(crate) mod ranking;

use std::fmt::Write as _;

use pcr_app::pokemon::dex::{self, Change, Dex, Entry, Request};
use pcr_core::{
    format,
    links::translation::escape_inline,
    pokemon::{
        dex::{ALL, Button, Filters, Key, Nav, progress},
        display::dex_number,
        weights::Obtention,
    },
};
use twilight_model::channel::message::Embed;
use twilight_model::channel::message::{
    Component,
    component::{ButtonStyle, SelectMenuType},
};
use twilight_util::builder::{
    embed::{EmbedBuilder, EmbedFieldBuilder, EmbedFooterBuilder},
    message::{ActionRowBuilder, ButtonBuilder, SelectMenuBuilder, SelectMenuOptionBuilder},
};

use crate::{
    Ctx,
    interactions::{Edit, Reply},
    members,
};

/// La couleur du Pokédex en v1.
const RED: u32 = 0xcc_00_00;
const READ_FAILED: &str = "❌ Impossible de lire le Pokédex.";
/// Un dresseur que Discord ne retrouve plus (parti du serveur) : sa collection s'affiche quand même.
const UNKNOWN_TRAINER: &str = "Dresseur inconnu";

/// Le Pokédex de `user`, en réponse à `/pokedex` ou au clic droit : un nouveau panneau privé, qui ne
/// concerne que celui qui le consulte (et que personne d'autre ne peut feuilleter).
pub(crate) fn open(ctx: &Ctx, user: i64) -> Reply {
    let ctx = ctx.clone();
    Reply::later(true, async move {
        Ok(page(&ctx, user, String::new(), 0, Step::Keep).await)
    })
}

/// Ce que le clic change aux filtres, possédé pour traverser le travail différé.
enum Step {
    Keep,
    Toggle(Key),
    Set(Key, Option<String>),
}

/// Un bouton ou un menu `pk:dex…` : le panneau redessiné à sa place. La valeur d'un menu se
/// revalide contre ce que le Pokédex propose, comme celles du `custom_id`.
pub(crate) fn component(ctx: &Ctx, button: Button<'_>, values: &[String]) -> Reply {
    let ctx = ctx.clone();
    match button {
        Button::Page {
            user,
            filters,
            page: wanted,
            ..
        } => {
            let filters = filters.to_owned();
            Reply::later_update(
                async move { Ok(page(&ctx, user, filters, wanted, Step::Keep).await) },
            )
        }
        Button::Toggle { user, filters, key } => {
            let filters = filters.to_owned();
            Reply::later_update(
                async move { Ok(page(&ctx, user, filters, 0, Step::Toggle(key)).await) },
            )
        }
        Button::Select { user, filters, key } => {
            let filters = filters.to_owned();
            let value = values
                .first()
                .filter(|value| value.as_str() != ALL)
                .cloned();
            Reply::later_update(async move {
                Ok(page(&ctx, user, filters, 0, Step::Set(key, value)).await)
            })
        }
        // Le Pokédex est un embed, le classement et les lettres des panneaux v2 : Discord ne laisse pas
        // un message changer de genre, ils s'ouvrent donc dans un panneau privé à part, sous le
        // Pokédex qui reste en place.
        Button::Ranking { .. } => Reply::later(true, async move { Ok(ranking::show(&ctx).await) }),
        Button::Letters { user, .. } => {
            Reply::later(true, async move { Ok(letters::show(&ctx, user).await) })
        }
    }
}

/// Le pseudo du dresseur sur le serveur, échappé : il entre dans un titre mis en forme.
pub(crate) async fn trainer_name(ctx: &Ctx, user: i64) -> String {
    escape_inline(&trainer_label(ctx, user).await)
}

/// Le pseudo brut, pour un texte sans mise en forme (une option de menu).
pub(crate) async fn trainer_label(ctx: &Ctx, user: i64) -> String {
    members::display_name(&ctx.http, ctx.guild_id, user)
        .await
        .unwrap_or_else(|| UNKNOWN_TRAINER.to_owned())
}

async fn page(ctx: &Ctx, user: i64, filters: String, wanted: usize, change: Step) -> Edit {
    let change = match &change {
        Step::Keep => Change::Keep,
        Step::Toggle(key) => Change::Toggle(*key),
        Step::Set(key, value) => Change::Set(*key, value.as_deref()),
    };
    let request = Request {
        user,
        filters: &filters,
        page: wanted,
        change,
    };
    match dex::view(&ctx.app, request).await {
        Ok(dex) => {
            // Un titre d'embed n'interprète pas le Markdown : le pseudo y va brut.
            let name = trainer_label(ctx, user).await;
            let (embed, components) = panel(&dex, &name);
            Edit::Embed {
                embed: Box::new(embed),
                components,
            }
        }
        // Au clic, le panneau reste : l'erreur part à sa suite (sur `/pokedex`, elle le remplace).
        Err(error) => {
            tracing::error!(?error, "reading a pokedex failed");
            Edit::Notice(READ_FAILED.to_owned())
        }
    }
}

/// Le Pokédex : l'embed de la v1 (la progression du Pokédex entier, le filtre et ce qu'il retient,
/// la page en trois colonnes, la légende en pied), puis les pages, les bascules et le classement,
/// et les menus de filtres. Les composants d'un message classique vont toujours sous l'embed.
pub(crate) fn panel(dex: &Dex, name: &str) -> (Embed, Vec<Component>) {
    let (percent, bar) = progress(dex.species, dex.total);
    let mut description = format!(
        "{bar}\n**{}**/{} espèces ({percent} %) · ✨ **{}** · **{}** captures au total",
        format::number(count(dex.species)),
        format::number(count(dex.total)),
        format::number(count(dex.shinies)),
        format::number(dex.captures),
    );
    // Le filtre se dit, avec ce qu'il retient : la progression du dessus reste celle du Pokédex
    // entier.
    if !dex.filters.is_empty() {
        let _ = write!(
            description,
            "\n🔎 {} : **{}** espèce{}, dont **{}** possédée{}",
            dex.filters.describe(&dex.catalog),
            format::number(count(dex.matching)),
            plural(dex.matching),
            format::number(count(dex.owned_here)),
            plural(dex.owned_here),
        );
    }
    // La légende ne s'affiche que sur les pages qui portent un repère : elle n'a rien à expliquer
    // sur les quatre cinquièmes du Pokédex.
    let has = |obtention| dex.entries.iter().any(|entry| entry.obtention == obtention);
    let mut footer = format!("Page {}/{}", dex.page.current + 1, dex.page.pages);
    if has(Obtention::Evolution) {
        footer.push_str(" · 🔒 ne s'obtient que par évolution ou par échange");
    }
    if has(Obtention::Egg) {
        footer.push_str(" · 🥚 ne sort que d'un œuf");
    }
    let mut embed = EmbedBuilder::new()
        .title(format!("📕 Pokédex de {name}"))
        .color(RED)
        .description(description)
        .footer(EmbedFooterBuilder::new(footer));
    let lines: Vec<String> = dex.entries.iter().map(line).collect();
    if lines.is_empty() {
        embed = embed.field(EmbedFieldBuilder::new(
            BLANK,
            "Aucune espèce ne correspond à ces filtres.",
        ));
    }
    // Trois colonnes façon Pokédex, chacune bien en deçà des 1 024 caractères d'un champ ; un
    // téléphone les empile, lisibles.
    for column in lines.chunks(lines.len().div_ceil(COLUMNS).max(1)) {
        embed = embed.field(EmbedFieldBuilder::new(BLANK, column.join("\n")).inline());
    }
    let mut components = vec![navigation(dex)];
    components.extend(filters(dex));
    (embed.build(), components)
}

fn count(value: usize) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

fn plural(count: usize) -> &'static str {
    if count > 1 { "s" } else { "" }
}

/// Les colonnes de l'embed de la v1.
const COLUMNS: usize = 3;
/// Le nom d'un champ sans titre : Discord en exige un, la v1 y mettait une espace de largeur nulle.
const BLANK: &str = "\u{200b}";

/// Une espèce : son numéro, possédée ou non, son nom (affiché même manquante : on veut savoir quoi
/// chasser), 🔒 ou 🥚, puis ses exemplaires en trop et ses shiny.
fn line(entry: &Entry) -> String {
    let species = entry.species;
    let mark = entry.obtention.mark();
    let mark = if mark.is_empty() {
        String::new()
    } else {
        format!(" {mark}")
    };
    let number = dex_number(species);
    if !entry.owned.any() {
        return format!("`{number}` ❔ {}{mark}", species.name);
    }
    let mut text = format!("`{number}` ✅ **{}**{mark}", species.name);
    if entry.owned.normal > 1 {
        let _ = write!(text, " ×{}", format::number(entry.owned.normal));
    }
    if entry.owned.shiny > 0 {
        text.push_str(" ✨");
        if entry.owned.shiny > 1 {
            text.push_str(&format::number(entry.owned.shiny));
        }
    }
    text
}

/// Les menus de filtres (celui des générations dès qu'il y en a deux d'ouvertes).
fn filters(dex: &Dex) -> Vec<Component> {
    let code = dex.filters.encode();
    let mut rows = Vec::new();
    for key in [Key::Rarity, Key::Generation, Key::Type, Key::Obtention] {
        // Une seule génération ouverte : rien à choisir.
        if key == Key::Generation && dex.catalog.choices(key).len() < 2 {
            continue;
        }
        rows.push(select(dex, &code, key));
    }
    rows
}

/// Une rangée de cinq boutons, le plus qu'elle tient : les pages, les deux bascules et le
/// classement. Un message classique n'a que cinq rangées et les menus en prennent quatre : le numéro
/// de page reste en pied d'embed, et les lettres de Zarbi s'ouvrent par `/pokedex espece:Zarbi`.
fn navigation(dex: &Dex) -> Component {
    let code = dex.filters.encode();
    let user = dex.user;
    let turn = |page, nav| {
        Button::Page {
            user,
            filters: &code,
            page,
            nav,
        }
        .encode()
    };
    let single = dex.page.pages <= 1;
    ActionRowBuilder::new()
        .component(
            ButtonBuilder::new(ButtonStyle::Secondary)
                .custom_id(turn(dex.page.previous(), Nav::Previous))
                .label("◀")
                .disabled(single)
                .build(),
        )
        .component(
            ButtonBuilder::new(ButtonStyle::Secondary)
                .custom_id(turn(dex.page.next(), Nav::Next))
                .label("▶")
                .disabled(single)
                .build(),
        )
        .component(toggle(dex, &code, Key::View))
        .component(toggle(dex, &code, Key::Shiny))
        .component(
            ButtonBuilder::new(ButtonStyle::Secondary)
                .custom_id(
                    Button::Ranking {
                        user,
                        filters: &code,
                        page: dex.page.current,
                    }
                    .encode(),
                )
                .label("🏆 Classement")
                .build(),
        )
        .build()
        .into()
}

/// Une bascule affiche la valeur retenue, en couleur, ou ce qu'elle montre au repos.
fn toggle(dex: &Dex, code: &str, key: Key) -> twilight_model::channel::message::component::Button {
    let chosen = dex.filters.label(key, &dex.catalog);
    ButtonBuilder::new(if chosen.is_some() {
        ButtonStyle::Primary
    } else {
        ButtonStyle::Secondary
    })
    .custom_id(
        Button::Toggle {
            user: dex.user,
            filters: code,
            key,
        }
        .encode(),
    )
    .label(chosen.unwrap_or(key.all_label()))
    .disabled(dex.catalog.choices(key).is_empty())
    .build()
}

/// Un menu de filtre : « tous », puis ce que le Pokédex propose, la valeur retenue cochée.
fn select(dex: &Dex, code: &str, key: Key) -> Component {
    let chosen: &Filters = &dex.filters;
    let mut menu = SelectMenuBuilder::new(
        Button::Select {
            user: dex.user,
            filters: code,
            key,
        }
        .encode(),
        SelectMenuType::Text,
    )
    .placeholder(key.all_label())
    .option(
        SelectMenuOptionBuilder::new(key.all_label(), ALL)
            .default(chosen.get(key).is_none())
            .build(),
    );
    for choice in dex.catalog.choices(key) {
        menu = menu.option(
            SelectMenuOptionBuilder::new(choice.label.clone(), choice.value.clone())
                .default(chosen.get(key) == Some(choice.value.as_str()))
                .build(),
        );
    }
    ActionRowBuilder::new()
        .component(menu.build())
        .build()
        .into()
}

#[cfg(test)]
mod tests;
