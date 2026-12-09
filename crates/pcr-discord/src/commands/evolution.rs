//! `/evolution espece [individu]` (`/pk evolution` en v1, retour demandé par le mainteneur après la
//! 2.0) : l'écran ✨ Évoluer de la fiche, en privé. Sans individu, le bot désigne celui qui évolue ;
//! l'écran le nomme, avec son retour à la fiche.

use pcr_app::pokemon::evolution::command as cases;
use pcr_core::pokemon::{evolution::command as text, species};
use twilight_interactions::command::{CommandInputData, CommandModel, CreateCommand};
use twilight_model::application::{
    command::CommandOptionChoice,
    interaction::{Interaction, application_command::CommandData},
};

use super::options::{self, MAX_CHOICES, choice};
use crate::{
    Ctx,
    interactions::{EXPIRED, Reply},
    pokemon::evolution,
    ui,
};

/// La valeur d'une ligne d'aide : choisie, elle est refusée.
const HINT_VALUE: &str = "hint";

#[derive(Debug, CommandModel, CreateCommand)]
#[command(
    name = "evolution",
    desc = "Fait évoluer un de tes Pokémon en sacrifiant d'autres exemplaires"
)]
pub struct EvolutionCommand {
    #[command(desc = "L'espèce à faire évoluer", autocomplete = true)]
    pub espece: String,
    #[command(
        desc = "Un Pokémon précis (échangé : évolution d'échange gratuite) — sinon le bot choisit",
        autocomplete = true
    )]
    pub individu: Option<String>,
}

pub fn run(ctx: &Ctx, interaction: &Interaction, data: &CommandData) -> Reply {
    let Some(user) = interaction.author_id() else {
        return ui::ephemeral_text(EXPIRED).into();
    };
    let Ok(command) = EvolutionCommand::from_interaction(CommandInputData::from(data.clone()))
    else {
        return ui::ephemeral_text(EXPIRED).into();
    };
    let refuse = |said: &str| ui::ephemeral_text(pcr_core::pokemon::evolution::refused(said));
    let Some(species) = command.espece.parse().ok().and_then(species::get) else {
        return refuse(text::PICK_SPECIES).into();
    };
    let chosen = match command.individu {
        None => None,
        Some(value) => match value.parse() {
            Ok(id) if value != HINT_VALUE => Some(id),
            _ => return refuse(&text::pick_individual(species.name)).into(),
        },
    };
    let user = crate::id(user.get());
    let ctx = ctx.clone();
    Reply::later(true, async move {
        Ok(
            match cases::evolver(&ctx.app, user, species, chosen).await {
                Ok(pokemon) => evolution::command_screen(&ctx, user, pokemon).await,
                Err(error) => evolution::text(error),
            },
        )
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
    let hint = |said: &str| vec![choice(said, HINT_VALUE.to_owned())];
    match name {
        "espece" => {
            let needle = typed.to_lowercase();
            let choices: Vec<_> = cases::evolvable(&ctx.app, user)
                .await
                .unwrap_or_default()
                .into_iter()
                .map(|owned| {
                    let label =
                        text::species_choice(owned.species.name, owned.total, owned.shinies);
                    (label, owned.species.id.to_string())
                })
                .filter(|(label, _)| needle.is_empty() || label.to_lowercase().contains(&needle))
                .take(MAX_CHOICES)
                .map(|(label, value)| choice(&label, value))
                .collect();
            if choices.is_empty() {
                return hint(text::NOTHING_TO_EVOLVE);
            }
            choices
        }
        "individu" => {
            // Second temps : un individu de l'espèce choisie, jamais le dernier, qui reste.
            let Some(species) = options::string(options, "espece")
                .and_then(|value| value.parse().ok())
                .and_then(species::get)
            else {
                return hint(text::PICK_SPECIES_FIRST);
            };
            let creatures = cases::individuals(&ctx.app, user, species.id)
                .await
                .unwrap_or_default();
            let choices = super::echange::creature_choices(&creatures, typed);
            if choices.is_empty() {
                return hint(&text::always_one_left(species.name));
            }
            choices
        }
        _ => Vec::new(),
    }
}
