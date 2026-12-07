//! Valeurs de référence de la v1 (`test/pc-showcase.test.js`, « la disposition » et « archiver »).

use super::*;

const PC: Bounds = Bounds {
    slots_per_box: 30,
    min_boxes: 8,
    max_boxes: 60,
};

fn slot(id: i64, pos: Option<i64>, obtained: i64) -> Slot {
    Slot {
        id,
        pc_pos: pos,
        obtained_at: obtained,
        species: 16,
        shiny: false,
    }
}

fn at(id: i64, pos: Option<i64>) -> Slot {
    slot(id, pos, id)
}

fn none() -> BTreeSet<i64> {
    BTreeSet::new()
}

#[test]
fn each_keeps_its_slot_and_a_newcomer_takes_the_first_free_one() {
    let layout = layout(&[at(1, Some(0)), at(2, Some(2)), at(3, None)], &none(), PC);
    assert_eq!(layout, BTreeMap::from([(1, 0), (2, 2), (3, 1)]));
}

#[test]
fn without_any_slot_arrival_decides() {
    let rows = [slot(1, None, 30), slot(2, None, 10), slot(3, None, 20)];
    assert_eq!(
        layout(&rows, &none(), PC),
        BTreeMap::from([(2, 0), (3, 1), (1, 2)])
    );
}

#[test]
fn a_disputed_slot_goes_to_the_oldest_and_nobody_is_lost() {
    let layout = layout(
        &[at(5, Some(3)), at(2, Some(3)), at(9, Some(3))],
        &none(),
        PC,
    );
    assert_eq!(layout[&2], 3);
    assert_eq!(layout.values().collect::<BTreeSet<_>>().len(), 3);
}

#[test]
fn a_negative_slot_is_no_slot() {
    let layout = layout(&[at(1, Some(-4)), at(2, None)], &none(), PC);
    assert_eq!(layout.values().copied().collect::<Vec<_>>(), [0, 1]);
}

#[test]
fn a_loser_of_a_disputed_slot_avoids_archived_boxes() {
    let archived = BTreeSet::from([0]);
    let layout = layout(&[slot(1, Some(0), 1), slot(2, Some(0), 2)], &archived, PC);
    assert_eq!(layout[&2], 30);
}

#[test]
fn a_full_pc_uses_an_archived_box_then_goes_past_the_ceiling() {
    let tiny = Bounds {
        slots_per_box: 2,
        min_boxes: 2,
        max_boxes: 2,
    };
    let archived = BTreeSet::from([0]);
    let rows = [
        slot(1, Some(0), 1),
        slot(2, Some(2), 2),
        slot(3, Some(3), 3),
        slot(4, None, 9),
    ];
    assert_eq!(
        layout(&rows, &archived, tiny)[&4],
        1,
        "la case libre de la boîte archivée"
    );
    let mut more = rows.to_vec();
    more.push(slot(5, None, 10));
    assert_eq!(layout(&more, &archived, tiny)[&5], 4, "au-delà du plafond");
}

#[test]
fn there_is_always_an_empty_ordinary_box_after_the_last() {
    assert_eq!(box_count(&BTreeMap::new(), &none(), PC), 8);
    let last = BTreeMap::from([(1, 30 * 8)]);
    assert_eq!(box_count(&last, &none(), PC), 10);
    assert_eq!(box_count(&last, &BTreeSet::from([8]), PC), 10);
    let moved = BTreeMap::from([(1, 30 * 9)]);
    assert_eq!(
        box_count(&moved, &BTreeSet::from([8, 9]), PC),
        11,
        "la dernière vide est archivée : il en vient une"
    );
}

#[test]
fn a_lot_fills_the_target_then_the_next_ordinary_boxes() {
    let tiny = Bounds {
        slots_per_box: 2,
        min_boxes: 2,
        max_boxes: 4,
    };
    let taken = BTreeSet::from([0, 2]);
    let archived = BTreeSet::from([1]);
    assert_eq!(free_from(&taken, &archived, 0, 3, tiny), Ok(vec![1, 4, 5]));
    assert_eq!(free_from(&taken, &archived, 0, 6, tiny), Err(5));
}

#[test]
fn a_moved_box_shifts_those_in_between() {
    let ranks: Vec<i64> = (0..5).map(|b| rank_after_move(b, 1, 3)).collect();
    assert_eq!(ranks, [0, 3, 1, 2, 4]);
    let ranks: Vec<i64> = (0..5).map(|b| rank_after_move(b, 3, 1)).collect();
    assert_eq!(ranks, [0, 2, 3, 1, 4]);
}

#[test]
fn the_refusal_gives_the_figures() {
    assert_eq!(
        no_room(1, "Boîte 2", 3),
        "Il ne reste que 1 case libre à partir de « Boîte 2 » (boîtes archivées non comprises), et \
         tu en ranges 3."
    );
}

fn mon(id: i64, pos: i64, species: i64, shiny: bool) -> Slot {
    Slot {
        id,
        pc_pos: Some(pos),
        obtained_at: id,
        species,
        shiny,
    }
}

#[test]
fn sorting_by_number_packs_the_boxes_and_skips_the_archived_ones() {
    let small = Bounds {
        slots_per_box: 2,
        min_boxes: 1,
        max_boxes: 10,
    };
    // Boîte 1 archivée (cases 2 et 3) : Mew y reste, et le rangement la saute.
    let slots = [
        mon(1, 0, 25, false),
        mon(2, 1, 1, true),
        mon(3, 2, 151, false),
        mon(4, 5, 1, false),
        mon(5, 9, 4, false),
        mon(6, 4, 25, false),
    ];
    let layout = layout(&slots, &BTreeSet::from([1]), small);
    let sorted = by_number(&slots, &layout, &BTreeSet::from([1]), small);
    assert_eq!(
        sorted,
        BTreeMap::from([(4, 0), (2, 1), (3, 2), (5, 4), (1, 5), (6, 6)])
    );
}
