//! `/pokedex [espece] [membre]` et le clic droit › Pokédex sur un membre : le Pokédex d'un dresseur
//! (`pokemon::dex`), ou la fiche d'une espèce lue dans sa collection (`pokemon::sheet`), suivie de
//! ses lettres pour Zarbi. Remplace `/pk pokedex`, `/pk info`, `/pk classement` et `/pk zarbis`.
//! Réponses privées.

use pcr_app::{error::UseCaseError, pokemon::sheet as sheets};
use pcr_core::pokemon::{display::dex_number, species};
use twilight_interactions::command::{CommandInputData, CommandModel, CreateCommand};
use twilight_model::{
    application::{
        command::{Command, CommandOptionChoice, CommandOptionChoiceValue, CommandType},
        interaction::{
            Interaction,
            application_command::{CommandData, CommandOptionValue},
        },
    },
    user::User,
};
use twilight_util::builder::command::CommandBuilder;

use crate::{
    Ctx,
    interactions::{EXPIRED, Edit, Reply},
    pokemon::{dex, dex::letters, sheet},
    ui,
};

/// Le nom de la commande de clic droit, celui qu'affiche le menu Applications.
pub const USER_COMMAND: &str = "Pokédex";
/// Les propositions d'une autocomplétion, au plus (limite Discord).
const MAX_CHOICES: usize = 25;
/// L'erreur générique de la v1, commune aux boutons du jeu.
const READ_FAILED: &str = "❌ Erreur base de données.";

#[derive(Debug, CommandModel, CreateCommand)]
#[command(
    name = "pokedex",
    desc = "Le Pokédex d'un dresseur, ou la fiche d'un Pokémon"
)]
pub struct PokedexCommand {
    #[command(desc = "Le Pokémon à consulter", autocomplete = true)]
    pub espece: Option<String>,
    #[command(desc = "Le dresseur dont vous voulez voir le Pokédex")]
    pub membre: Option<User>,
}

/// Le clic droit › Pokédex (une commande de membre n'a pas de description).
pub fn user_command() -> Command {
    CommandBuilder::new(USER_COMMAND, "", CommandType::User).build()
}

pub fn run(ctx: &Ctx, interaction: &Interaction, data: &CommandData) -> Reply {
    let command = PokedexCommand::from_interaction(CommandInputData::from(data.clone())).ok();
    let (espece, membre) = command.map_or((None, None), |command| (command.espece, command.membre));
    let Some(reader) = interaction.author_id() else {
        return ui::ephemeral_text(EXPIRED).into();
    };
    let reader = crate::id(reader.get());
    let target = membre.map_or(reader, |user| crate::id(user.id.get()));
    match espece {
        None => dex::open(ctx, target),
        Some(query) => species_sheet(ctx, reader, target, query),
    }
}

/// Le clic droit › Pokédex : le Pokédex du membre visé.
pub fn user(ctx: &Ctx, data: &CommandData) -> Reply {
    match data.target_id {
        Some(target) => dex::open(ctx, crate::id(target.get())),
        None => ui::ephemeral_text(EXPIRED).into(),
    }
}

/// La fiche de l'espèce saisie, lue dans la collection de `target` ; pour Zarbi, ses lettres
/// suivent. Une lecture ratée des lettres les omet, plutôt que de les dire toutes manquantes.
fn species_sheet(ctx: &Ctx, reader: i64, target: i64, query: String) -> Reply {
    let ctx = ctx.clone();
    Reply::later(true, async move {
        let sheet = match sheets::for_species(&ctx.app, target, &query).await {
            Ok(sheet) => sheet,
            Err(UseCaseError::Refused(refusal)) => {
                return Ok(Edit::Text(refusal.text().to_owned()));
            }
            Err(UseCaseError::Db(error)) => {
                tracing::error!(?error, "reading a species sheet failed");
                return Ok(Edit::Text(READ_FAILED.to_owned()));
            }
        };
        // Zarbi n'a qu'une entrée de Pokédex : ses lettres suivent sa fiche.
        let unown = species::unown().is_some_and(|unown| unown.id == sheet.species.id);
        let name = if target != reader || unown {
            Some(dex::trainer_name(&ctx, target).await)
        } else {
            None
        };
        let owner = match &name {
            Some(name) if target != reader => sheet::Owner::Other(name),
            _ => sheet::Owner::Reader,
        };
        let config = ctx.app.game_config();
        let mut panels = vec![sheet::panel(&config, &sheet, owner)];
        // Ce qu'on se demande avant un échange : qui l'a en trop, et à qui il manque.
        panels.push(
            twilight_util::builder::message::ActionRowBuilder::new()
                .component(crate::pokemon::duplicates::species_button(sheet.species.id))
                .component(crate::pokemon::compare::needers_button(sheet.species.id))
                .build()
                .into(),
        );
        if let (true, Some(name)) = (unown, &name) {
            match pcr_app::pokemon::dex::letters(&ctx.app, target).await {
                Ok(found) => panels.push(letters::panel(&ctx.app, &found, name)),
                Err(error) => tracing::warn!(?error, "reading unown letters for a sheet failed"),
            }
        }
        Ok(Edit::Panel(panels))
    })
}

/// Les espèces jouables dont le nom contient la saisie, dans l'ordre du Pokédex.
pub fn autocomplete(ctx: &Ctx, data: &CommandData) -> Vec<CommandOptionChoice> {
    let Some(typed) = data.options.iter().find_map(|option| match &option.value {
        CommandOptionValue::Focused(typed, _) if option.name == "espece" => Some(typed.as_str()),
        _ => None,
    }) else {
        return Vec::new();
    };
    species::search(typed, pcr_app::pokemon::generation(&ctx.app))
        .take(MAX_CHOICES)
        .map(|species| CommandOptionChoice {
            name: format!("{} {}", dex_number(species), species.name),
            name_localizations: None,
            value: CommandOptionChoiceValue::String(species.id.to_string()),
        })
        .collect()
}
