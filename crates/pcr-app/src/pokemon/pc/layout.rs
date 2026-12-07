//! Le rangement de la boîte PC du site (`modules/pokemon/pc.js` en v1) : lire le PC (et retenir les
//! places qu'il attribue), ranger un Pokémon ou un lot, déplacer, nommer ou archiver une boîte, et
//! verrouiller plusieurs Pokémon d'un coup. Chaque écriture tient dans une transaction de l'écrivain
//! unique : la lecture qui décide et l'écriture qui suit ne peuvent pas être séparées par un autre
//! onglet, d'où l'absence des gardes « a bougé entre-temps » de la v1.

use std::collections::{BTreeMap, BTreeSet};

use pcr_core::pokemon::pc::{
    clean_nickname,
    layout::{self as rules, Bounds, Slot},
};
use pcr_db::{
    Conn, DbError,
    pokemon::{pc as boxes, pc_boxes},
};

use crate::{App, error::UseCaseError};

/// Une boîte telle que le site la montre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoxView {
    pub index: i64,
    pub name: String,
    /// Un nom donné par le dresseur.
    pub custom: bool,
    pub default_name: String,
    pub archived: bool,
}

/// Le PC d'un dresseur : ses boîtes et la case de chacun de ses Pokémon (`id` → case).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pc {
    pub boxes: Vec<BoxView>,
    pub layout: BTreeMap<i64, i64>,
}

/// Ce que lit chaque écriture : les réglages, les boîtes archivées et la disposition.
struct State {
    slots: Vec<Slot>,
    bounds: Bounds,
    settings: BTreeMap<i64, (Option<String>, bool)>,
    archived: BTreeSet<i64>,
    /// La disposition, et les places telles qu'elles sont en base (pour n'écrire que ce qui change).
    layout: BTreeMap<i64, i64>,
    stored: BTreeMap<i64, Option<i64>>,
}

impl State {
    fn box_of(&self, pos: i64) -> i64 {
        self.bounds.box_of(pos)
    }

    fn name(&self, b: i64) -> String {
        self.settings
            .get(&b)
            .and_then(|(name, _)| name.clone())
            .unwrap_or_else(|| rules::default_box_name(b))
    }

    /// Les places à écrire pour que la base suive `layout`.
    fn changes(&self, layout: &BTreeMap<i64, i64>) -> Vec<(i64, i64)> {
        layout
            .iter()
            .filter(|(id, pos)| self.stored.get(id).copied().flatten() != Some(**pos))
            .map(|(id, pos)| (*id, *pos))
            .collect()
    }
}

async fn state(app: &App, conn: &mut Conn, user: i64) -> Result<State, DbError> {
    let bounds = Bounds::of(&app.game_config().pokemon.pc);
    let rows = pc_boxes::slots(conn, user).await?;
    let settings = pc_boxes::settings(conn, user).await?;
    let archived = settings
        .iter()
        .filter(|(_, (_, archived))| *archived)
        .map(|(b, _)| *b)
        .collect();
    let slots: Vec<Slot> = rows
        .iter()
        .map(|row| Slot {
            id: row.id,
            pc_pos: row.pc_pos,
            obtained_at: row.obtained_at,
            species: row.species,
            shiny: row.shiny,
        })
        .collect();
    let layout = rules::layout(&slots, &archived, bounds);
    let stored = rows.into_iter().map(|row| (row.id, row.pc_pos)).collect();
    Ok(State {
        slots,
        bounds,
        settings,
        archived,
        layout,
        stored,
    })
}

/// Le PC de `user`. Un Pokémon arrivé sans place en reçoit une ici, retenue pour la suite (comme en
/// v1) : la lecture passe donc par l'écrivain.
pub async fn read(app: &App, user: i64) -> Result<Pc, DbError> {
    let mut tx = app.db.writer().begin().await?;
    let state = state(app, &mut tx, user).await?;
    pc_boxes::place(&mut tx, user, &state.changes(&state.layout)).await?;
    tx.commit().await?;
    let count = rules::box_count(&state.layout, &state.archived, state.bounds);
    let boxes = (0..count)
        .map(|index| {
            let (name, archived) = state.settings.get(&index).cloned().unwrap_or_default();
            BoxView {
                index,
                custom: name.is_some(),
                name: name.unwrap_or_else(|| rules::default_box_name(index)),
                default_name: rules::default_box_name(index),
                archived,
            }
        })
        .collect();
    Ok(Pc {
        boxes,
        layout: state.layout,
    })
}

fn refused(text: impl Into<String>) -> UseCaseError {
    UseCaseError::refused(text)
}

/// Range le Pokémon `id` à la case `target` ; l'occupant prend la place qu'il quitte, comme dans
/// les jeux.
pub async fn move_one(app: &App, user: i64, id: i64, target: i64) -> Result<(), UseCaseError> {
    let bounds = Bounds::of(&app.game_config().pokemon.pc);
    if !bounds.valid_pos(target) {
        return Err(refused(rules::NO_SUCH_SLOT));
    }
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    let state = state(app, &mut tx, user).await?;
    let Some(&from) = state.layout.get(&id) else {
        return Err(refused(rules::not_yours(id)));
    };
    if from == target {
        return Ok(());
    }
    let mut layout = state.layout.clone();
    if let Some((&occupant, _)) = state.layout.iter().find(|(_, pos)| **pos == target) {
        layout.insert(occupant, from);
    }
    layout.insert(id, target);
    pc_boxes::place(&mut tx, user, &state.changes(&layout)).await?;
    tx.commit().await.map_err(DbError::from)?;
    Ok(())
}

/// Range les Pokémon `ids` dans la boîte `target` : ses cases libres, puis celles des boîtes qui
/// suivent (archivées exceptées), dans l'ordre où ils sont rangés aujourd'hui. Ceux qui y sont déjà
/// restent. Rend combien ont bougé ; faute de place, rien ne bouge et le refus donne les chiffres.
pub async fn move_many(
    app: &App,
    user: i64,
    ids: &[i64],
    target: i64,
) -> Result<usize, UseCaseError> {
    let bounds = Bounds::of(&app.game_config().pokemon.pc);
    if !bounds.valid_box(target) {
        return Err(refused(rules::NO_SUCH_BOX));
    }
    let selected: BTreeSet<i64> = ids.iter().copied().collect();
    if selected.is_empty() {
        return Err(refused(rules::NOTHING_CHOSEN));
    }
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    let state = state(app, &mut tx, user).await?;
    // Dans l'ordre de la demande, comme la v1 : le premier inconnu est nommé.
    if let Some(stranger) = ids.iter().find(|id| !state.layout.contains_key(id)) {
        return Err(refused(rules::not_yours(*stranger)));
    }
    let mut moving: Vec<(i64, i64)> = state
        .layout
        .iter()
        .filter(|(id, pos)| selected.contains(id) && state.box_of(**pos) != target)
        .map(|(id, pos)| (*id, *pos))
        .collect();
    if moving.is_empty() {
        return Ok(0);
    }
    moving.sort_by_key(|(_, pos)| *pos);
    // Les cases que libèrent ceux qui partent comptent comme libres.
    let taken: BTreeSet<i64> = state
        .layout
        .iter()
        .filter(|(id, pos)| !selected.contains(id) || state.box_of(**pos) == target)
        .map(|(_, pos)| *pos)
        .collect();
    let free = rules::free_from(&taken, &state.archived, target, moving.len(), bounds)
        .map_err(|free| refused(rules::no_room(free, &state.name(target), moving.len())))?;
    let mut layout = state.layout.clone();
    for ((id, _), pos) in moving.iter().zip(free) {
        layout.insert(*id, pos);
    }
    // Les arrivants placés par la lecture s'écrivent aussi, mais seul le lot compte comme rangé.
    let moved = moving
        .iter()
        .filter(|(id, _)| state.stored.get(id).copied().flatten() != layout.get(id).copied())
        .count();
    pc_boxes::place(&mut tx, user, &state.changes(&layout)).await?;
    tx.commit().await.map_err(DbError::from)?;
    Ok(moved)
}

/// Range tout le PC de `user` par numéro du Pokédex, boîtes archivées exceptées (voir
/// [`rules::by_number`]). Seulement sur demande : le rangement à la main reste la règle. Rend
/// combien de Pokémon ont changé de case.
pub async fn sort_by_number(app: &App, user: i64) -> Result<usize, UseCaseError> {
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    let state = state(app, &mut tx, user).await?;
    let sorted = rules::by_number(&state.slots, &state.layout, &state.archived, state.bounds);
    let moved = sorted
        .iter()
        .filter(|(id, pos)| state.layout.get(id) != Some(pos))
        .count();
    pc_boxes::place(&mut tx, user, &state.changes(&sorted)).await?;
    tx.commit().await.map_err(DbError::from)?;
    Ok(moved)
}

/// La boîte `from` passe au rang `to` avec son nom, son archivage et ses Pokémon (chacun garde sa
/// case) ; celles d'entre les deux se décalent d'un cran.
pub async fn move_box(app: &App, user: i64, from: i64, to: i64) -> Result<(), UseCaseError> {
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    let state = state(app, &mut tx, user).await?;
    let count = rules::box_count(&state.layout, &state.archived, state.bounds);
    let valid = |b: i64| (0..count).contains(&b);
    if !valid(from) || !valid(to) {
        return Err(refused(rules::NO_SUCH_BOX));
    }
    if from == to {
        return Ok(());
    }
    let slots = state.bounds.slots_per_box;
    let layout: BTreeMap<i64, i64> = state
        .layout
        .iter()
        .map(|(id, pos)| {
            let b = rules::rank_after_move(state.box_of(*pos), from, to);
            (*id, b * slots + pos.rem_euclid(slots))
        })
        .collect();
    pc_boxes::place(&mut tx, user, &state.changes(&layout)).await?;
    let (low, high) = (from.min(to), from.max(to));
    for b in low..=high {
        let source = (low..=high)
            .find(|candidate| rules::rank_after_move(*candidate, from, to) == b)
            .unwrap_or(b);
        let (name, archived) = state.settings.get(&source).cloned().unwrap_or_default();
        pc_boxes::set(&mut tx, user, b, name.as_deref(), archived).await?;
    }
    tx.commit().await.map_err(DbError::from)?;
    Ok(())
}

/// Le nom qu'une boîte porte désormais, et s'il est à elle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    pub name: String,
    pub custom: bool,
}

/// Nomme la boîte `b` (nettoyé comme un surnom) ; un nom vide lui rend son nom par défaut.
pub async fn rename_box(app: &App, user: i64, b: i64, input: &str) -> Result<Named, UseCaseError> {
    let pc = app.game_config().pokemon.pc.clone();
    if !Bounds::of(&pc).valid_box(b) {
        return Err(refused(rules::NO_SUCH_BOX));
    }
    let name = clean_nickname(input, pc.box_name_length).value;
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    let archived = pc_boxes::settings(&mut tx, user)
        .await?
        .get(&b)
        .is_some_and(|(_, archived)| *archived);
    pc_boxes::set(&mut tx, user, b, name.as_deref(), archived).await?;
    tx.commit().await.map_err(DbError::from)?;
    Ok(Named {
        custom: name.is_some(),
        name: name.unwrap_or_else(|| rules::default_box_name(b)),
    })
}

/// Archive la boîte `b`, ou la rend aux autres. Une boîte vide ne s'archive pas : c'est celle qui
/// reçoit, et l'archiver en ferait apparaître une autre, jusqu'au plafond.
pub async fn archive_box(app: &App, user: i64, b: i64, archived: bool) -> Result<(), UseCaseError> {
    let mut tx = app.db.writer().begin().await.map_err(DbError::from)?;
    let state = state(app, &mut tx, user).await?;
    if !state.bounds.valid_box(b) {
        return Err(refused(rules::NO_SUCH_BOX));
    }
    if archived && !state.layout.values().any(|pos| state.box_of(*pos) == b) {
        return Err(refused(rules::EMPTY_BOX));
    }
    let name = state.settings.get(&b).and_then(|(name, _)| name.clone());
    pc_boxes::set(&mut tx, user, b, name.as_deref(), archived).await?;
    tx.commit().await.map_err(DbError::from)?;
    Ok(())
}

/// Verrouille (ou ouvre) les Pokémon `ids` de `user` d'un coup ; rend ceux qui étaient à lui.
pub async fn set_lock(
    app: &App,
    user: i64,
    ids: &[i64],
    locked: bool,
) -> Result<Vec<i64>, DbError> {
    let ids: Vec<i64> = ids
        .iter()
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let mut tx = app.db.writer().begin().await?;
    let touched = boxes::set_lock(&mut tx, user, &ids, locked).await?;
    tx.commit().await?;
    Ok(touched)
}

#[cfg(test)]
mod tests;
