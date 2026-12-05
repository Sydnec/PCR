//! Les textes du brouillon, repris de la v1 (`trade-draft.js`, `trade-side.js`) : les renvois à
//! `/pk echange` et `/pk verrou` deviennent ceux des boutons.

use super::{Choice, Kind, Which};
use crate::{
    config::Pokemon,
    format,
    pokemon::{
        items,
        species::{self, Species},
        trades::{Creature, describe},
    },
};

pub const DRAFT_TITLE: &str = "Préparer un échange";
pub const COUNTER_TITLE: &str = "Préparer une contre-offre";
pub const GIVE_LABEL: &str = "Tu donnes";
pub const GET_LABEL: &str = "Tu demandes";
pub const GIVE_BUTTON: &str = "Ce que je donne";
pub const GET_BUTTON: &str = "Ce que je demande";
pub const GO_BUTTON: &str = "Proposer";
pub const CANCEL_BUTTON: &str = "Annuler";
pub const BACK_BUTTON: &str = "Retour";
pub const SEARCH_AGAIN: &str = "Chercher autrement";
pub const KIND_PLACEHOLDER: &str = "Choisis une sorte";
pub const TARGET_PLACEHOLDER: &str = "Avec qui ? (aucun : ouvert à tous)";
pub const TO_CHOOSE: &str = "*à choisir*";
pub const PICK_PROMPT: &str = "Choisis dans la liste.";
pub const INDIVIDUAL_PROMPT: &str =
    "Quel individu donnes-tu ? Le moins précieux part si tu ne choisis pas.";
pub const INDIVIDUAL_DEFAULT: &str = "Le moins précieux (par défaut)";
pub const INDIVIDUAL_PLACEHOLDER: &str = "Un individu";
pub const POINTS_TITLE: &str = "Des points";
pub const POINTS_FIELD: &str = "Nombre de points";
pub const POINTS_EXAMPLE: &str = "3000";
pub const QUANTITY_FIELD: &str = "Quantité (1 par défaut)";

pub const GONE: &str = "❌ Ce brouillon a expiré ou a été fermé : rouvre-le (Centre › Échanges, \
                        fiche › Échanger, clic droit › Échanger), ou reclique sur « Contre-offre » \
                        si l'offre est encore ouverte.";
pub const NOT_YOURS: &str = "❌ Ce brouillon n'est pas à toi.";
pub const MISSING_SIDE: &str =
    "❌ Il manque un côté : choisis ce que tu donnes et ce que tu demandes.";
pub const DUPLICATE_TO: &str = "❌ Une offre identique est déjà ouverte avec ce dresseur.";
pub const DUPLICATE_ANYONE: &str = "❌ Une offre identique, ouverte à tous, est déjà en cours.";
pub const COUNTER_GONE: &str =
    "❌ Cette offre a expiré ou a déjà été traitée : ta contre-offre n'est pas partie.";
pub const CANCELLED: &str = "Échange annulé.";
pub const BAD_CHOICE: &str = "❌ Choix invalide.";
pub const BAD_AMOUNT: &str = "❌ Tape un nombre de points, par exemple 3000.";
pub const BAD_QUANTITY: &str = "❌ La quantité doit être d'au moins 1.";
pub const NO_ITEM: &str = "❌ Aucun objet de ce nom à échanger.";
pub const PUBLISHED_ANYONE: &str = "✅ Offre publiée, ouverte à tous.";
pub const NO_CHANNEL: &str = "❌ Je ne peux pas publier l'offre dans ce salon.";
pub const BOT: &str = "❌ Les bots ne collectionnent pas les Pokémon.";
/// Le site laisse taper n'importe quel dresseur : on ne se propose pas un échange à soi-même.
pub const SELF_TRADE: &str = "❌ Tu ne peux pas échanger avec toi-même.";
/// Le site laisse taper n'importe quel identifiant : l'offre ne va qu'à un membre du serveur.
pub const NOT_ON_SERVER: &str = "❌ Ce dresseur n'est pas sur le serveur.";
pub const GIVE_WHICH: &str = "❌ Choisis le Pokémon que tu donnes.";

pub const OPEN_GIVE: &str =
    "❌ « À son choix » ne vaut que pour ce que tu demandes : dis ce que tu donnes.";
pub const UNKNOWN_ITEM: &str = "❌ Objet inconnu : choisis-le dans la liste.";
pub const UNKNOWN_SPECIES: &str = "❌ Espèce inconnue : choisis-la dans la liste.";
pub const INDIVIDUAL_ANYONE: &str = "❌ Un individu ne se désigne que chez un dresseur précis.";
pub const EMPTY_OPEN: &str =
    "❌ Rien à échanger : tu n'offres rien, et « à son choix » ne demande rien de précis.";
pub const EMPTY_ZERO: &str = "❌ Rien à échanger : les deux côtés sont à 0 point.";

/// L'en-tête du brouillon.
pub fn intro(to: Option<i64>, counter_of: Option<i64>, original_open: bool) -> String {
    match (counter_of, to) {
        (Some(id), Some(to)) => format!(
            "Contre-offre à l'échange #{id} de <@{to}> : les côtés sont inversés, change ce que tu \
             veux avant de proposer. {}",
            if original_open {
                "Son offre reste ouverte aux autres ; rien ne bouge avant qu'il accepte la tienne."
            } else {
                "Son offre se ferme quand ta contre-offre part ; rien ne bouge avant qu'il accepte."
            }
        ),
        (_, Some(to)) => format!(
            "Échange avec <@{to}>. Choisis ce que chacun donne, puis propose : rien ne bouge avant \
             qu'il accepte."
        ),
        (_, None) => "Échange ouvert à tous : le premier qui accepte l'emporte, et chacun peut \
                      contre-proposer. « À son choix » laisse chacun faire sa proposition."
            .to_owned(),
    }
}

/// Ce qu'un côté promet, en une phrase ; `individual` : l'individu désigné, relu en base.
pub fn describe_choice(
    config: &Pokemon,
    choice: Option<&Choice>,
    which: Which,
    individual: Option<&Creature>,
) -> String {
    let Some(choice) = choice else {
        return TO_CHOOSE.to_owned();
    };
    match choice {
        Choice::Open => "🎁 À son choix".to_owned(),
        Choice::Points(0) => "rien (0 point)".to_owned(),
        Choice::Points(amount) => format!("{} points", format::number(*amount)),
        Choice::Item { key, quantity } => {
            let label = items::get(config, key).map_or(key.as_str(), |item| item.label);
            format!("{}× {label}", format::number(*quantity))
        }
        Choice::Pokemon {
            species,
            individual: chosen,
        } => {
            let Some(species) = species::get(*species) else {
                return "*Pokémon inconnu*".to_owned();
            };
            match (chosen, individual) {
                (None, _) if which == Which::Get => {
                    format!("un {}, au choix de l'autre", species.name)
                }
                (None, _) => format!("un {} (le moins précieux)", species.name),
                (Some(id), Some(creature)) => {
                    let unnamed = Creature {
                        pokemon: None,
                        ..creature.clone()
                    };
                    format!("**{}** #{id}", describe(&unnamed))
                }
                (Some(_), None) => format!("un {}", species.name),
            }
        }
    }
}

/// La question du menu des sortes.
pub fn kind_question(which: Which, to: Option<i64>) -> String {
    match (which, to) {
        (Which::Give, _) => "Que donnes-tu ?".to_owned(),
        (Which::Get, Some(to)) => format!("Que demandes-tu à <@{to}> ?"),
        (Which::Get, None) => "Que demandes-tu ?".to_owned(),
    }
}

pub fn kind_label(kind: Kind) -> &'static str {
    match kind {
        Kind::Pokemon => "Un Pokémon",
        Kind::Item => "Un objet",
        Kind::Points => "Des points",
        Kind::Nothing => "Rien (0 point)",
        Kind::Open => "🎁 À son choix",
    }
}

/// Les fenêtres de recherche.
pub fn find_title(kind: Kind) -> &'static str {
    if kind == Kind::Pokemon {
        "Chercher une espèce"
    } else {
        "Chercher un objet"
    }
}

pub fn find_field(kind: Kind) -> &'static str {
    if kind == Kind::Pokemon {
        "Nom (vide : toutes)"
    } else {
        "Nom (vide : tous)"
    }
}

pub fn pick_placeholder(kind: Kind) -> &'static str {
    if kind == Kind::Pokemon {
        "Une espèce"
    } else {
        "Un objet"
    }
}

/// Plus de résultats qu'un menu n'en porte.
pub fn too_many(total: usize, shown: usize) -> String {
    format!(
        "{} résultats, les {} premiers : affine ta recherche.",
        format::number(i64::try_from(total).unwrap_or(i64::MAX)),
        format::number(i64::try_from(shown).unwrap_or(i64::MAX))
    )
}

pub fn no_species(needle: &str) -> String {
    format!("❌ Aucune espèce « {needle} » à échanger.")
}

/// Une espèce qu'on peut donner, dans les résultats ; `evolved` : ce qu'elle deviendra chez l'autre.
pub fn species_choice(species: &Species, spare: i64, evolved: Option<&Species>) -> String {
    let text = format!("{} ×{} en trop", species.name, format::number(spare));
    match evolved {
        Some(target) => format!(
            "{text} — évoluera gratuitement en {} chez l'autre",
            target.name
        ),
        None => text,
    }
}

/// Un objet dans les résultats : avec la quantité voulue, et combien en a le dresseur s'il est connu.
pub fn item_choice(label: &str, quantity: i64, held: Option<i64>) -> String {
    match held {
        Some(held) => format!(
            "{}× {label} (sur {})",
            format::number(quantity),
            format::number(held)
        ),
        None => format!("{}× {label}", format::number(quantity)),
    }
}

/// `Tu` quand c'est le côté de celui qui propose, sinon l'autre dresseur.
fn who(own: bool, owner: i64) -> String {
    if own {
        "Tu".to_owned()
    } else {
        format!("<@{owner}>")
    }
}

pub fn points_short(own: bool, owner: i64, balance: i64, amount: i64) -> String {
    format!(
        "❌ {} {} que **{}** points : {} **{}**.",
        who(own, owner),
        if own { "n'as" } else { "n'a" },
        format::number(balance),
        if own {
            "il t'en faut"
        } else {
            "il lui en faut"
        },
        format::number(amount)
    )
}

pub fn item_short(own: bool, owner: i64, held: i64, label: &str, quantity: i64) -> String {
    format!(
        "❌ {} {} que **{}** {label} : {} **{}**.",
        who(own, owner),
        if own { "n'as" } else { "n'a" },
        format::number(held),
        if own {
            "il t'en faut"
        } else {
            "il lui en faut"
        },
        format::number(quantity)
    )
}

pub fn not_tradable(label: &str) -> String {
    format!("❌ **{label}** ne s'échange pas : un charme se gagne, il ne se transmet pas.")
}

/// Un objet plafonné que le receveur a déjà au maximum ; `own` : c'est soi qui le donne.
pub fn receiver_capped(own: bool, receiver: i64, held: i64, label: &str, cap: i64) -> String {
    let them = if own {
        format!("<@{receiver}> a")
    } else {
        "Tu as".to_owned()
    };
    format!(
        "❌ {them} déjà **{}** {label}, et on n'en garde pas plus de **{}** : l'échange ne \
         passerait pas.",
        format::number(held),
        format::number(cap)
    )
}

pub fn not_in_dex(name: &str) -> String {
    format!("❌ **{name}** n'est pas encore dans le Pokédex.")
}

pub fn locked(own: bool, owner: i64, name: &str) -> String {
    if own {
        format!(
            "❌ **{name}** est verrouillé 🛡️ : déverrouille-le depuis sa fiche pour l'échanger."
        )
    } else {
        format!("❌ **{name}** est verrouillé chez <@{owner}> : il ne peut pas l'échanger.")
    }
}

pub fn last(own: bool, owner: i64, name: &str, species: &str) -> String {
    if own {
        format!(
            "❌ **{name}** est ton dernier {species} : il reste toujours au moins un Pokémon de \
             chaque espèce."
        )
    } else {
        format!(
            "❌ **{name}** est le dernier {species} de <@{owner}> : il reste toujours au moins un \
             Pokémon de chaque espèce."
        )
    }
}

pub fn not_owned(own: bool, owner: i64, id: i64, species: &str) -> String {
    if own {
        format!("❌ Le Pokémon #{id} n'est pas un {species} de ta boîte.")
    } else {
        format!("❌ Le Pokémon #{id} n'est pas un {species} de <@{owner}>.")
    }
}

pub fn none_to_give(own: bool, owner: i64, species: &str) -> String {
    format!(
        "❌ {} {} aucun {species} à donner : ils sont verrouillés, ou il {} qu'un.",
        who(own, owner),
        if own { "n'as" } else { "n'a" },
        if own {
            "ne t'en reste"
        } else {
            "ne lui en reste"
        }
    )
}

/// L'offre est partie.
pub fn sent(to: i64, counter: bool) -> String {
    format!(
        "✅ {} envoyée à <@{to}>.",
        if counter { "Contre-offre" } else { "Offre" }
    )
}
