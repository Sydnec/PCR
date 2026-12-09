//! Lire les options brutes d'une autocomplétion : Discord n'y joint pas le bloc `resolved`, et l'option
//! en cours de saisie arrive « focalisée », que le modèle typé ne décode pas. On ne garde donc que les
//! valeurs brutes, sous-commandes et groupe dépliés.

use twilight_model::application::{
    command::{CommandOptionChoice, CommandOptionChoiceValue},
    interaction::application_command::{CommandData, CommandDataOption, CommandOptionValue},
};

/// Le plus de propositions qu'une autocomplétion accepte.
pub const MAX_CHOICES: usize = 25;

/// Les options de la sous-commande la plus profonde (`/pk revendre pokemon` : celles de `pokemon`).
pub fn flat(data: &CommandData) -> &[CommandDataOption] {
    let mut options = data.options.as_slice();
    while let Some(
        CommandOptionValue::SubCommand(inner) | CommandOptionValue::SubCommandGroup(inner),
    ) = options.first().map(|option| &option.value)
    {
        options = inner;
    }
    options
}

/// Le nom de la première sous-commande ou du groupe (`/pk revendre pokemon` : `revendre`).
pub fn subcommand(data: &CommandData) -> Option<&str> {
    data.options
        .first()
        .filter(|option| {
            matches!(
                option.value,
                CommandOptionValue::SubCommand(_) | CommandOptionValue::SubCommandGroup(_)
            )
        })
        .map(|option| option.name.as_str())
}

/// L'option en cours de saisie : son nom et ce qui est tapé.
pub fn focused(options: &[CommandDataOption]) -> Option<(&str, &str)> {
    options.iter().find_map(|option| match &option.value {
        CommandOptionValue::Focused(typed, _) => Some((option.name.as_str(), typed.as_str())),
        _ => None,
    })
}

/// La valeur texte d'une autre option, déjà remplie.
pub fn string<'a>(options: &'a [CommandDataOption], name: &str) -> Option<&'a str> {
    options.iter().find_map(|option| match &option.value {
        CommandOptionValue::String(value) if option.name == name => Some(value.as_str()),
        _ => None,
    })
}

/// Le membre d'une option déjà remplie (son identifiant seul).
pub fn user(options: &[CommandDataOption], name: &str) -> Option<i64> {
    options.iter().find_map(|option| match &option.value {
        CommandOptionValue::User(id) if option.name == name => Some(crate::id(id.get())),
        _ => None,
    })
}

/// Une proposition, son libellé coupé aux 100 caractères que Discord accepte.
pub fn choice(name: &str, value: String) -> CommandOptionChoice {
    CommandOptionChoice {
        name: name.chars().take(100).collect(),
        name_localizations: None,
        value: CommandOptionChoiceValue::String(value),
    }
}
