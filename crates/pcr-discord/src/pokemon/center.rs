//! Le Centre Pokémon : le message permanent du salon du Centre, rendu pour le worker des messages
//! publics (type `center`), et ses boutons, qui ouvrent en privé le Pokédex ou l'aventure de celui
//! qui clique. Le texte est propre à la v2 : la v1 n'avait que `/pk`.

use std::fmt::Write as _;

use pcr_app::{App, pokemon::center as cases};
use pcr_core::pokemon::{center::Button, generation};
use twilight_model::channel::message::component::ButtonStyle;
use twilight_util::builder::message::{
    ActionRowBuilder, ButtonBuilder, ContainerBuilder, TextDisplayBuilder,
};

use super::{adventure, dex, fishing, lottery, quests, shop};
use crate::{
    Ctx,
    interactions::Reply,
    public_messages::{RenderFuture, Rendered},
};

/// Le rouge du Pokédex : le Centre est la porte d'entrée du jeu.
const RED: u32 = 0xcc_00_00;

/// Un bouton du Centre, pour celui qui clique ; `channel` : où un échange sera publié.
pub(crate) fn component(ctx: &Ctx, user: i64, button: Button, channel: Option<i64>) -> Reply {
    match button {
        Button::Pokedex => dex::open(ctx, user),
        Button::Adventure => adventure::open(ctx, user, user),
        Button::Lottery => lottery::play(ctx, user),
        Button::Shop => shop::open(ctx, user),
        Button::Fishing => fishing::open(ctx, user),
        Button::Trades => super::trades::open(ctx, user, None, channel),
        Button::Safari => super::safari::offer(ctx, user),
        Button::Quests => quests::open(ctx, user),
    }
}

/// Le Centre, tel que le poste le worker : rien n'y appelle personne.
pub(crate) fn render(app: &App, _entity: i64) -> RenderFuture<'_> {
    Box::pin(async move {
        let view = cases::view(app);
        let mut text = "### 🏥 Centre Pokémon\nBienvenue au Centre Pokémon !".to_owned();
        if let Some(channel) = view.spawn_channel {
            let _ = write!(
                text,
                " Les Pokémon sauvages apparaissent dans <#{channel}>, au fil des messages du \
                 serveur."
            );
        }
        text.push_str(
            "\nTout ce qui ne regarde que toi s'ouvre ici, en privé :\n\
             📕 **Pokédex** : ta collection et ses filtres, le classement des dresseurs, les \
             lettres de Zarbi.\n\
             🧭 **Mon aventure** : ta boîte, la fiche de chacun de tes Pokémon (verrou, surnom, \
             revente), ton sac, ton starter de génération.\n\
             🎰 **Loterie** : un tirage par jour, un lot ou rien.\n\
             📜 **Quêtes** : les défis du jour et de la semaine, récompensés en objets.\n\
             🛒 **Boutique** : les balls spéciales, à partir de la 2ᵉ génération.\n\
             🤝 **Échanges** : prépare une offre, pour un dresseur ou ouverte à tous.\n\
             🏕️ **Parc safari** : reprends ta visite, ou achète une entrée entre deux parcs.\n",
        );
        let _ = write!(
            text,
            "🎣 **Pêcher** : lance ta ligne, un Pokémon rien que pour toi, à partir de la {} \
             génération.\n\
             -# `/pokedex` et `/pokemon` les ouvrent aussi, partout sur le serveur.",
            generation::ordinal(app.game_config().pokemon.fishing.generation)
        );
        let button = |target: Button, label: &str| {
            ButtonBuilder::new(ButtonStyle::Primary)
                .custom_id(target.encode())
                .label(label)
                .build()
        };
        let row = ActionRowBuilder::new()
            .component(button(Button::Pokedex, "📕 Pokédex"))
            .component(button(Button::Adventure, "🧭 Mon aventure"))
            .component(button(Button::Lottery, "🎰 Loterie"))
            .component(button(Button::Shop, "🛒 Boutique"))
            .component(button(Button::Fishing, "🎣 Pêcher"));
        // Cinq boutons par rangée au plus : les échanges, le parc, les quêtes et le lien du site passent à la suivante.
        let mut second = ActionRowBuilder::new()
            .component(button(Button::Trades, "🤝 Échanges"))
            .component(button(Button::Safari, "🏕️ Parc safari"))
            .component(button(Button::Quests, "📜 Quêtes"));
        if let Some(site) = &view.site {
            second = second.component(adventure::site_button(site));
        }
        let container = ContainerBuilder::new()
            .accent_color(Some(RED))
            .component(TextDisplayBuilder::new(text).build())
            .component(row.build())
            .component(second.build());
        Ok(Some(Rendered {
            components: vec![container.build().into()],
            ping_roles: Vec::new(),
            ping_users: Vec::new(),
            embeds: Vec::new(),
            content: None,
        }))
    })
}
