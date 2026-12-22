//! Le jeu Pokémon côté Discord : le message public des apparitions (`spawn`, boutons `poke_*` de la
//! v1), celui des objets au sol (`drop`), les panneaux de lancer (`throw`), la fiche d'une espèce
//! (`sheet`), le Centre Pokémon (`center`, message permanent) et les panneaux du jeu (`pk:`) : le
//! Pokédex (`dex`), Mon aventure (`adventure`), la boîte et la fiche d'un Pokémon (`pc`), le sac
//! (`bag`), la revente (`sell`), la loterie (`lottery`), la boutique (`shop`), la pêche (`fishing`)
//! le starter de génération (`starter`), l'évolution (`evolution`), les œufs (`eggs`), les quêtes (`quests`), les doublons (`duplicates`), la comparaison (`compare`), les offres d'échange (`trades`) et le parc safari (`safari`).

pub(crate) mod adventure;
pub(crate) mod bag;
pub(crate) mod center;
pub(crate) mod charms;
pub(crate) mod compare;
pub(crate) mod dex;
pub(crate) mod drop;
pub(crate) mod duplicates;
pub(crate) mod eggs;
pub(crate) mod evolution;
pub(crate) mod fishing;
pub(crate) mod lottery;
pub(crate) mod pc;
pub(crate) mod quests;
pub(crate) mod safari;
pub(crate) mod season;
pub(crate) mod sell;
pub(crate) mod sheet;
pub(crate) mod shop;
pub(crate) mod showcase;
pub(crate) mod spawn;
pub(crate) mod starter;
pub(crate) mod throw;
pub(crate) mod trades;

use pcr_app::{error::UseCaseError, pokemon::sheet as sheets};
use pcr_core::pokemon::{
    adventure::Button as Adventure,
    center::Button as Center,
    compare::Button as Compare,
    duplicates::Button as Duplicates,
    eggs::Button as Eggs,
    evolution::Button as Evolution,
    fishing::Button as Fishing,
    pc::Button as Pc,
    quests::Button as Quests,
    sell::Button as Sell,
    shop::Button as Shop,
    spawn::Button,
    starter::Button as Starter,
    throw::{Button as Panel, Promise},
    trades::draft::Button as Draft,
};
use twilight_model::application::interaction::{
    Interaction, InteractionData, message_component::MessageComponentInteractionData,
    modal::ModalInteractionData,
};

use crate::{
    Ctx,
    commands::solde,
    interactions::{EXPIRED, Edit, Reply},
    ui,
};
use throw::From;

/// Le préfixe des boutons du jeu posés par la v1 (messages publics et panneaux de lancer).
pub const PREFIX: &str = "poke_";
/// Le préfixe des panneaux du jeu : ceux de `/pk`, éphémères, ne se relisent pas et répondent
/// « panneau expiré ».
pub use pcr_core::pokemon::dex::PREFIX as PANEL_PREFIX;
/// L'erreur générique de la v1, commune aux boutons du jeu.
const READ_FAILED: &str = "❌ Erreur base de données.";

/// Un bouton `poke_*` : celui d'une annonce, d'un objet au sol ou d'un panneau de lancer.
pub async fn component(ctx: &Ctx, interaction: &Interaction, custom_id: &str) -> Reply {
    let Some(user) = interaction.author_id() else {
        return ui::ephemeral_text(EXPIRED).into();
    };
    if let Some(button) = pcr_core::pokemon::safari::Button::parse(custom_id) {
        return safari::component(ctx, interaction, button);
    }
    let user = crate::id(user.get());
    if pcr_core::pokemon::showcase::Button::parse(custom_id)
        == Some(pcr_core::pokemon::showcase::Button::Share)
    {
        return showcase::share(ctx, interaction, user).await;
    }
    if let Some(button) = pcr_core::pokemon::trades::Button::parse(custom_id) {
        let values = match &interaction.data {
            Some(InteractionData::MessageComponent(data)) => data.values.as_slice(),
            _ => &[],
        };
        let channel = channel_of(ctx, interaction);
        return trades::component(ctx, user, button, values, channel).await;
    }
    if let Some(button) = pcr_core::pokemon::drop::Button::parse(custom_id) {
        return drop::pick(ctx, user, button.drop).await;
    }
    if let Some(button) = Button::parse(custom_id) {
        return match button {
            Button::Info { spawn } => info(ctx, user, spawn),
            Button::Throw { spawn, ball } => throw::throw(
                ctx,
                interaction,
                user,
                spawn,
                ball,
                Promise::Unspecified,
                From::Announcement,
            ),
            Button::Special { spawn } => {
                throw::special(ctx, interaction, user, spawn, From::Announcement)
            }
        };
    }
    match Panel::parse(custom_id) {
        Some(Panel::Rethrow { spawn, ball, item }) => {
            // Annoncée offerte, la ball ne se paie jamais en points.
            let promise = if item {
                Promise::Offered
            } else {
                Promise::Unspecified
            };
            throw::throw(ctx, interaction, user, spawn, ball, promise, From::Panel)
        }
        // La ball garantie se reconnaît à la config, pas à sa clé.
        Some(Panel::MasterOk { spawn, promise }) => {
            let config = ctx.app.game_config();
            match pcr_core::pokemon::throw::guaranteed(&config.pokemon) {
                Some((key, _)) => {
                    throw::throw(ctx, interaction, user, spawn, key, promise, From::Panel)
                }
                None => ui::ephemeral_text(EXPIRED).into(),
            }
        }
        Some(Panel::Respecial { spawn }) => {
            throw::special(ctx, interaction, user, spawn, From::Panel)
        }
        Some(Panel::Reback { spawn }) => throw::back(ctx, user, Some(spawn), "Choisis ta ball."),
        Some(Panel::Master { spawn }) => {
            throw::master(ctx, interaction, user, spawn, From::Announcement)
        }
        Some(Panel::Remaster { spawn }) => {
            throw::master(ctx, interaction, user, spawn, From::Panel)
        }
        Some(Panel::MasterCancel { spawn }) => {
            throw::back(ctx, user, spawn, "Annulé, tes points sont intacts.")
        }
        // Un bouton d'une version précédente, ou d'une fonctionnalité pas encore portée.
        None => ui::ephemeral_text(EXPIRED).into(),
    }
}

/// Un bouton ou un menu d'un panneau du jeu (`pk:`) ou du Centre. Ce qui change une boîte (verrou,
/// surnom) vise toujours celle de celui qui clique ; le reste se regarde chez n'importe qui.
pub async fn panel(
    ctx: &Ctx,
    interaction: &Interaction,
    component: &MessageComponentInteractionData,
) -> Reply {
    let id = component.custom_id.as_str();
    if let Some(button) = pcr_core::pokemon::dex::Button::parse(id) {
        return dex::component(ctx, button, &component.values);
    }
    let Some(viewer) = interaction.author_id() else {
        return ui::ephemeral_text(EXPIRED).into();
    };
    let viewer = crate::id(viewer.get());
    let channel = channel_of(ctx, interaction);
    if let Some(button) = Center::parse(id) {
        return center::component(ctx, viewer, button, channel);
    }
    if let Some(button) = Draft::parse(id) {
        return trades::draft_component(ctx, viewer, button, component, channel);
    }
    if let Some(button) = Adventure::parse(id) {
        return match button {
            Adventure::Home { user } => adventure::home(ctx, viewer, user),
            Adventure::Bag { user } => bag::show(ctx, viewer, user),
            Adventure::Pokedex { user } => dex::open(ctx, user),
        };
    }
    if let Some(button) = Sell::parse(id) {
        return sell::component(ctx, viewer, button, &component.values);
    }
    if let Some(button) = Evolution::parse(id) {
        return evolution::component(ctx, viewer, button);
    }
    if let Some(button) = Compare::parse(id) {
        return compare::component(ctx, viewer, button, &component.values, channel);
    }
    if let Some(button) = Duplicates::parse(id) {
        return duplicates::component(ctx, viewer, button, &component.values);
    }
    if let Some(button) = Eggs::parse(id) {
        return eggs::component(ctx, viewer, button, &component.values);
    }
    if let Some(button) = Fishing::parse(id) {
        return match button {
            Fishing::Cast { rod } => fishing::cast(ctx, viewer, rod),
            Fishing::Resume => fishing::resume(ctx, viewer),
        };
    }
    if let Some(button) = Starter::parse(id) {
        return match button {
            Starter::Status => starter::status(ctx, viewer),
            Starter::Pick { species } => starter::pick(ctx, viewer, species),
            Starter::Confirm { species } => starter::confirm(ctx, viewer, species),
        };
    }
    if let Some(button) = pcr_core::pokemon::showcase::Button::parse(id) {
        return showcase::component(ctx, viewer, button, &component.values);
    }
    if let Some(Quests::Claim) = Quests::parse(id) {
        return quests::claim(ctx, viewer);
    }
    if let Some(button) = Shop::parse(id) {
        return match button {
            Shop::Buy { ball } => shop::buy_form(ball),
            Shop::BuyForm { .. } => ui::ephemeral_text(EXPIRED).into(),
        };
    }
    box_component(ctx, viewer, component).await
}

/// Un bouton ou un menu de la boîte et de la fiche d'un individu (`pk:box…`, `pk:lock`, `pk:nick`).
async fn box_component(
    ctx: &Ctx,
    viewer: i64,
    component: &MessageComponentInteractionData,
) -> Reply {
    let id = component.custom_id.as_str();
    let from = |species, page| pc::individual::From { species, page };
    match Pc::parse(id) {
        Some(Pc::Page {
            user,
            species,
            page,
            ..
        }) => pc::show(ctx, viewer, user, species, page),
        Some(Pc::Pick {
            user,
            species,
            page,
        }) => match component
            .values
            .first()
            .and_then(|value| value.parse().ok())
        {
            Some(pokemon) => pc::individual::open(ctx, viewer, user, pokemon, from(species, page)),
            None => ui::ephemeral_text(EXPIRED).into(),
        },
        Some(Pc::Individual {
            user,
            pokemon,
            species,
            page,
        }) => pc::individual::open(ctx, viewer, user, pokemon, from(species, page)),
        Some(Pc::Filter { user }) => pc::filter_form(user),
        Some(Pc::Select { species, page }) => {
            pc::many::chosen(ctx, viewer, species, page, &component.values)
        }
        Some(Pc::Many {
            act,
            species,
            page,
            mask,
            check,
        }) => pc::many::act(ctx, viewer, act, species, page, mask, check),
        Some(Pc::Lock {
            pokemon,
            species,
            page,
        }) => pc::individual::lock(ctx, viewer, pokemon, from(species, page)),
        Some(Pc::Rename {
            pokemon,
            species,
            page,
        }) => pc::individual::rename_form(ctx, viewer, pokemon, from(species, page)).await,
        // Les modales n'arrivent jamais d'un bouton ; un autre id vient d'un panneau périmé.
        Some(Pc::FilterForm { .. } | Pc::RenameForm { .. }) | None => {
            ui::ephemeral_text(EXPIRED).into()
        }
    }
}

/// Où part ce qu'un clic publie (offre d'échange, vitrine, safari) : le salon du clic, sauf le
/// salon du Centre, réservé à son message permanent (demande du mainteneur) : tout ce qui y naîtrait
/// part dans le salon des apparitions, que le bot écrit déjà.
pub(crate) fn channel_of(ctx: &Ctx, interaction: &Interaction) -> Option<i64> {
    let clicked = interaction
        .channel
        .as_ref()
        .map(|channel| channel.id.get())?;
    let discord = &ctx.app.instance.discord;
    match (
        discord.pokemon_center_channel_id,
        discord.pokemon_channel_id,
    ) {
        (Some(center), Some(spawns)) if clicked == center => Some(crate::id(spawns)),
        _ => Some(crate::id(clicked)),
    }
}

/// Vrai quand le clic vient du salon du Centre et que sa publication est détournée vers les
/// apparitions : le contrôle des droits sur le salon du clic ne s'applique alors pas.
pub(crate) fn redirected(ctx: &Ctx, interaction: &Interaction) -> bool {
    let clicked = interaction.channel.as_ref().map(|channel| channel.id.get());
    channel_of(ctx, interaction).and_then(|channel| u64::try_from(channel).ok()) != clicked
}

/// Une modale d'un panneau du jeu envoyée : l'espèce qui filtre une boîte, un surnom, la quantité
/// d'un objet à revendre ou de balls à acheter.
pub fn modal(ctx: &Ctx, interaction: &Interaction, data: &ModalInteractionData) -> Reply {
    let Some(viewer) = interaction.author_id() else {
        return ui::ephemeral_text(EXPIRED).into();
    };
    let viewer = crate::id(viewer.get());
    let quantity = || ui::modal_field(&data.components, sell::QUANTITY_FIELD);
    if let Some(Sell::ItemForm { key }) = Sell::parse(&data.custom_id) {
        return sell::item_sold(ctx, viewer, key.to_owned(), &quantity());
    }
    if let Some(Duplicates::LotForm {
        species,
        page,
        keep,
    }) = Duplicates::parse(&data.custom_id)
    {
        return duplicates::lot_sold(ctx, viewer, species, page, keep, &quantity());
    }
    if let Some(button) = Draft::parse(&data.custom_id) {
        return trades::draft_modal(ctx, viewer, button, data);
    }
    if let Some(Shop::BuyForm { ball }) = Shop::parse(&data.custom_id) {
        return shop::bought(ctx, viewer, ball.to_owned(), &quantity());
    }
    match Pc::parse(&data.custom_id) {
        Some(Pc::FilterForm { user }) => {
            let typed = ui::modal_field(&data.components, pc::SPECIES_FIELD);
            pc::filtered(ctx, viewer, user, typed)
        }
        Some(Pc::RenameForm {
            pokemon,
            species,
            page,
        }) => {
            let typed = ui::modal_field(&data.components, pc::individual::NICKNAME_FIELD);
            let from = pc::individual::From { species, page };
            pc::individual::renamed(ctx, viewer, pokemon, from, typed)
        }
        _ => ui::ephemeral_text(EXPIRED).into(),
    }
}

/// « Infos du Pokémon » : la fiche de l'espèce, pour celui qui clique, suivie de son solde et de
/// ses balls en poche (l'autre question qu'on se pose devant une apparition).
fn info(ctx: &Ctx, user: i64, spawn: i64) -> Reply {
    let app = ctx.app.clone();
    Reply::later(true, async move {
        let info = match sheets::for_spawn(&app, user, spawn).await {
            Ok(info) => info,
            Err(UseCaseError::Refused(refusal)) => {
                return Ok(Edit::Text(refusal.text().to_owned()));
            }
            Err(UseCaseError::Db(error)) => {
                tracing::error!(?error, "reading a species sheet failed");
                return Ok(Edit::Text(READ_FAILED.to_owned()));
            }
        };
        let config = app.game_config();
        let mut panels = vec![sheet::panel(&config, &info.sheet, sheet::Owner::Reader)];
        // Un solde illisible n'est pas affiché : mieux vaut aucun solde qu'un solde faux.
        if let Some(balance) = info.balance {
            panels.push(solde::panel(&solde::Wallet {
                title: "Ton solde".to_owned(),
                avatar: None,
                points: balance,
                next_points: None,
                lottery: false,
                quests: 0,
                balls: info.balls.as_deref(),
            }));
        }
        Ok(Edit::Panel(panels))
    })
}
