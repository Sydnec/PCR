//! `/revendre pokemon|objet` (`/pk revendre` en v1, retour demandé par le mainteneur après la 2.0).
//! Sans rien choisir : les doublons (revente en lot) ou le sac, les panneaux de Mon aventure. Avec
//! l'espèce ou l'objet (autocomplétion) : la vente se fait aussitôt, réponse privée. Sans individu
//! précis, les normaux les moins précieux partent : un shiny se choisit, il ne part jamais dans le lot.

use pcr_app::{
    error::UseCaseError,
    pokemon::{bag as bag_cases, duplicates as duplicate_cases, sell as cases, trades::draft},
};
use pcr_core::pokemon::{sell as rules, species};
use twilight_interactions::command::{CommandInputData, CommandModel, CreateCommand};
use twilight_model::application::{
    command::CommandOptionChoice,
    interaction::{Interaction, application_command::CommandData},
};

use super::options::{self, MAX_CHOICES, choice};
use crate::{
    Ctx,
    interactions::{EXPIRED, Edit, Reply},
    pokemon::{bag, duplicates},
    ui,
};

/// La valeur d'une ligne d'aide : choisie, elle est refusée.
const HINT_VALUE: &str = "hint";
/// Les individus lus pour l'option `individu`.
const INDIVIDUALS: i64 = 50;

#[derive(Debug, CommandModel, CreateCommand)]
#[command(
    name = "revendre",
    desc = "Revend ce que tu as en trop contre des points"
)]
pub enum RevendreCommand {
    #[command(name = "pokemon")]
    Pokemon(PokemonCommand),
    #[command(name = "objet")]
    Objet(ObjetCommand),
}

#[derive(Debug, CommandModel, CreateCommand)]
#[command(
    name = "pokemon",
    desc = "Revend des Pokémon — un de chaque espèce est toujours conservé"
)]
pub struct PokemonCommand {
    #[command(
        desc = "L'espèce à revendre (vide : tes doublons)",
        autocomplete = true
    )]
    pub espece: Option<String>,
    #[command(
        desc = "Un Pokémon précis — sans lui, les normaux les moins précieux partent",
        autocomplete = true
    )]
    pub individu: Option<String>,
    #[command(
        desc = "Combien en revendre, sans individu précis (1 par défaut)",
        min_value = 1
    )]
    pub quantite: Option<i64>,
}

#[derive(Debug, CommandModel, CreateCommand)]
#[command(name = "objet", desc = "Revend un objet de ton inventaire")]
pub struct ObjetCommand {
    #[command(desc = "L'objet à revendre (vide : ton sac)", autocomplete = true)]
    pub objet: Option<String>,
    #[command(desc = "Combien en revendre (1 par défaut)", min_value = 1)]
    pub quantite: Option<i64>,
}

/// Ce que la commande vend.
enum Sale {
    Individual(i64),
    Group { species: u16, quantity: i64 },
    Item { key: String, quantity: i64 },
}

pub fn run(ctx: &Ctx, interaction: &Interaction, data: &CommandData) -> Reply {
    let Some(user) = interaction.author_id() else {
        return ui::ephemeral_text(EXPIRED).into();
    };
    let Ok(command) = RevendreCommand::from_interaction(CommandInputData::from(data.clone()))
    else {
        return ui::ephemeral_text(EXPIRED).into();
    };
    let user = crate::id(user.get());
    let picked = |value: &str| value != HINT_VALUE;
    let sale = match command {
        RevendreCommand::Pokemon(PokemonCommand {
            espece: None,
            individu: None,
            ..
        }) => {
            let ctx = ctx.clone();
            return Reply::later(true, async move {
                Ok(duplicates::trainer(&ctx, user, user, 0, false).await)
            });
        }
        RevendreCommand::Objet(ObjetCommand { objet: None, .. }) => {
            let ctx = ctx.clone();
            return Reply::later(true, async move { Ok(bag::edit(&ctx, user, user).await) });
        }
        RevendreCommand::Pokemon(PokemonCommand {
            individu: Some(individu),
            ..
        }) => match individu.parse() {
            Ok(id) if picked(&individu) => Sale::Individual(id),
            _ => return ui::ephemeral_text(rules::PICK_FROM_LIST).into(),
        },
        RevendreCommand::Pokemon(PokemonCommand {
            espece: Some(espece),
            quantite,
            ..
        }) => match espece.parse().ok().and_then(species::get) {
            Some(species) => Sale::Group {
                species: species.id,
                quantity: quantite.unwrap_or(1),
            },
            None => return ui::ephemeral_text(rules::PICK_FROM_LIST).into(),
        },
        RevendreCommand::Objet(ObjetCommand {
            objet: Some(objet),
            quantite,
        }) => {
            if !picked(&objet) {
                return ui::ephemeral_text(rules::PICK_FROM_LIST).into();
            }
            Sale::Item {
                key: objet,
                quantity: quantite.unwrap_or(1),
            }
        }
    };
    let ctx = ctx.clone();
    Reply::later(true, async move {
        let app = &ctx.app;
        let sold = match sale {
            Sale::Individual(id) => cases::individual(app, user, id).await,
            Sale::Group { species, quantity } => cases::group(app, user, species, quantity).await,
            Sale::Item { key, quantity } => cases::item(app, user, &key, quantity).await,
        };
        Ok(Edit::Text(match sold {
            Ok(sold) => rules::sold(&sold.what, sold.points),
            Err(UseCaseError::Refused(refusal)) => refusal.text().to_owned(),
            Err(UseCaseError::Db(error)) => {
                tracing::error!(?error, "a sell command failed");
                rules::FAILED.to_owned()
            }
        }))
    })
}

/// Les propositions de l'option en cours de saisie.
pub async fn autocomplete(
    ctx: &Ctx,
    interaction: &Interaction,
    data: &CommandData,
) -> Vec<CommandOptionChoice> {
    let Some(user) = interaction.author_id().map(|id| crate::id(id.get())) else {
        return Vec::new();
    };
    let options = options::flat(data);
    let Some((name, typed)) = options::focused(options) else {
        return Vec::new();
    };
    let needle = typed.to_lowercase();
    let keep = |label: &str| needle.is_empty() || label.to_lowercase().contains(&needle);
    let choices: Vec<CommandOptionChoice> = match name {
        "espece" => duplicate_cases::trainer(&ctx.app, user, false)
            .await
            .map(|trainer| trainer.lots)
            .unwrap_or_default()
            .into_iter()
            .map(|lot| {
                (
                    rules::species_choice(lot.species.name, lot.spare, lot.unit),
                    lot.species.id.to_string(),
                )
            })
            .filter(|(label, _)| keep(label))
            .map(|(label, value)| choice(&label, value))
            .collect(),
        "individu" => {
            // Second temps : un individu de l'espèce choisie, qui se revend, ni verrouillé ni le
            // dernier de son espèce.
            let Some(species) = options::string(options, "espece")
                .and_then(|value| value.parse().ok())
                .and_then(species::get)
            else {
                return vec![choice(rules::PICK_SPECIES_FIRST, HINT_VALUE.to_owned())];
            };
            let config = ctx.app.game_config();
            let creatures = draft::free_individuals(&ctx.app, user, species.id, INDIVIDUALS)
                .await
                .unwrap_or_default();
            let sellable: Vec<_> = creatures
                .into_iter()
                .filter(|creature| {
                    rules::pokemon_price(&config.pokemon, species, creature.shiny) > 0
                })
                .collect();
            super::echange::creature_choices(&sellable, typed)
        }
        "objet" => bag_cases::view(&ctx.app, user)
            .await
            .map(|bag| bag.items)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|item| {
                let known = item.known?;
                let unit = i64::from(known.sell_value);
                (unit > 0).then(|| (rules::item_choice(&known.label, item.count, unit), item.key))
            })
            .filter(|(label, _)| keep(label))
            .map(|(label, value)| choice(&label, value))
            .collect(),
        _ => return Vec::new(),
    };
    if choices.is_empty() {
        return vec![choice(rules::NOTHING_TO_SELL, HINT_VALUE.to_owned())];
    }
    choices.into_iter().take(MAX_CHOICES).collect()
}
