//! Commandes de guilde (slash et clic droit sur un membre), enregistrées en bloc au démarrage
//! (remplacement idempotent).

pub mod admin;
pub mod bet;
pub mod betstats;
pub mod birthday;
pub mod classement;
pub mod color;
pub mod cotd;
pub mod ecaflip;
pub mod echange;
pub mod edit;
pub mod estimate;
pub mod evolution;
pub mod help;
pub mod join;
pub mod loterie;
pub mod mesrappels;
mod options;
pub mod pk;
pub mod pokedex;
pub mod pokemon;
pub mod poll;
pub mod randomizabaise;
pub mod rappel;
pub mod revendre;
pub mod safe_place;
pub mod solde;
pub mod version;
pub mod week;
pub mod zarbi;
pub mod zarbis;

use twilight_interactions::command::CreateCommand as _;
use twilight_model::application::command::Command;

pub fn all() -> Vec<Command> {
    vec![
        admin::AdminCommand::create_command().into(),
        bet::BetCommand::create_command().into(),
        betstats::BetstatsCommand::create_command().into(),
        birthday::BirthdayCommand::create_command().into(),
        classement::ClassementCommand::create_command().into(),
        color::ColorCommand::create_command().into(),
        cotd::CotdCommand::create_command().into(),
        ecaflip::EcaflipCommand::create_command().into(),
        edit::EditCommand::create_command().into(),
        estimate::EstimateCommand::create_command().into(),
        help::HelpCommand::create_command().into(),
        join::JoinCommand::create_command().into(),
        mesrappels::MesrappelsCommand::create_command().into(),
        pokedex::PokedexCommand::create_command().into(),
        pokedex::user_command(),
        pk::PkCommand::create_command().into(),
        pokemon::PokemonCommand::create_command().into(),
        pokemon::user_command(),
        crate::pokemon::compare::user_command(),
        crate::pokemon::trades::user_command(),
        crate::pokemon::showcase::user_command(),
        poll::PollCommand::create_command().into(),
        randomizabaise::RandomizabaiseCommand::create_command().into(),
        rappel::RappelCommand::create_command().into(),
        safe_place::SafePlaceCommand::create_command().into(),
        solde::SoldeCommand::create_command().into(),
        week::WeekCommand::create_command().into(),
        version::VersionCommand::create_command().into(),
        zarbi::ZarbiCommand::create_command().into(),
        zarbis::ZarbisCommand::create_command().into(),
    ]
}

#[cfg(test)]
mod tests {
    use twilight_model::application::command::CommandOptionType;

    use super::*;

    /// Une commande que Discord refuse fait échouer l'enregistrement de toutes : `/pk` et son
    /// groupe `revendre` passent la validation de twilight.
    #[test]
    fn every_command_passes_validation() {
        for command in all() {
            twilight_validate::command::command(&command)
                .unwrap_or_else(|error| panic!("/{} : {error}", command.name));
        }
        let pk = pk::PkCommand::create_command();
        let revendre = pk
            .options
            .iter()
            .find(|option| option.name == "revendre")
            .expect("revendre");
        assert_eq!(revendre.kind, CommandOptionType::SubCommandGroup);
    }
}
