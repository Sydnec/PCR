//! Le panneau du Pokédex (`/pokedex`, clic droit › Pokédex) : la progression, une page d'espèces, les
//! filtres du site (menus et bascules), et ses deux voisins, le classement des dresseurs (`ranking`)
//! et les lettres de Zarbi (`letters`). Textes de la v1, dont l'embed devient un conteneur. Tout se
//! redessine depuis le `custom_id` (dresseur, filtres, page) : un clic répond encore après un
//! redémarrage.

pub(crate) mod letters;
pub(crate) mod ranking;

use std::fmt::Write as _;

use pcr_app::pokemon::dex::{self, Change, Dex, Entry, Request};
use pcr_core::{
    format,
    links::translation::escape_inline,
    pokemon::{
        dex::{ALL, Button, Filters, Key, NOOP, Nav, progress},
        display::dex_number,
        weights::Obtention,
    },
};
use twilight_model::channel::message::{
    Component,
    component::{ButtonStyle, SelectMenuType},
};
use twilight_util::builder::message::{
    ActionRowBuilder, ButtonBuilder, ContainerBuilder, SelectMenuBuilder, SelectMenuOptionBuilder,
    TextDisplayBuilder,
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
        Button::Ranking {
            user,
            filters,
            page,
        } => {
            let back = back(user, filters, page);
            Reply::later_update(async move { Ok(ranking::show(&ctx, &back).await) })
        }
        Button::Letters {
            user,
            filters,
            page,
        } => {
            let back = back(user, filters, page);
            Reply::later_update(async move { Ok(letters::show(&ctx, user, Some(&back)).await) })
        }
    }
}

/// Le bouton qui ramène au Pokédex, à la page et aux filtres d'où l'on vient.
fn back(user: i64, filters: &str, page: usize) -> String {
    Button::Page {
        user,
        filters,
        page,
        nav: Nav::Back,
    }
    .encode()
}

/// Le pseudo du dresseur sur le serveur, échappé : il entre dans un titre mis en forme.
pub(crate) async fn trainer_name(ctx: &Ctx, user: i64) -> String {
    let name = members::display_name(&ctx.http, ctx.guild_id, user)
        .await
        .unwrap_or_else(|| UNKNOWN_TRAINER.to_owned());
    escape_inline(&name)
}

/// Un panneau qui ne dit qu'une phrase (une lecture ratée, un refus) : un message en composants v2
/// ne reprend plus de texte simple.
pub(crate) fn notice(text: &str) -> Edit {
    Edit::Panel(vec![TextDisplayBuilder::new(text).build().into()])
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
            let name = trainer_name(ctx, user).await;
            Edit::Panel(vec![panel(&dex, &name)])
        }
        Err(error) => {
            tracing::error!(?error, "reading a pokedex failed");
            notice(READ_FAILED)
        }
    }
}

/// Le Pokédex : la progression du Pokédex entier, le filtre et ce qu'il retient, la page, puis les
/// boutons et les menus.
fn panel(dex: &Dex, name: &str) -> Component {
    let (percent, bar) = progress(dex.species, dex.total);
    let mut header = format!(
        "### 📕 Pokédex de {name}\n{bar}\n**{}**/{} espèces ({percent} %) · ✨ **{}** · **{}** \
         captures au total",
        format::number(count(dex.species)),
        format::number(count(dex.total)),
        format::number(count(dex.shinies)),
        format::number(dex.captures),
    );
    // Le filtre se dit, avec ce qu'il retient : la progression du dessus reste celle du Pokédex
    // entier.
    if !dex.filters.is_empty() {
        let _ = write!(
            header,
            "\n🔎 {} : **{}** espèce{}, dont **{}** possédée{}",
            dex.filters.describe(&dex.catalog),
            format::number(count(dex.matching)),
            plural(dex.matching),
            format::number(count(dex.owned_here)),
            plural(dex.owned_here),
        );
    }
    let list = if dex.entries.is_empty() {
        "Aucune espèce ne correspond à ces filtres.".to_owned()
    } else {
        dex.entries.iter().map(line).collect::<Vec<_>>().join("\n")
    };
    // La légende ne s'affiche que sur les pages qui portent un repère : elle n'a rien à expliquer
    // sur les quatre cinquièmes du Pokédex.
    let has = |obtention| dex.entries.iter().any(|entry| entry.obtention == obtention);
    let mut footer = format!("-# Page {}/{}", dex.page.current + 1, dex.page.pages);
    if has(Obtention::Evolution) {
        footer.push_str(" · 🔒 ne s'obtient que par évolution ou par échange");
    }
    if has(Obtention::Egg) {
        footer.push_str(" · 🥚 ne sort que d'un œuf");
    }
    let mut container = ContainerBuilder::new()
        .accent_color(Some(RED))
        .component(TextDisplayBuilder::new(header).build())
        .component(TextDisplayBuilder::new(list).build())
        .component(TextDisplayBuilder::new(footer).build());
    for row in rows(dex) {
        container = container.component(row);
    }
    container.build().into()
}

fn count(value: usize) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

fn plural(count: usize) -> &'static str {
    if count > 1 { "s" } else { "" }
}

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

/// Les pages et les deux bascules, les menus de filtres (celui des générations dès qu'il y en a deux
/// d'ouvertes), puis le classement et les lettres de Zarbi.
fn rows(dex: &Dex) -> Vec<Component> {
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
    let paging = ActionRowBuilder::new()
        .component(
            ButtonBuilder::new(ButtonStyle::Secondary)
                .custom_id(turn(dex.page.previous(), Nav::Previous))
                .label("◀")
                .disabled(single)
                .build(),
        )
        .component(
            ButtonBuilder::new(ButtonStyle::Secondary)
                .custom_id(NOOP)
                .label(format!("{}/{}", dex.page.current + 1, dex.page.pages))
                .disabled(true)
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
        .build()
        .into();
    let mut rows = vec![paging];
    for key in [Key::Rarity, Key::Generation, Key::Type, Key::Obtention] {
        // Une seule génération ouverte : rien à choisir.
        if key == Key::Generation && dex.catalog.choices(key).len() < 2 {
            continue;
        }
        rows.push(select(dex, &code, key));
    }
    let mut more = ActionRowBuilder::new().component(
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
    );
    if dex.unown {
        more = more.component(
            ButtonBuilder::new(ButtonStyle::Secondary)
                .custom_id(
                    Button::Letters {
                        user,
                        filters: &code,
                        page: dex.page.current,
                    }
                    .encode(),
                )
                .label("🔤 Lettres de Zarbi")
                .build(),
        );
    }
    rows.push(more.build().into());
    rows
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
mod tests {
    use pcr_app::pokemon::dex::Entry;
    use pcr_core::{
        config::GameConfig,
        pokemon::{
            dex::{Catalog, Owned, Page},
            species,
            weights::Draw,
        },
    };

    use super::*;

    /// Ce que Discord compte d'un message : ses composants, son texte et ses `custom_id`.
    fn walk(component: &Component, count: &mut usize, text: &mut usize, ids: &mut Vec<String>) {
        *count += 1;
        match component {
            Component::Container(container) => {
                for child in &container.components {
                    walk(child, count, text, ids);
                }
            }
            Component::ActionRow(row) => {
                for child in &row.components {
                    walk(child, count, text, ids);
                }
            }
            Component::Section(section) => {
                for child in &section.components {
                    walk(child, count, text, ids);
                }
                walk(&section.accessory, count, text, ids);
            }
            Component::TextDisplay(display) => *text += display.content.chars().count(),
            Component::Button(button) => ids.extend(button.custom_id.clone()),
            Component::SelectMenu(menu) => ids.push(menu.custom_id.clone()),
            _ => {}
        }
    }

    #[test]
    fn the_fullest_page_fits_in_discord_s_limits() {
        let config = GameConfig::default();
        let draw = Draw::new(&config.pokemon, 2);
        let catalog = Catalog::new(&draw);
        let filters = Filters::decode("r:PEU_COMMUN,g:2,t:Électrik,o:evolution", &catalog);
        let size = config.pokemon.pokedex.page_size;
        let page = Page::of(251, 3, size);
        // Les noms les plus longs, tous possédés en nombre : la page la plus bavarde possible.
        let mut longest: Vec<_> = species::all(2).collect();
        longest.sort_by_key(|species| std::cmp::Reverse(species.name.chars().count()));
        let entries = longest
            .into_iter()
            .take(page.end - page.start)
            .map(|species| Entry {
                species,
                owned: Owned {
                    normal: 12_345,
                    shiny: 1_234,
                },
                obtention: Obtention::Evolution,
            })
            .collect();
        let dex = Dex {
            user: 99_999_999_999_999_999,
            catalog,
            filters,
            total: 251,
            species: 251,
            shinies: 251,
            captures: 9_999_999,
            matching: 251,
            owned_here: 251,
            page,
            entries,
            unown: true,
        };
        let (mut count, mut text, mut ids) = (0, 0, Vec::new());
        walk(
            &panel(&dex, &"W".repeat(32)),
            &mut count,
            &mut text,
            &mut ids,
        );
        assert!(count <= 40, "{count} composants");
        assert!(text <= 4000, "{text} caractères");
        assert!(ids.iter().all(|id| id.chars().count() <= 100), "{ids:?}");
        let mut unique = ids.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(
            unique.len(),
            ids.len(),
            "deux composants partagent un custom_id"
        );
    }
}
