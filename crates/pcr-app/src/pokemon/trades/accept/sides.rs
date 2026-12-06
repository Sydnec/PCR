//! Les côtés d'une offre à l'acceptation : ce qu'ils céderaient (vérifié sans rien écrire), les
//! limites de détention, puis le débit et la livraison, qui ne peuvent plus manquer.

use pcr_core::{
    config::Pokemon,
    pokemon::{
        items, locked_by_default, species,
        trades::{self as rules, Shortage, Side, Trade},
    },
};
use pcr_db::{
    Conn, DbError,
    points::{self, Overdraft, Source},
    pokemon::{items as inventory, pc::Individual, trades as store},
};

use crate::error::UseCaseError;

/// Le journal des objets.
const SOURCE: &str = "echange";
/// Ce qu'un côté céderait, vérifié.
pub(super) enum Taken {
    Nothing,
    Points(i64),
    Item { key: String, quantity: i64 },
    Pokemon(Individual),
}

/// Un objet plafonné que l'échange ferait dépasser chez son receveur : `(mine, raison)`, `mine` si
/// c'est celui qui accepte.
pub(super) async fn cap_reason(
    tx: &mut Conn,
    config: &Pokemon,
    trade: &Trade,
    receiver: i64,
) -> Result<Option<(bool, String)>, DbError> {
    for (side, other, to, mine) in [
        (&trade.offer, &trade.request, receiver, true),
        (&trade.request, &trade.offer, trade.from, false),
    ] {
        let Side::Item { key, quantity } = side else {
            continue;
        };
        let Some(item) = items::get(config, key) else {
            continue;
        };
        let Some(cap) = item.cap().map(i64::from) else {
            continue;
        };
        let held = inventory::count(tx, to, key).await?;
        let leaving = match other {
            Side::Item {
                key: other,
                quantity,
            } if other == key => *quantity,
            _ => 0,
        };
        if held - leaving + quantity > cap {
            return Ok(Some((mine, rules::capped(mine, held, item.label, cap))));
        }
    }
    Ok(None)
}

/// Ce qu'un côté céderait chez `owner`, ou ce qui lui manque.
pub(super) async fn check(
    tx: &mut Conn,
    side: &Side,
    owner: i64,
    pick: Option<i64>,
    config: &Pokemon,
) -> Result<Result<Taken, Shortage>, DbError> {
    Ok(match side {
        Side::Points(0) | Side::Open => Ok(Taken::Nothing),
        Side::Points(need) => {
            let have = points::balance_in(tx, owner).await?;
            if have >= *need {
                Ok(Taken::Points(*need))
            } else {
                Err(Shortage::Points { have, need: *need })
            }
        }
        Side::Item { key, quantity } => {
            let have = inventory::count(tx, owner, key).await?;
            if have >= *quantity {
                Ok(Taken::Item {
                    key: key.clone(),
                    quantity: *quantity,
                })
            } else {
                let label = items::get(config, key)
                    .map_or_else(|| key.clone(), |item| item.label.to_owned());
                Err(Shortage::Item {
                    label,
                    have,
                    need: *quantity,
                })
            }
        }
        Side::Pokemon(creature) => {
            // Un individu choisi par celui qui accepte prime sur le groupe, shiny compris.
            let id = creature.pokemon.or(pick);
            // Choisi dans le menu, l'individu remplace tout le groupe (sexe, fertilité, shiny).
            let chosen = creature.pokemon.is_none() && pick.is_some();
            let shiny = id.is_none().then_some(creature.shiny);
            let sex = creature.sex.filter(|_| !chosen).map(species::Sex::code);
            let fertile = creature.fertile.filter(|_| !chosen);
            let found = store::pick(
                tx,
                owner,
                i64::from(creature.species),
                shiny,
                id,
                sex,
                fertile,
            )
            .await?;
            found.map(Taken::Pokemon).ok_or(Shortage::Pokemon)
        }
    })
}

/// Une écriture que les vérifications garantissaient a échoué : la transaction s'annule.
fn moved() -> UseCaseError {
    tracing::error!("a checked trade side moved before it was written");
    UseCaseError::refused(rules::READ_FAILED)
}

pub(super) async fn debit(
    tx: &mut Conn,
    taken: &Taken,
    owner: i64,
    now_ms: i64,
) -> Result<(), UseCaseError> {
    let done = match taken {
        Taken::Points(points) => points::move_balance(
            tx,
            owner,
            -points,
            Overdraft::Refused,
            Source::Trade,
            now_ms,
        )
        .await?
        .is_some(),
        Taken::Item { key, quantity } => {
            inventory::consume(tx, owner, key, *quantity, SOURCE, now_ms).await?
        }
        // Le Pokémon change de dresseur à la livraison : il n'est retiré de personne.
        Taken::Nothing | Taken::Pokemon(_) => true,
    };
    if done { Ok(()) } else { Err(moved()) }
}

pub(super) async fn credit(
    tx: &mut Conn,
    config: &Pokemon,
    taken: &Taken,
    from: i64,
    to: i64,
    now_ms: i64,
) -> Result<(), UseCaseError> {
    let done = match taken {
        Taken::Nothing => true,
        Taken::Points(points) => {
            points::move_balance(tx, to, *points, Overdraft::Allowed, Source::Trade, now_ms)
                .await?
                .is_some()
        }
        Taken::Item { key, quantity } => {
            let cap = items::get(config, key)
                .and_then(|item| item.cap())
                .map(i64::from);
            inventory::credit(tx, to, key, *quantity, cap, SOURCE, now_ms).await?
        }
        Taken::Pokemon(individual) => {
            // Il arrive comme une capture : verrouillé d'office s'il est shiny ou légendaire.
            let locked = u16::try_from(individual.species)
                .ok()
                .and_then(species::get)
                .is_some_and(|species| locked_by_default(config, species, individual.shiny));
            store::transfer(tx, individual.id, from, to, locked, now_ms).await?
        }
    };
    if done { Ok(()) } else { Err(moved()) }
}
