use rstest::rstest;
use stride_index::{
    DynStrideIndex, StrideIndex, StrideView, binned_f64,
    primitives::{BoundedI32, DynBoundedI32, DynBoundedI32Spec},
};

// =========================================================================
// Test Types

binned_f64!(SmallBinned, -8.0, 7.0, 3);
binned_f64!(TinyBinned, 0., 10., 2);

// --- Static Types ---

// 1. Static Named Struct (2 fields + negative bounds)
#[derive(StrideIndex, Debug, PartialEq, Clone)]
struct SmallSpace {
    x: SmallBinned,
    y: BoundedI32<-3, 3>,
}

// 2. Static Named Struct (3 fields)
#[derive(StrideIndex, Debug, PartialEq, Clone)]
struct Named3DSpace {
    x: BoundedI32<0, 2>,  // Card = 3
    y: BoundedI32<-1, 1>, // Card = 3
    z: BoundedI32<0, 3>,  // Card = 4
}

// 3. Static Tuple Struct (2 fields)
#[derive(StrideIndex, Debug, PartialEq, Clone)]
struct TupleSpace(BoundedI32<0, 4>, BoundedI32<0, 2>);

// 4. Static Multi-variant Enum (Unit, Tuple, Named variants)
#[derive(StrideIndex, Debug, PartialEq, Clone)]
enum Command {
    Quit,                                        // Variant 0: Card = 1
    Pause,                                       // Variant 1: Card = 1
    Move(BoundedI32<-10, -9>, BoundedI32<0, 1>), // Variant 2: Card = 2 * 2 = 4
    Write {
        id: BoundedI32<0, 2>, // Variant 3: Card = 3 * 2 = 6
        val: TinyBinned,
    },
}

// --- Dynamic Types ---

// 5. Dynamic 2-Field Struct
#[derive(DynStrideIndex, Debug, PartialEq, Clone)]
struct DynamicSmallSpace {
    x: DynBoundedI32,
    y: DynBoundedI32,
}

// 6. Dynamic 3-Field Named Struct (NEW)
#[derive(DynStrideIndex, Debug, PartialEq, Clone)]
struct Dynamic3DSpace {
    x: DynBoundedI32,
    y: DynBoundedI32,
    z: DynBoundedI32,
}

// 7. Dynamic 3-Field Tuple Struct (NEW)
#[derive(DynStrideIndex, Debug, PartialEq, Clone)]
struct Dynamic3DTuple(DynBoundedI32, DynBoundedI32, DynBoundedI32);

// 8. Dynamic Multi-variant Enum with 3-Member Variants (NEW)
#[derive(DynStrideIndex, Debug, PartialEq, Clone)]
enum DynamicCommand {
    Quit,                                              // Variant 0: Card = 1
    Pause,                                             // Variant 1: Card = 1
    Move(DynBoundedI32, DynBoundedI32, DynBoundedI32), // Variant 2 (3 members)
    Write {
        // Variant 3 (3 members)
        id: DynBoundedI32,
        layer: DynBoundedI32,
        val: DynBoundedI32,
    },
}

// 9. Dynamic Enum nesting a derived Dynamic Struct
#[derive(DynStrideIndex, Debug, PartialEq, Clone)]
enum DynamicNestedEnum {
    Idle,
    Move(DynamicSmallSpace),
    Jump { dest: DynamicSmallSpace, height: DynBoundedI32 },
}

// =========================================================================
// Law Assertions

/// Verifies that the MultiIndex and View implementations for a static type form
/// a mathematically sound bijection across its entire state space.
fn assert_multi_index_laws<T>()
where
    T: StrideIndex + std::fmt::Debug + PartialEq + Clone,
{
    // 0. Verify out-of-bounds rejection
    assert!(T::from_index(T::CARDINALITY).is_err());
    assert!(T::from_index(T::CARDINALITY + 10).is_err());

    for expected_index in 0..T::CARDINALITY {
        // 1. Index -> Instance -> Index
        let value = T::from_index(expected_index).expect("Valid index within bounds");
        let actual_index = value.index();
        assert_eq!(
            actual_index,
            expected_index,
            "Index mismatch on {}: expected {}, got {}",
            std::any::type_name::<T>(),
            expected_index,
            actual_index
        );

        // 2. Instance -> Index -> Instance
        let reconstructed = T::from_index(actual_index).expect("Valid index within bounds");
        assert_eq!(
            reconstructed,
            value,
            "Structural mismatch during roundtrip for index {} on {}",
            expected_index,
            std::any::type_name::<T>()
        );

        // 3. View consistency & roundtrip
        let mut view = value.to_view();
        assert_eq!(
            view.index(),
            expected_index,
            "View::index() mismatch for index {} on {}",
            expected_index,
            std::any::type_name::<T>()
        );
        assert_eq!(
            view.range(),
            0..T::CARDINALITY,
            "View::range() mismatch on {}",
            std::any::type_name::<T>()
        );
        assert_eq!(
            T::from_view(view),
            value,
            "from_view mismatch for index {} on {}",
            expected_index,
            std::any::type_name::<T>()
        );

        // 4. In-place View mutation (StrideView::set)
        let target_idx = (expected_index + 1) % T::CARDINALITY;
        view.set(target_idx)
            .expect("Valid target index within bounds");
        assert_eq!(
            view.index(),
            target_idx,
            "View::set() failed to update index on {}",
            std::any::type_name::<T>()
        );

        // 5. Unchecked & Clamped variants
        assert_eq!(T::from_index_unchecked(expected_index), value);
        assert_eq!(T::from_index_clamped(expected_index), value);
    }

    if T::CARDINALITY > 0 {
        let last_val = T::from_index(T::CARDINALITY - 1).unwrap();
        assert_eq!(T::from_index_clamped(T::CARDINALITY + 100), last_val);
    }
}

/// Verifies that the DynStrideIndex and View implementations for a dynamic type
/// form a mathematically sound bijection across the state space defined by `spec`.
fn assert_multi_index_laws_from_spec<V, S>(spec: &S)
where
    V: DynStrideIndex<Spec = S> + std::fmt::Debug + PartialEq + Clone,
{
    let card = V::cardinality(spec);

    // 0. Verify out-of-bounds rejection
    assert!(V::from_index_with(card, spec).is_err());
    assert!(V::from_index_with(card + 10, spec).is_err());

    for expected_index in 0..card {
        // 1. Index -> Instance -> Index
        let value = V::from_index_with(expected_index, spec).expect("Valid index within bounds");
        let actual_index = value.index_with(spec);
        assert_eq!(
            actual_index,
            expected_index,
            "Index mismatch on {}: expected {}, got {}",
            std::any::type_name::<V>(),
            expected_index,
            actual_index
        );

        // 2. Instance -> Index -> Instance
        let reconstructed =
            V::from_index_with(actual_index, spec).expect("Valid index within bounds");
        assert_eq!(
            reconstructed,
            value,
            "Structural mismatch during roundtrip for index {} on {}",
            expected_index,
            std::any::type_name::<V>()
        );

        // 3. View consistency & roundtrip
        let mut view = value.to_view_with(spec);
        assert_eq!(
            view.index(),
            expected_index,
            "View::index() mismatch for index {} on {}",
            expected_index,
            std::any::type_name::<V>()
        );
        assert_eq!(
            view.range(),
            0..card,
            "View::range() mismatch on {}",
            std::any::type_name::<V>()
        );
        assert_eq!(
            V::from_view_with(view, spec),
            value,
            "from_view_with mismatch for index {} on {}",
            expected_index,
            std::any::type_name::<V>()
        );

        // 4. In-place View mutation (StrideView::set, including cross-variant transitions)
        let target_idx = (expected_index + 1) % card;
        view.set(target_idx)
            .expect("Valid target index within bounds");
        assert_eq!(
            view.index(),
            target_idx,
            "View::set() failed to update index on {}",
            std::any::type_name::<V>()
        );
        assert_eq!(
            V::from_view_with(view, spec),
            V::from_index_with(target_idx, spec).unwrap(),
            "from_view_with after View::set() mismatch on {}",
            std::any::type_name::<V>()
        );

        // 5. Unchecked & Clamped variants
        assert_eq!(V::from_index_unchecked_with(expected_index, spec), value);
        assert_eq!(V::from_index_clamped_with(expected_index, spec), value);
    }

    if card > 0 {
        let last_val = V::from_index_with(card - 1, spec).unwrap();
        assert_eq!(V::from_index_clamped_with(card + 100, spec), last_val);
    }
}

// =========================================================================
// Tests

#[test]
fn test_small_space_laws() {
    assert_eq!(SmallSpace::CARDINALITY, 3 * 7);
    assert_multi_index_laws::<SmallSpace>();
}

#[test]
fn test_named_3d_space_laws() {
    assert_eq!(Named3DSpace::CARDINALITY, 3 * 3 * 4); // 36
    assert_multi_index_laws::<Named3DSpace>();
}

#[test]
fn test_tuple_space_laws() {
    assert_eq!(TupleSpace::CARDINALITY, 5 * 3);
    assert_multi_index_laws::<TupleSpace>();
}

#[test]
fn test_command_enum_laws() {
    assert_eq!(Command::CARDINALITY, 1 + 1 + 4 + 6); // 12
    assert_multi_index_laws::<Command>();
}

#[test]
fn test_dynamic_small_space_laws() {
    let spec = DynamicSmallSpaceSpec {
        x: DynBoundedI32Spec::new(-4, -3), // Card = 2
        y: DynBoundedI32Spec::new(2, 3),   // Card = 2
    };
    assert_eq!(DynamicSmallSpace::cardinality(&spec), 4);
    assert_multi_index_laws_from_spec::<DynamicSmallSpace, _>(&spec);
}

#[test]
fn test_dynamic_3d_space_laws() {
    let spec = Dynamic3DSpaceSpec {
        x: DynBoundedI32Spec::new(0, 2),   // Card = 3
        y: DynBoundedI32Spec::new(-1, 1),  // Card = 3
        z: DynBoundedI32Spec::new(10, 13), // Card = 4
    };
    assert_eq!(Dynamic3DSpace::cardinality(&spec), 3 * 3 * 4); // 36
    assert_multi_index_laws_from_spec::<Dynamic3DSpace, _>(&spec);

    // Test in-place StrideView::set for 3-member dynamic struct
    let space = Dynamic3DSpace::from_index_with(0, &spec).unwrap();
    let mut view = space.to_view_with(&spec);
    view.set(23).unwrap();
    assert_eq!(view.index(), 23);
    assert_eq!(
        Dynamic3DSpace::from_view_with(view, &spec).index_with(&spec),
        23
    );
}

#[test]
fn test_dynamic_3d_tuple_laws() {
    let spec = Dynamic3DTupleSpec(
        DynBoundedI32Spec::new(0, 1),  // Card = 2
        DynBoundedI32Spec::new(-2, 0), // Card = 3
        DynBoundedI32Spec::new(5, 6),  // Card = 2
    );
    assert_eq!(Dynamic3DTuple::cardinality(&spec), 2 * 3 * 2); // 12
    assert_multi_index_laws_from_spec::<Dynamic3DTuple, _>(&spec);

    // Test in-place StrideView::set for 3-member dynamic tuple struct
    let tuple_space = Dynamic3DTuple::from_index_with(0, &spec).unwrap();
    let mut view = tuple_space.to_view_with(&spec);
    view.set(7).unwrap();
    assert_eq!(view.index(), 7);
    assert_eq!(
        Dynamic3DTuple::from_view_with(view, &spec).index_with(&spec),
        7
    );
}

#[test]
fn test_dynamic_command_enum_with_3_members_laws() {
    let spec = DynamicCommandSpec {
        move_spec: (
            DynBoundedI32Spec::new(-1, 0), // Card = 2
            DynBoundedI32Spec::new(0, 1),  // Card = 2
            DynBoundedI32Spec::new(5, 6),  // Card = 2 -> Move card = 2 * 2 * 2 = 8
        ),
        write_spec: DynamicCommandWriteSpec {
            id: DynBoundedI32Spec::new(0, 2),    // Card = 3
            layer: DynBoundedI32Spec::new(0, 1), // Card = 2
            val: DynBoundedI32Spec::new(0, 1),   // Card = 2 -> Write card = 3 * 2 * 2 = 12
        },
    };
    assert_eq!(DynamicCommand::cardinality(&spec), 1 + 1 + 8 + 12); // 22
    assert_multi_index_laws_from_spec::<DynamicCommand, _>(&spec);
}

#[test]
fn test_dynamic_nested_struct_in_enum_laws() {
    let small_spec = DynamicSmallSpaceSpec {
        x: DynBoundedI32Spec::new(0, 1), // Card = 2
        y: DynBoundedI32Spec::new(0, 2), // Card = 3 -> Card = 6
    };
    let spec = DynamicNestedEnumSpec {
        move_spec: small_spec,
        jump_spec: DynamicNestedEnumJumpSpec {
            dest: small_spec,
            height: DynBoundedI32Spec::new(0, 1), // Card = 2 -> Jump card = 12
        },
    };
    assert_eq!(DynamicNestedEnum::cardinality(&spec), 1 + 6 + 12); // 19
    assert_multi_index_laws_from_spec::<DynamicNestedEnum, _>(&spec);
}

#[rstest]
#[case(0, Command::Quit)]
#[case(1, Command::Pause)]
// Move(1, 0) starts at offset 2. Local index: 1*2 + 0 = 2. Total index = 4.
#[case(4, Command::Move(BoundedI32::from(-9), BoundedI32::from(0)))]
// Write { id: 2, val: 5.0 } starts at offset 6. Local index: 2*2 + 1 = 5. Total index = 11.
#[case(11, Command::Write { id: BoundedI32::from(2), val: TinyBinned::from(5.0) })]
fn test_command_specific_mappings(#[case] index: usize, #[case] expected_cmd: Command) {
    let decoded = Command::from_index(index).unwrap();
    assert_eq!(decoded, expected_cmd);
    assert_eq!(expected_cmd.index(), index);
}
