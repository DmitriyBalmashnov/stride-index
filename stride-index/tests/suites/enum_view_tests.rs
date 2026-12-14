// stride-index/tests/enum_view_tests.rs

use stride_index::StrideView;
use stride_index::{
    DynStrideIndex, StrideIndex,
    primitives::{BoundedI32, DynBoundedI32, DynBoundedI32Spec},
};

#[derive(Clone, Copy, Debug, PartialEq, StrideIndex)]
pub enum Action {
    Idle,
    Walk(BoundedI32<0, 3>),
    Teleport {
        x: BoundedI32<0, 9>,
        y: BoundedI32<0, 9>,
    },
}

#[test]
fn test_static_enum_views() {
    let action = Action::Teleport {
        x: 3.into(),
        y: 4.into(),
    };

    // 1. Convert to view
    let view = action.to_view();

    // Total offsets: Idle = 1, Walk = 4.
    // Teleport base offset = 5. Inner index = 3 * 10 + 4 = 34.
    // Total index = 39.
    assert_eq!(view.index(), 39);
    assert_eq!(action.index(), 39);

    // 2. Reconstruct from view
    let reconstructed = Action::from_view(view);
    assert_eq!(action, reconstructed);
}

#[derive(Clone, Copy, Debug, PartialEq, DynStrideIndex)]
pub enum DynAction {
    Idle,
    Move(DynBoundedI32),
}

#[test]
fn test_dynamic_enum_views() {
    let spec = DynActionSpec {
        move_spec: DynBoundedI32Spec::new(0, 4),
    };

    // 1. Total cardinality: 1 (Idle) + 5 (Move) = 6
    assert_eq!(DynAction::cardinality(&spec), 6);

    let action = DynAction::Move(DynBoundedI32(2));

    // 2. Convert to view
    let view = action.to_view_with(&spec);

    // 3. View indexing takes &spec cleanly
    assert_eq!(view.index(), 3); // Idle (1) + Move index (2) = 3!
    assert_eq!(action.index_with(&spec), 3);

    // 4. Reconstruct from view
    let reconstructed = DynAction::from_view_with(view, &spec);
    assert_eq!(action, reconstructed);

    // 5. Full round-trip test from index 0 to 5
    assert_eq!(
        DynAction::from_index_with(0, &spec).unwrap(),
        DynAction::Idle
    );
    assert_eq!(
        DynAction::from_index_with(3, &spec).unwrap(),
        DynAction::Move(DynBoundedI32(2))
    );
    assert!(DynAction::from_index_with(6, &spec).is_err());
    assert_eq!(
        DynAction::from_index_clamped_with(100, &spec),
        DynAction::Move(DynBoundedI32(4))
    );
}
