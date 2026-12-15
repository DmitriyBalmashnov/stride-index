// stride-index/tests/suites/struct_cursor_tests.rs

use stride_index::StrideCursor;
use stride_index::{
    DynStrideIndex, StrideIndex, binned_f64,
    primitives::{BoundedI32, DynBoundedI32, DynBoundedI32Spec},
};

binned_f64!(Pos, -2.0, 2.0, 4);

#[derive(Clone, Copy, Debug, PartialEq, StrideIndex)]
struct RobotState {
    pub x: Pos,
    pub step: BoundedI32<0, 4>,
}

#[test]
fn test_static_cursor_sweep() {
    let state = RobotState {
        x: Pos::from(0.0),
        step: 2.into(),
    };

    // 1. Create a cursor from a static state
    let mut cursor = state.to_cursor();
    assert_eq!(cursor.x.get(), 2);
    assert_eq!(cursor.step.get(), 2);

    // 2. Perform a sweep over the step range directly on the cursor
    let mut visited_indices = Vec::new();
    for step_idx in cursor.step.range() {
        cursor.step.set(step_idx);
        visited_indices.push(cursor.index());
    }

    // Strides: step has stride 1, so sequential step indices increase by 1
    assert_eq!(visited_indices, vec![10, 11, 12, 13, 14]);

    // 3. Reconstruct back to high-level struct
    let reconstructed = cursor.item();
    assert_eq!(reconstructed.step.get(), 4);
}

#[derive(Clone, Copy, Debug, PartialEq, DynStrideIndex)]
struct DynRobotState {
    pub x: DynBoundedI32,
    pub y: DynBoundedI32,
}

#[test]
fn test_dynamic_cursor_sweep() {
    let spec = DynRobotStateSpec {
        x: DynBoundedI32Spec::new(0, 2),
        y: DynBoundedI32Spec::new(0, 3),
    };

    let state = DynRobotState {
        x: DynBoundedI32(1),
        y: DynBoundedI32(2),
    };

    // 1. Create a dynamic cursor
    let mut cursor = state.to_cursor_with(&spec);
    assert_eq!(cursor.x.get(), 1);
    assert_eq!(cursor.y.get(), 2);

    // 2. Sweep across y
    let mut visited = Vec::new();
    for y_idx in cursor.y.range() {
        cursor.y.set(y_idx);
        visited.push(cursor.index());
    }

    // x has index 1 and y has cardinality 4 (0..=3), so index = 1 * 4 + y_idx
    assert_eq!(visited, vec![4, 5, 6, 7]);

    // 3. Reconstruct back
    let reconstructed = cursor.item();
    assert_eq!(reconstructed.y.0, 3);
}
