use std::collections::HashMap;

use origa::domain::{CardType, Step, StudyCard};
use ulid::Ulid;

/// Controls whether `card_list_view` renders a flat list or splits cards into
/// step groups (A1-1 first, Other last; uwuwu#3164).
#[derive(Clone, Copy)]
pub enum ListGrouping {
    Flat,
    ByStep { card_type: CardType },
}

/// Stable sort rank for a card's step. Lower rank renders first.
/// Cards without a step (`None`: excluded or stepless) go last as "Other".
pub fn group_rank(step: &Option<Step>) -> usize {
    step.map_or(super::OTHER_RANK, |step| step.index())
}

/// Type alias for the card_id -> Optional level lookup built once per page
/// load and reused across filter/search recomputations.
pub type StepIndex = HashMap<Ulid, Option<Step>>;

/// Abstraction over anything that exposes a `Ulid` card id, so the sorter
/// works for `StudyCard` as well as test stubs.
pub trait CardIdLike {
    fn card_id(&self) -> Ulid;
}

impl CardIdLike for StudyCard {
    fn card_id(&self) -> Ulid {
        *StudyCard::card_id(self)
    }
}

/// Orders `cards` by group first (N5 -> Other) then by `card_id` within a
/// group. Pure function — no Leptos primitives, fully unit-testable.
///
/// `index` must contain an entry for every `card_id` in `cards`; missing
/// entries are treated as "Other".
pub fn order_cards_by_group<C>(cards: &[C], index: &StepIndex) -> Vec<C>
where
    C: Clone + CardIdLike,
{
    let mut sorted: Vec<C> = cards.to_vec();
    sorted.sort_by(|a, b| {
        // `index.get` returns `Option<&Option<JL>>`; deref to `&Option<JL>`
        // explicitly so the types align with `group_rank`.
        let rank_a = index
            .get(&a.card_id())
            .map_or(super::OTHER_RANK, group_rank);
        let rank_b = index
            .get(&b.card_id())
            .map_or(super::OTHER_RANK, group_rank);
        rank_a
            .cmp(&rank_b)
            .then_with(|| a.card_id().cmp(&b.card_id()))
    });
    sorted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone)]
    struct Stub {
        id: Ulid,
    }
    impl CardIdLike for Stub {
        fn card_id(&self) -> Ulid {
            self.id
        }
    }

    fn stub(byte: u8) -> Stub {
        // Build a deterministic Ulid from a single byte so card_ids compare
        // the same way as the byte — keeps the within-group ordering obvious.
        let mut bytes = [0u8; 16];
        bytes[15] = byte;
        Stub {
            id: Ulid::from_bytes(bytes),
        }
    }

    fn index_of(items: &[(u8, Option<Step>)]) -> StepIndex {
        items
            .iter()
            .map(|(b, level)| (stub(*b).id, *level))
            .collect()
    }

    #[test]
    fn group_rank_orders_steps_with_other_last() {
        // Assert — strictly ascending ranks per documented order
        assert_eq!(group_rank(&Some(Step::A1_1)), 0);
        assert_eq!(group_rank(&Some(Step::A1_2)), 1);
        assert_eq!(group_rank(&Some(Step::C1_3)), 14);
        assert_eq!(group_rank(&Some(Step::C2)), 15);
        assert_eq!(group_rank(&None), 16);
    }

    #[test]
    fn order_cards_by_group_sorts_by_step_first() {
        // Arrange — C2 card comes first in source, must move to the end
        let cards = vec![stub(1), stub(2)];
        let index = index_of(&[(1, Some(Step::C2)), (2, Some(Step::A1_1))]);

        // Act
        let ordered = order_cards_by_group(&cards, &index);

        // Assert — A1-1 (rank 0) before C2 (rank 15)
        assert_eq!(ordered[0].id, stub(2).id);
        assert_eq!(ordered[1].id, stub(1).id);
    }

    #[test]
    fn order_cards_by_group_preserves_card_id_order_within_group() {
        // Arrange — two A1-1 cards, ids 10 and 20, source order reversed
        let cards = vec![stub(20), stub(10)];
        let index = index_of(&[(10, Some(Step::A1_1)), (20, Some(Step::A1_1))]);

        // Act
        let ordered = order_cards_by_group(&cards, &index);

        // Assert — within A1-1, smaller card_id first
        assert_eq!(ordered[0].id, stub(10).id);
        assert_eq!(ordered[1].id, stub(20).id);
    }

    #[test]
    fn order_cards_by_group_other_goes_last() {
        // Arrange — mix of steps including None (Other)
        let cards = vec![stub(1), stub(2), stub(3), stub(4), stub(5), stub(6)];
        let index = index_of(&[
            (1, None),
            (2, Some(Step::C2)),
            (3, Some(Step::A1_1)),
            (4, Some(Step::A1_2)),
            (5, None),
            (6, Some(Step::A1_3)),
        ]);

        // Act
        let ordered = order_cards_by_group(&cards, &index);

        // Assert — order: A1-1, A1-2, A1-3, C2, None, None
        let ordered_ids: Vec<u8> = ordered.iter().map(|s| s.id.to_bytes()[15]).collect();
        assert_eq!(ordered_ids, vec![3, 4, 6, 2, 1, 5]);
    }

    #[test]
    fn order_cards_by_group_missing_index_entry_treated_as_other() {
        // Arrange — card_id absent from index must fall into Other group
        let cards = vec![stub(1), stub(2)];
        let index = index_of(&[(1, Some(Step::A1_1))]); // 2 is missing

        // Act
        let ordered = order_cards_by_group(&cards, &index);

        // Assert — A1-1 (1) first, missing (2) last as Other
        assert_eq!(ordered[0].id, stub(1).id);
        assert_eq!(ordered[1].id, stub(2).id);
    }
}
