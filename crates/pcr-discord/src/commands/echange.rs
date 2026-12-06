//! `/echange` (`/pk echange` en v1, retour demandé par le mainteneur après la 2.0). Sans rien de ce
//! qu'on donne ni de ce qu'on demande : le brouillon privé, comme Centre › 🤝 Échanges. Avec : l'offre
//! part directement, composée comme celle du site (mêmes contrôles), et son message se publie dans le
//! salon. Chaque côté tient en une option remplie par l'autocomplétion : un Pokémon, un objet, ou des
//! points (un nombre tapé).

use pcr_app::{
    error::UseCaseError,
    pokemon::trades::draft::{self as cases, Composed, Composition, Found},
};
use pcr_core::pokemon::{
    species,
    trades::{
        Creature,
        draft::{self as rules, Choice, command as text},
    },
};
use twilight_interactions::command::{CommandInputData, CommandModel, CreateCommand};
use twilight_model::{
    application::{
        command::CommandOptionChoice,
        interaction::{Interaction, application_command::CommandData},
    },
    user::User,
};

use super::options::{self, MAX_CHOICES, choice};
use crate::{
    Ctx,
    interactions::{EXPIRED, Edit, Reply},
    pokemon::trades,
    ui,
};

/// Les individus proposés pour `mon_individu`.
const INDIVIDUALS: i64 = 25;

#[derive(Debug, CommandModel, CreateCommand)]
#[command(
    name = "echange",
    desc = "Propose un échange : Pokémon, points ou objets"
)]
pub struct EchangeCommand {
    #[command(desc = "Le destinataire (vide : ouverte à tous)")]
    pub membre: Option<User>,
    #[command(
        desc = "Ce que tu donnes (un nombre : des points)",
        autocomplete = true
    )]
    pub je_donne: Option<String>,
    #[command(
        desc = "Individu précis (défaut : le moins précieux)",
        autocomplete = true
    )]
    pub mon_individu: Option<String>,
    #[command(desc = "Ce que tu demandes (défaut : 0 point)", autocomplete = true)]
    pub je_recois: Option<String>,
}

pub fn run(ctx: &Ctx, interaction: &Interaction, data: &CommandData) -> Reply {
    let Some(author) = interaction.author_id() else {
        return ui::ephemeral_text(EXPIRED).into();
    };
    let Ok(command) = EchangeCommand::from_interaction(CommandInputData::from(data.clone())) else {
        return ui::ephemeral_text(EXPIRED).into();
    };
    if command.membre.as_ref().is_some_and(|user| user.bot) {
        return ui::ephemeral_text(rules::BOT).into();
    }
    let user = crate::id(author.get());
    let channel = interaction
        .channel
        .as_ref()
        .map(|channel| crate::id(channel.id.get()));
    let to = command.membre.as_ref().map(|user| crate::id(user.id.get()));
    // Ni ce qu'on donne ni ce qu'on demande : le brouillon, où l'on choisit avec des menus. Une option
    // seule reste une offre incomplète, refusée avec ce qu'il manque.
    if command.je_donne.is_none() && command.mon_individu.is_none() && command.je_recois.is_none() {
        return trades::open(ctx, user, to, channel);
    }
    let composition = match read(&command, to, channel) {
        Ok(composition) => composition,
        Err(refusal) => return ui::ephemeral_text(refusal).into(),
    };
    let ctx = ctx.clone();
    Reply::later(true, async move {
        Ok(match cases::compose(&ctx.app, user, composition).await {
            Ok(Composed::Sent {
                to: Some(to),
                counter,
            }) => Edit::Text(rules::sent(to, counter)),
            Ok(Composed::Sent { to: None, .. }) => Edit::Text(rules::PUBLISHED_ANYONE.to_owned()),
            Ok(Composed::Refused(note)) => Edit::Text(note),
            Err(UseCaseError::Refused(refusal)) => Edit::Text(refusal.text().to_owned()),
            Err(UseCaseError::Db(error)) => {
                tracing::error!(?error, "a trade command failed");
                Edit::Text(pcr_core::pokemon::trades::READ_FAILED.to_owned())
            }
        })
    })
}

/// L'offre lue dans les options. Chaque valeur a pu être tapée à la main ou vieillir depuis
/// l'autocomplétion : `compose` revérifie tout.
fn read(
    command: &EchangeCommand,
    to: Option<i64>,
    channel: Option<i64>,
) -> Result<Composition, &'static str> {
    let give = match command.je_donne.as_deref() {
        None => return Err(text::GIVE_MISSING),
        Some(raw) => text::decode(raw).ok_or(text::PICK_FROM_LIST)?,
    };
    // Une option qui ne va pas avec le côté choisi est refusée, pas ignorée : on publierait une offre
    // différente de celle qu'on croit avoir tapée.
    let give = match (give, command.mon_individu.as_deref()) {
        (Choice::Pokemon { species, .. }, Some(individual)) => Choice::Pokemon {
            species,
            individual: Some(individual.parse().map_err(|_| text::PICK_FROM_LIST)?),
        },
        (_, Some(_)) => return Err(text::INDIVIDUAL_WITHOUT_POKEMON),
        (give, None) => give,
    };
    // Laissé vide, ce qu'on demande vaut 0 point (un cadeau) ; ouverte à tous, l'offre reste « à son
    // choix » : chacun fait sa proposition.
    let get = match command.je_recois.as_deref() {
        None if to.is_some() => Choice::Points(0),
        None => Choice::Open,
        Some(raw) => text::decode(raw).ok_or(text::PICK_FROM_LIST)?,
    };
    Ok(Composition {
        to,
        give,
        get,
        counter_of: None,
        channel,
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
    match name {
        "je_donne" => side(ctx, Some(user), typed, true).await,
        "je_recois" => {
            // Sans membre, l'offre est ouverte à tous : on demande dans tout le catalogue.
            let target = options::user(options, "membre");
            side(ctx, target, typed, false).await
        }
        "mon_individu" => individuals(ctx, user, options::string(options, "je_donne"), typed).await,
        _ => Vec::new(),
    }
}

/// Une ligne d'aide : Discord ne montre rien d'une liste vide, indiscernable d'une commande cassée.
fn hint(label: &str) -> Vec<CommandOptionChoice> {
    vec![choice(label, text::HINT_VALUE.to_owned())]
}

/// Ce qu'un côté peut contenir chez `owner` (personne : tout le catalogue). `giving` : le côté de
/// celui qui propose, où « rien » ne se dit pas pareil et où « à son choix » n'a pas de sens.
async fn side(
    ctx: &Ctx,
    owner: Option<i64>,
    typed: &str,
    giving: bool,
) -> Vec<CommandOptionChoice> {
    if let Some((amount, rest)) = text::typed_number(typed) {
        if rest.is_empty() {
            let label = if amount == 1 {
                "1 point".to_owned()
            } else {
                format!("{} points", pcr_core::format::number(amount))
            };
            return vec![choice(&label, text::encode(&Choice::Points(amount)))];
        }
        let found = cases::items_of(&ctx.app, owner, rest, amount)
            .await
            .unwrap_or_default();
        if found.is_empty() {
            return hint(&text::no_item_named(rest));
        }
        return items(found, amount).take(MAX_CHOICES).collect();
    }
    if typed.parse::<f64>().is_ok() {
        return hint(text::TOO_BIG);
    }
    let (species, found) = tokio::join!(
        cases::species_of(&ctx.app, owner, typed),
        cases::items_of(&ctx.app, owner, typed, 1)
    );
    let needle = typed.to_lowercase();
    let mut specials = vec![
        (text::HINT_POINTS, text::HINT_VALUE.to_owned()),
        (
            if giving {
                text::NOTHING_GIVEN
            } else {
                text::NOTHING_ASKED
            },
            text::encode(&Choice::Points(0)),
        ),
    ];
    // Au destinataire de dire ce qu'il donne en retour : sa réponse est une contre-offre.
    if !giving {
        specials.push(("🎁 À son choix", text::encode(&Choice::Open)));
    }
    let specials: Vec<CommandOptionChoice> = specials
        .into_iter()
        .filter(|(label, value)| {
            needle.is_empty()
                || (value != text::HINT_VALUE && label.to_lowercase().contains(&needle))
        })
        .map(|(label, value)| choice(label, value))
        .collect();
    let species: Vec<CommandOptionChoice> = species
        .unwrap_or_default()
        .into_iter()
        .filter_map(|found| {
            let id = found.value.parse().ok()?;
            Some(choice(
                &found.label,
                text::encode(&Choice::Pokemon {
                    species: id,
                    individual: None,
                }),
            ))
        })
        .collect();
    let found: Vec<CommandOptionChoice> = items(found.unwrap_or_default(), 1).collect();
    let choices = mixed(specials, species, found);
    if choices.is_empty() {
        return hint(match (giving, owner) {
            (true, _) => text::NOTHING_TO_GIVE,
            (false, Some(_)) => text::TARGET_HAS_NOTHING,
            (false, None) => text::NOTHING_NAMED,
        });
    }
    choices
}

fn items(found: Vec<Found>, quantity: i64) -> impl Iterator<Item = CommandOptionChoice> {
    found.into_iter().map(move |found| {
        let value = text::encode(&Choice::Item {
            key: found.value,
            quantity,
        });
        choice(&found.label, value)
    })
}

/// Une seule liste de 25 pour les trois sortes de choix : les entrées fixes d'abord, puis les espèces
/// et les objets se partagent la place, sans que l'un chasse l'autre (repris de la v1).
fn mixed(
    specials: Vec<CommandOptionChoice>,
    species: Vec<CommandOptionChoice>,
    items: Vec<CommandOptionChoice>,
) -> Vec<CommandOptionChoice> {
    let room = MAX_CHOICES.saturating_sub(specials.len());
    let items_shown = items.len().min(10.max(room.saturating_sub(species.len())));
    let species_shown = species.len().min(room.saturating_sub(items_shown));
    specials
        .into_iter()
        .chain(species.into_iter().take(species_shown))
        .chain(items.into_iter().take(items_shown))
        .collect()
}

/// Second temps, pour ce qu'on donne : les individus de l'espèce choisie dans `je_donne`, jamais le
/// dernier ni un verrouillé. Qui reçoit sait ainsi exactement quel Pokémon il aura.
async fn individuals(
    ctx: &Ctx,
    user: i64,
    give: Option<&str>,
    typed: &str,
) -> Vec<CommandOptionChoice> {
    let Some(Choice::Pokemon { species: id, .. }) = give.and_then(text::decode) else {
        return hint(text::PICK_SPECIES_FIRST);
    };
    let Some(species) = species::get(id) else {
        return hint(text::PICK_SPECIES_FIRST);
    };
    let creatures = cases::free_individuals(&ctx.app, user, id, INDIVIDUALS)
        .await
        .unwrap_or_default();
    let choices = creature_choices(&creatures, typed);
    if choices.is_empty() {
        return hint(&text::no_individual(species.name));
    }
    choices
}

/// Les individus filtrés par la saisie, leur identifiant pour valeur.
pub(super) fn creature_choices(creatures: &[Creature], typed: &str) -> Vec<CommandOptionChoice> {
    let needle = typed.to_lowercase();
    creatures
        .iter()
        .filter_map(|creature| {
            let id = creature.pokemon?;
            let label = pcr_core::pokemon::trades::pick_option(creature);
            (needle.is_empty() || label.to_lowercase().contains(&needle))
                .then(|| choice(&label, id.to_string()))
        })
        .take(MAX_CHOICES)
        .collect()
}
