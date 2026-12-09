//! `/pk` : les commandes du jeu Pokémon regroupées comme en v1, à la demande du mainteneur après la
//! 2.0. Chaque sous-commande ouvre en privé un panneau qui existe déjà (Centre, Mon aventure,
//! doublons, comparaison) ou agit comme en v1 ; `/pokemon`, `/pokedex` et `/zarbi(s)` restent à part.

use pcr_app::pokemon::fishing as fishing_cases;
use pcr_core::pokemon::fishing as fishing_rules;
use twilight_interactions::command::{CommandInputData, CommandModel, CreateCommand};
use twilight_model::{
    application::{
        command::CommandOptionChoice,
        interaction::{Interaction, application_command::CommandData},
    },
    user::User,
};

use super::{
    echange::{self, EchangeCommand},
    evolution::{self, EvolutionCommand},
    loterie::{self, LoterieCommand},
    options::{self, MAX_CHOICES, choice},
    revendre::{self, RevendreCommand},
};
use crate::{
    Ctx,
    interactions::{EXPIRED, Reply},
    pokemon::{bag, compare, duplicates, fishing, safari},
    ui,
};

/// La valeur d'une ligne d'aide : choisie, elle est refusée.
const HINT_VALUE: &str = "hint";

#[derive(Debug, CommandModel, CreateCommand)]
#[command(
    name = "pk",
    desc = "Le jeu Pokémon : safari, revente, évolutions, sac, doublons, échanges, pêche…"
)]
pub enum PkCommand {
    #[command(name = "safari")]
    Safari(SafariCommand),
    #[command(name = "revendre")]
    Revendre(RevendreCommand),
    #[command(name = "evolution")]
    Evolution(EvolutionCommand),
    #[command(name = "inventaire")]
    Inventaire(InventaireCommand),
    #[command(name = "comparer")]
    Comparer(ComparerCommand),
    #[command(name = "doublons")]
    Doublons(DoublonsCommand),
    #[command(name = "pecher")]
    Pecher(PecherCommand),
    #[command(name = "echange")]
    Echange(EchangeCommand),
    #[command(name = "loterie")]
    Loterie(LoterieCommand),
}

#[derive(Debug, CommandModel, CreateCommand)]
#[command(
    name = "safari",
    desc = "Le parc safari : ta visite en cours, ou l'entrée du parc"
)]
pub struct SafariCommand;

#[derive(Debug, CommandModel, CreateCommand)]
#[command(
    name = "inventaire",
    desc = "Affiche les objets que tu as trouvés (et revends-les depuis ton sac)"
)]
pub struct InventaireCommand {
    #[command(desc = "Le dresseur dont tu veux voir l'inventaire")]
    pub membre: Option<User>,
}

#[derive(Debug, CommandModel, CreateCommand)]
#[command(
    name = "comparer",
    desc = "Les échanges qui complètent le Pokédex des deux dresseurs"
)]
pub struct ComparerCommand {
    #[command(desc = "Le dresseur à comparer avec toi (vide : avec qui échanger)")]
    pub membre: Option<User>,
}

#[derive(Debug, CommandModel, CreateCommand)]
#[command(name = "doublons", desc = "Les doublons d'un dresseur")]
pub struct DoublonsCommand {
    #[command(desc = "Le dresseur dont tu veux voir les doublons")]
    pub membre: Option<User>,
}

#[derive(Debug, CommandModel, CreateCommand)]
#[command(
    name = "pecher",
    desc = "Lance ta ligne : un Pokémon rien que pour toi"
)]
pub struct PecherCommand {
    #[command(desc = "Ta canne (vide : ta meilleure)", autocomplete = true)]
    pub canne: Option<String>,
}

pub fn run(ctx: &Ctx, interaction: &Interaction, data: &CommandData) -> Reply {
    let Some(user) = interaction.author_id().map(|id| crate::id(id.get())) else {
        return ui::ephemeral_text(EXPIRED).into();
    };
    let Ok(command) = PkCommand::from_interaction(CommandInputData::from(data.clone())) else {
        return ui::ephemeral_text(EXPIRED).into();
    };
    let owner = |membre: Option<User>| membre.map_or(user, |member| crate::id(member.id.get()));
    match command {
        PkCommand::Safari(SafariCommand) => safari::offer(ctx, user),
        PkCommand::Revendre(command) => revendre::run(ctx, interaction, command),
        PkCommand::Evolution(command) => evolution::run(ctx, interaction, command),
        PkCommand::Inventaire(InventaireCommand { membre }) => {
            let (ctx, owner) = (ctx.clone(), owner(membre));
            Reply::later(true, async move { Ok(bag::edit(&ctx, user, owner).await) })
        }
        PkCommand::Comparer(ComparerCommand { membre }) => {
            compare::command(ctx, user, membre.as_ref())
        }
        PkCommand::Doublons(DoublonsCommand { membre }) => {
            let (ctx, owner) = (ctx.clone(), owner(membre));
            Reply::later(true, async move {
                Ok(duplicates::trainer(&ctx, user, owner, 0, false).await)
            })
        }
        PkCommand::Pecher(PecherCommand { canne: None }) => fishing::cast_best(ctx, user),
        PkCommand::Pecher(PecherCommand { canne: Some(canne) }) if canne != HINT_VALUE => {
            fishing::cast(ctx, user, &canne)
        }
        PkCommand::Pecher(_) => ui::ephemeral_text(fishing_rules::UNKNOWN_ROD).into(),
        PkCommand::Echange(command) => echange::run(ctx, interaction, &command),
        PkCommand::Loterie(LoterieCommand) => loterie::run(ctx, interaction),
    }
}

/// Les propositions de l'option en cours de saisie, selon la sous-commande.
pub async fn autocomplete(
    ctx: &Ctx,
    interaction: &Interaction,
    data: &CommandData,
) -> Vec<CommandOptionChoice> {
    match options::subcommand(data) {
        Some("echange") => echange::autocomplete(ctx, interaction, data).await,
        Some("evolution") => evolution::autocomplete(ctx, interaction, data).await,
        Some("revendre") => revendre::autocomplete(ctx, interaction, data).await,
        Some("pecher") => rods(ctx, interaction, data).await,
        _ => Vec::new(),
    }
}

/// Les cannes qu'on a, avec le prix d'un lancer.
async fn rods(
    ctx: &Ctx,
    interaction: &Interaction,
    data: &CommandData,
) -> Vec<CommandOptionChoice> {
    let Some(user) = interaction.author_id().map(|id| crate::id(id.get())) else {
        return Vec::new();
    };
    let typed = options::focused(options::flat(data))
        .map(|(_, typed)| typed.to_lowercase())
        .unwrap_or_default();
    let hint = |said: &str| vec![choice(said, HINT_VALUE.to_owned())];
    let view = match fishing_cases::view(&ctx.app, user).await {
        Ok(view) if view.open => view,
        Ok(_) => return hint(fishing_rules::NOT_OPEN_HINT),
        Err(error) => {
            tracing::warn!(?error, "reading the fishing rods failed");
            return Vec::new();
        }
    };
    let choices: Vec<_> = view
        .rods
        .iter()
        .filter(|rod| rod.owned)
        .map(|rod| (fishing_rules::rod_choice(&rod.label, rod.price), rod.key))
        .filter(|(label, _)| label.to_lowercase().contains(&typed))
        .take(MAX_CHOICES)
        .map(|(label, key)| choice(&label, key.to_owned()))
        .collect();
    if choices.is_empty() {
        return hint(fishing_rules::NO_ROD_MATCHES);
    }
    choices
}
