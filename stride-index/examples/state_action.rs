//! Generic `StateAction<S, A>` composition with nested structs, binned floats,
//! payload-carrying enums, and subview argmax over a flat Q-table.

use stride_index::{StrideIndex, StrideView, binned_f32, primitives::BoundedI32};

#[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)]
pub struct StateAction<S: StrideIndex, A: StrideIndex> {
    pub state: S,
    pub action: A,
}

binned_f32!(Health, 0.0, 100.0, 5);

#[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)]
pub enum Facing {
    North,
    East,
    South,
    West,
}

#[derive(Clone, Copy, Debug, PartialEq, StrideIndex)]
pub struct State {
    pub x: BoundedI32<0, 9>,
    pub y: BoundedI32<0, 9>,
    pub facing: Facing,
    pub hp: Health,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)]
pub enum Action {
    Wait,
    Move {
        dx: BoundedI32<-1, 1>,
        dy: BoundedI32<-1, 1>,
    },
    Cast(BoundedI32<0, 3>),
}

fn main() {
    type QKey = StateAction<State, Action>;
    assert_eq!(QKey::CARDINALITY, 10 * 10 * 4 * 5 * (1 + 9 + 4)); // 28,000

    let mut q_table = vec![0.0_f32; QKey::CARDINALITY];

    let state = State {
        x: 3.into(),
        y: 7.into(),
        facing: Facing::North,
        hp: 85.0.into(),
    };
    let target = Action::Cast(2.into());
    q_table[QKey { state, action: target }.index()] = 1.0;

    // Fix `state` and sweep all 14 actions in-place via the subview:
    let mut view = QKey {
        state,
        action: Action::Wait,
    }
    .to_view();

    let best_action = view
        .action
        .range()
        .map(|a| {
            view.action.set_unchecked(a);
            (a, q_table[view.index()])
        })
        .max_by(|(_, q1), (_, q2)| q1.total_cmp(q2))
        .map(|(a, _)| Action::from_index_unchecked(a))
        .unwrap();

    assert_eq!(best_action, target);
    println!(
        "Q-table size: {}, best action for state: {:?}",
        QKey::CARDINALITY,
        best_action
    );
}
