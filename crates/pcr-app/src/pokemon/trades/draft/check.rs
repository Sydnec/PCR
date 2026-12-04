//! Le contrôle d'un côté du brouillon (`checkSide` en v1) : solde, stock, charmes, limites de
//! détention, verrou et dernier exemplaire se vérifient ici, au choix comme au moment de proposer.
//! Un refus est le texte montré sur l'écran du brouillon, avec ses chiffres. Sans `owner` (ce que
//! demande une offre ouverte à tous), rien ne se lit chez personne : celui qui acceptera devra l'avoir.

use pcr_core::{
    config::Pokemon,
    pokemon::{
        items,
        species::{self, Species},
        trades::{
            Creature, Side, describe,
            draft::{self as rules, Choice},
        },
    },
};
use pcr_db::{
    Conn, DbError, points,
    pokemon::{
        items as inventory,
        pc::{self as boxes, Group},
        trades as store,
    },
};

use super::super::accept::creature_of;

/// Qui donne et qui reçoit un côté ; `own` : c'est celui qui propose qui le donne.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Parties {
    pub owner: Option<i64>,
    pub receiver: Option<i64>,
    pub own: bool,
}

/// Le côté prêt pour l'offre, ou le refus à afficher.
pub(super) async fn check_side(
    conn: &mut Conn,
    config: &Pokemon,
    generation: u8,
    choice: &Choice,
    parties: Parties,
) -> Result<Result<Side, String>, DbError> {
    let Parties { owner, own, .. } = parties;
    Ok(match choice {
        // « À son choix » ne se dit que de ce qu'on demande : l'offre doit être concrète.
        Choice::Open if own => Err(rules::OPEN_GIVE.to_owned()),
        Choice::Open => Ok(Side::Open),
        Choice::Points(amount) if *amount < 0 => Err(rules::BAD_AMOUNT.to_owned()),
        Choice::Points(amount) => match owner {
            None => Ok(Side::Points(*amount)),
            Some(owner) => {
                let balance = points::balance_in(conn, owner).await?;
                if *amount > balance {
                    Err(rules::points_short(own, owner, balance, *amount))
                } else {
                    Ok(Side::Points(*amount))
                }
            }
        },
        Choice::Item { key, quantity } => check_item(conn, config, key, *quantity, parties).await?,
        Choice::Pokemon {
            species,
            individual,
        } => {
            let Some(species) = species::available(*species, generation) else {
                return Ok(Err(rules::UNKNOWN_SPECIES.to_owned()));
            };
            match (owner, individual) {
                (None, Some(_)) => Err(rules::INDIVIDUAL_ANYONE.to_owned()),
                (None, None) => Ok(Side::Pokemon(wanted(species))),
                (Some(owner), Some(id)) => check_individual(conn, species, owner, *id, own).await?,
                (Some(owner), None) => {
                    let id = i64::from(species.id);
                    match store::pick(conn, owner, id, None, None, None, None).await? {
                        None => Err(rules::none_to_give(own, owner, species.name)),
                        // Celui qu'on donne se désigne dès l'offre : qui reçoit sait ce qu'il aura.
                        Some(found) if own => creature_of(&found)
                            .map(Side::Pokemon)
                            .ok_or_else(|| rules::UNKNOWN_SPECIES.to_owned()),
                        // Celui qu'on demande, le destinataire le choisira en acceptant.
                        Some(_) => Ok(Side::Pokemon(wanted(species))),
                    }
                }
            }
        }
    })
}

/// Un Pokémon demandé par son espèce seule.
fn wanted(species: &Species) -> Creature {
    Creature {
        species: species.id,
        pokemon: None,
        shiny: false,
        sex: None,
        form: None,
        fertile: None,
    }
}

async fn check_item(
    conn: &mut Conn,
    config: &Pokemon,
    key: &str,
    quantity: i64,
    Parties {
        owner,
        receiver,
        own,
    }: Parties,
) -> Result<Result<Side, String>, DbError> {
    let Some(item) = items::get(config, key) else {
        return Ok(Err(rules::UNKNOWN_ITEM.to_owned()));
    };
    if !item.is_tradable() {
        return Ok(Err(rules::not_tradable(item.label)));
    }
    if quantity < 1 {
        return Ok(Err(rules::BAD_QUANTITY.to_owned()));
    }
    if let Some(owner) = owner {
        let held = inventory::count(conn, owner, key).await?;
        if quantity > held {
            return Ok(Err(rules::item_short(
                own, owner, held, item.label, quantity,
            )));
        }
    }
    if let (Some(cap), Some(receiver)) = (item.cap().map(i64::from), receiver) {
        let theirs = inventory::count(conn, receiver, key).await?;
        if theirs + quantity > cap {
            return Ok(Err(rules::receiver_capped(
                own, receiver, theirs, item.label, cap,
            )));
        }
    }
    Ok(Ok(Side::Item {
        key: item.key.to_owned(),
        quantity,
    }))
}

/// Un individu désigné : chez celui qui le donne, de l'espèce dite, libre, et pas le dernier.
async fn check_individual(
    conn: &mut Conn,
    species: &Species,
    owner: i64,
    id: i64,
    own: bool,
) -> Result<Result<Side, String>, DbError> {
    let found = boxes::get(conn, id)
        .await?
        .filter(|found| found.user == owner && found.species == i64::from(species.id));
    let Some(creature) = found.as_ref().and_then(creature_of) else {
        return Ok(Err(rules::not_owned(own, owner, id, species.name)));
    };
    let name = describe(&creature);
    if found.is_some_and(|found| found.locked) {
        return Ok(Err(rules::locked(own, owner, &name)));
    }
    let whole = Group {
        species: i64::from(species.id),
        shiny: None,
        id: None,
        sex: None,
        fertile: None,
        with_locked: true,
    };
    if boxes::count_group(conn, owner, whole).await?.owned < 2 {
        return Ok(Err(rules::last(own, owner, &name, species.name)));
    }
    Ok(Ok(Side::Pokemon(creature)))
}
