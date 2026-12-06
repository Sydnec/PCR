//! La revente (`/pk revendre` en v1) : un Pokémon de sa boîte ou un objet de son sac, contre des
//! points. Le retrait, le crédit et le journal tiennent dans une transaction : un crédit qui échoue
//! annule le retrait (la v1 rendait les Pokémon après coup), et deux clics simultanés ne vendent
//! jamais deux fois le même.

use pcr_core::{
    pokemon::{bag::DISABLED, display::display_name, items, sell as rules, species},
    refusal::Refusal,
};
use pcr_db::{
    Conn, DbError,
    points::{self, Overdraft, Source},
    pokemon::{
        items as inventory,
        pc::{self as boxes, Group},
        sell::{self as sales, Sale},
    },
};

use crate::{App, error::UseCaseError};

/// Une vente conclue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sold {
    /// « **2× Roucool ♂** » : la quantité et le nom d'un seul tenant.
    pub what: String,
    pub quantity: i64,
    /// Le prix d'un exemplaire.
    pub unit: i64,
    pub points: i64,
}

/// Une revente par lot d'individus désignés : chacun vendu ou refusé avec sa raison.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Many {
    /// Les identifiants vendus, dans l'ordre demandé.
    pub sold: Vec<i64>,
    pub points: i64,
    /// `(identifiant, raison)` de ceux qui restent.
    pub refused: Vec<(i64, String)>,
    /// Une panne a arrêté le lot : les suivants n'ont pas été tentés.
    pub failed: bool,
}

/// Ce que rapporterait le Pokémon `id` de la boîte de `user`, avant la confirmation : les refus de
/// la vente se disent tout de suite (la v1 n'offrait que les individus revendables), sans rien écrire.
pub async fn quote(app: &App, user: i64, id: i64) -> Result<i64, UseCaseError> {
    let config = app.game_config();
    if !config.pokemon.enabled {
        return Err(UseCaseError::refused(DISABLED));
    }
    let mut conn = app.db.reader().acquire().await.map_err(DbError::from)?;
    let found = boxes::get(&mut conn, id)
        .await?
        .filter(|found| found.user == user)
        .ok_or_else(|| UseCaseError::refused(rules::kept(id)))?;
    let species = u16::try_from(found.species)
        .ok()
        .and_then(species::get)
        .ok_or_else(|| UseCaseError::refused(rules::kept(id)))?;
    let price = i64::from(rules::pokemon_price(&config.pokemon, species, found.shiny));
    if price <= 0 {
        return Err(UseCaseError::refused(rules::not_for_sale(species.name)));
    }
    if found.locked {
        return Err(UseCaseError::refused(rules::locked(id)));
    }
    let whole_species = Group {
        species: found.species,
        shiny: None,
        id: None,
        sex: None,
        fertile: None,
        with_locked: true,
    };
    if boxes::count_group(&mut conn, user, whole_species)
        .await?
        .owned
        < 2
    {
        return Err(UseCaseError::refused(rules::kept(id)));
    }
    Ok(price)
}

/// Ce que rapporterait la revente des individus `ids` (points, nombre vendu), avant la
/// confirmation, sans rien écrire : les mêmes refus que [`individual`], et le dernier de chaque espèce
/// reste même quand toute l'espèce est choisie (le récapitulatif de la boîte sur Discord).
pub async fn quote_many(app: &App, user: i64, ids: &[i64]) -> Result<(i64, usize), DbError> {
    let config = app.game_config();
    let mut conn = app.db.reader().acquire().await?;
    let mut leaving: std::collections::HashMap<i64, i64> = std::collections::HashMap::new();
    let (mut points, mut count) = (0_i64, 0_usize);
    let mut seen = std::collections::HashSet::new();
    for &id in ids.iter().filter(|id| seen.insert(**id)) {
        let Some(found) = boxes::get(&mut conn, id)
            .await?
            .filter(|found| found.user == user && !found.locked)
        else {
            continue;
        };
        let Some(species) = u16::try_from(found.species).ok().and_then(species::get) else {
            continue;
        };
        let price = i64::from(rules::pokemon_price(&config.pokemon, species, found.shiny));
        if price <= 0 {
            continue;
        }
        let whole_species = Group {
            species: found.species,
            shiny: None,
            id: None,
            sex: None,
            fertile: None,
            with_locked: true,
        };
        let owned = boxes::count_group(&mut conn, user, whole_species)
            .await?
            .owned;
        let gone = leaving.entry(found.species).or_default();
        if owned - *gone < 2 {
            continue;
        }
        *gone += 1;
        points = points.saturating_add(price);
        count += 1;
    }
    Ok((points, count))
}

/// Revend le Pokémon `id` de la boîte de `user`, s'il n'est ni verrouillé ni le dernier de son
/// espèce, et si son espèce a un prix. Tout se revérifie ici : la confirmation a pu attendre.
pub async fn individual(app: &App, user: i64, id: i64) -> Result<Sold, UseCaseError> {
    let config = app.game_config();
    if !config.pokemon.enabled {
        return Err(UseCaseError::refused(DISABLED));
    }
    let now = app.clock.now().as_millisecond();
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    let found = boxes::get(&mut tx, id)
        .await?
        .filter(|found| found.user == user)
        .ok_or_else(|| UseCaseError::refused(rules::kept(id)))?;
    let species = u16::try_from(found.species)
        .ok()
        .and_then(species::get)
        .ok_or_else(|| UseCaseError::refused(rules::kept(id)))?;
    let price = i64::from(rules::pokemon_price(&config.pokemon, species, found.shiny));
    if price <= 0 {
        return Err(UseCaseError::refused(rules::not_for_sale(species.name)));
    }
    let group = Group {
        species: found.species,
        shiny: Some(found.shiny),
        id: Some(id),
        sex: None,
        fertile: None,
        with_locked: false,
    };
    let taken = boxes::take(&mut tx, user, group, 1).await?;
    let Some(sold) = taken.first() else {
        // La vraie raison : un verrou se lève, un dernier reste.
        return Err(UseCaseError::refused(if found.locked {
            rules::locked(id)
        } else {
            rules::kept(id)
        }));
    };
    let sex = sold.sex.as_deref().and_then(species::Sex::from_code);
    let name = display_name(species, sold.shiny, sex, sold.form.as_deref());
    pay(&mut tx, user, found.species, found.shiny, 1, price, now).await?;
    tx.commit().await.map_err(DbError::from)?;
    Ok(Sold {
        what: rules::pokemon_lot(1, &name),
        quantity: 1,
        unit: price,
        points: price,
    })
}

/// Revend `quantity` normaux de l'espèce `species`, les moins précieux d'abord : un shiny se choisit,
/// il ne part jamais dans le lot (`/pk revendre pokemon` sans individu).
pub async fn group(
    app: &App,
    user: i64,
    species: u16,
    quantity: i64,
) -> Result<Sold, UseCaseError> {
    let config = app.game_config();
    if !config.pokemon.enabled {
        return Err(UseCaseError::refused(DISABLED));
    }
    let species =
        species::get(species).ok_or_else(|| UseCaseError::refused(rules::UNKNOWN_SPECIES))?;
    if quantity <= 0 {
        return Err(UseCaseError::refused(rules::BAD_QUANTITY));
    }
    let unit = i64::from(rules::pokemon_price(&config.pokemon, species, false));
    if unit <= 0 {
        return Err(UseCaseError::refused(rules::not_for_sale(species.name)));
    }
    let points = unit.saturating_mul(quantity);
    let now = app.clock.now().as_millisecond();
    let group = Group {
        species: i64::from(species.id),
        shiny: Some(false),
        id: None,
        sex: None,
        fertile: None,
        with_locked: false,
    };
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    if boxes::take(&mut tx, user, group, quantity)
        .await?
        .is_empty()
    {
        // Le refus est le même quelle qu'en soit la cause : on relit pour le dire avec les chiffres.
        let count = boxes::count_group(&mut tx, user, group).await?;
        return Err(UseCaseError::refused(rules::not_enough(
            species.name,
            count.owned,
            count.spare,
            count.locked,
            quantity,
        )));
    }
    pay(
        &mut tx,
        user,
        i64::from(species.id),
        false,
        quantity,
        points,
        now,
    )
    .await?;
    tx.commit().await.map_err(DbError::from)?;
    Ok(Sold {
        what: rules::pokemon_lot(quantity, species.name),
        quantity,
        unit,
        points,
    })
}

/// Revend les individus `ids` l'un après l'autre (le récapitulatif du parc, `/api/me/sell-many`) :
/// chacun dans sa transaction, par le chemin de [`individual`]. Un refus n'arrête pas les autres ;
/// une panne arrête le lot, ce qui est vendu le reste, et le reste est dit non revendu.
pub async fn many(app: &App, user: i64, ids: &[i64]) -> Many {
    let mut report = Many::default();
    let mut seen = std::collections::HashSet::new();
    let ids: Vec<i64> = ids.iter().copied().filter(|id| seen.insert(*id)).collect();
    for (index, &id) in ids.iter().enumerate() {
        // Le chemin des commandes : un individu se désigne parmi les siens d'abord.
        let sold = match super::pc::individual(app, user, id).await {
            Ok(_) => individual(app, user, id).await,
            Err(error) => Err(error),
        };
        match sold {
            Ok(sold) => {
                report.sold.push(id);
                report.points = report.points.saturating_add(sold.points);
            }
            Err(UseCaseError::Refused(refusal)) => {
                report.refused.push((id, refusal.text().to_owned()));
            }
            Err(UseCaseError::Db(error)) => {
                tracing::error!(?error, "selling a lot failed");
                report.failed = true;
                report
                    .refused
                    .extend(ids[index..].iter().map(|&id| (id, rules::not_sold(id))));
                break;
            }
        }
    }
    report
}

/// Le crédit et le journal d'une vente de Pokémon, dans sa transaction.
async fn pay(
    tx: &mut Conn,
    user: i64,
    species: i64,
    shiny: bool,
    quantity: i64,
    points: i64,
    now: i64,
) -> Result<(), DbError> {
    points::move_balance(tx, user, points, Overdraft::Allowed, Source::Sell, now).await?;
    sales::record(
        tx,
        Sale {
            user,
            species,
            shiny,
            quantity,
            points,
            sold_at: now,
        },
    )
    .await
}

/// Revend `quantity` de l'objet `key` du sac de `user`, au prix du catalogue.
pub async fn item(app: &App, user: i64, key: &str, quantity: i64) -> Result<Sold, UseCaseError> {
    let config = app.game_config();
    if !config.pokemon.enabled {
        return Err(UseCaseError::refused(DISABLED));
    }
    let item = items::get(&config.pokemon, key)
        .ok_or_else(|| UseCaseError::refused(rules::UNKNOWN_ITEM))?;
    if quantity <= 0 {
        return Err(UseCaseError::refused(rules::BAD_ITEM_QUANTITY));
    }
    let unit = i64::from(item.sell_value());
    if unit <= 0 {
        return Err(UseCaseError::refused(rules::not_for_sale(item.label)));
    }
    let points = unit.saturating_mul(quantity);
    let now = app.clock.now().as_millisecond();
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    if !inventory::consume(&mut tx, user, item.key, quantity, SOURCE, now).await? {
        return Err(Refusal::new(rules::missing_items(quantity, item.emoji, item.label)).into());
    }
    points::move_balance(&mut tx, user, points, Overdraft::Allowed, Source::Sell, now).await?;
    tx.commit().await.map_err(DbError::from)?;
    Ok(Sold {
        what: rules::item_lot(quantity, item.emoji, item.label),
        quantity,
        unit,
        points,
    })
}

/// La source d'un objet revendu dans le journal des objets, celle de la v1.
const SOURCE: &str = "vente";

#[cfg(test)]
mod tests;
