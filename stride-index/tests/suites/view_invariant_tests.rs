use stride_index::prelude::*;
use stride_index::{
    DynStrideIndex, StrideIndex, binned_f64,
    primitives::{BoundedI32, DynBoundedI32, DynBoundedI32Spec},
};

binned_f64!(GridPos, -2.0, 2.0, 4);

// =========================================================================
// 1. Static Invariants (Struct & Enum with mixed variants)
// =========================================================================

#[derive(Clone, Copy, Debug, PartialEq, StrideIndex)]
struct StaticStruct {
    pub pos: GridPos,
    pub step: BoundedI32<0, 3>,
}

#[derive(Clone, Copy, Debug, PartialEq, StrideIndex)]
enum StaticEnum {
    Idle,
    Walk(BoundedI32<0, 2>),
    Teleport {
        x: BoundedI32<0, 2>,
        y: BoundedI32<0, 2>,
    },
}

#[test]
fn test_static_struct_invariants() {
    for i in 0..StaticStruct::CARDINALITY {
        let state = StaticStruct::from_index(i).unwrap();
        let view = state.to_view();

        // 1. Invariant: Index parity
        assert_eq!(state.index(), i, "Static struct index failed at {}", i);
        assert_eq!(view.index(), i, "Static struct view index failed at {}", i);

        // 2. Invariant: Round-trip view reconstruction
        assert_eq!(
            StaticStruct::from_view(view),
            state,
            "Static struct from_view failed at {}",
            i
        );
    }
    assert!(StaticStruct::from_index(StaticStruct::CARDINALITY).is_err());
}

#[test]
fn test_static_enum_invariants() {
    for i in 0..StaticEnum::CARDINALITY {
        let action = StaticEnum::from_index(i).unwrap();
        let view = action.to_view();

        // 1. Invariant: Index parity across all variant offsets
        assert_eq!(action.index(), i, "Static enum index failed at {}", i);
        assert_eq!(view.index(), i, "Static enum view index failed at {}", i);

        // 2. Invariant: Round-trip view reconstruction
        assert_eq!(
            StaticEnum::from_view(view),
            action,
            "Static enum from_view failed at {}",
            i
        );
    }
    assert!(StaticEnum::from_index(StaticEnum::CARDINALITY).is_err());
}

// =========================================================================
// 2. Dynamic Invariants (Struct & Enum)
// =========================================================================

#[derive(Clone, Copy, Debug, PartialEq, DynStrideIndex)]
struct DynamicStruct {
    pub x: DynBoundedI32,
    pub y: DynBoundedI32,
}

#[test]
fn test_dynamic_struct_invariants() {
    let spec = DynamicStructSpec {
        x: DynBoundedI32Spec::new(-2, 2),  // 5 elements
        y: DynBoundedI32Spec::new(10, 13), // 4 elements
    };
    let card = DynamicStruct::cardinality(&spec);
    assert_eq!(card, 20);

    for i in 0..card {
        let state = DynamicStruct::from_index_with(i, &spec).unwrap();
        let view = state.to_view_with(&spec);

        // 1. Invariant: Dynamic index parity
        assert_eq!(
            state.index_with(&spec),
            i,
            "Dynamic struct index failed at {}",
            i
        );
        assert_eq!(view.index(), i, "Dynamic struct view index failed at {}", i);

        // 2. Invariant: Round-trip view reconstruction with spec
        assert_eq!(
            DynamicStruct::from_view_with(view, &spec),
            state,
            "Dynamic struct from_view failed at {}",
            i
        );
    }
    assert!(DynamicStruct::from_index_with(card, &spec).is_err());
}

#[derive(Clone, Copy, Debug, PartialEq, DynStrideIndex)]
enum DynamicEnum {
    Idle,
    Walk(DynBoundedI32),
    Teleport { x: DynBoundedI32, y: DynBoundedI32 },
}

#[test]
fn test_dynamic_enum_full_space_invariant_sweep() {
    // 1. Configure the full space across all variants simultaneously
    let spec = DynamicEnumSpec {
        walk_spec: DynBoundedI32Spec::new(0, 2), // 3 elements (indices 1, 2, 3)
        teleport_spec: DynamicEnumTeleportSpec {
            x: DynBoundedI32Spec::new(-1, 1), // 3 elements
            y: DynBoundedI32Spec::new(0, 1),  // 2 elements
        }, // 3 * 2 = 6 elements (indices 4, 5, 6, 7, 8, 9)
    };

    // 2. Cardinality: 1 (Idle) + 3 (Walk) + 6 (Teleport) = 10 total states
    let card = DynamicEnum::cardinality(&spec);
    assert_eq!(card, 10);

    // 3. Sweep every single integer index in the entire space
    for i in 0..card {
        let action = DynamicEnum::from_index_with(i, &spec).unwrap();
        let view = action.to_view_with(&spec);

        // Invariant 1: Index parity between the enum and the clean view
        assert_eq!(
            action.index_with(&spec),
            i,
            "Dynamic enum index mismatch at {}",
            i
        );
        assert_eq!(view.index(), i, "Dynamic enum view index mismatch at {}", i);

        // Invariant 2: Round-trip view reconstruction
        assert_eq!(
            DynamicEnum::from_view_with(view, &spec),
            action,
            "Dynamic enum from_view mismatch at {}",
            i
        );

        // Invariant 3: Bijective round-trip index decoding
        assert_eq!(
            DynamicEnum::from_index_with(action.index_with(&spec), &spec).unwrap(),
            action,
            "Dynamic enum from_index round-trip failed at {}",
            i
        );
    }
    assert!(DynamicEnum::from_index_with(card, &spec).is_err());
}
