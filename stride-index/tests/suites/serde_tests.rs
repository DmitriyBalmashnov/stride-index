#![allow(dead_code)]

use stride_index::{
    DynBoundedUsize, DynStrideIndex, FlatCursor, StrideIndex,
    primitives::{BoundedI32, DynBoundedI32, DynBoundedI32Spec},
};

fn assert_serde<T: serde::Serialize + for<'de> serde::Deserialize<'de>>() {}

// Non-serde domain type whose Spec (`()`) IS serde-compatible.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, StrideIndex)]
enum NonSerdeAction {
    Up,
    Down,
}

// Non-serde dynamic domain type whose Spec (`DynBoundedI32Spec`) IS serde-compatible.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, DynStrideIndex)]
struct NamedDyn {
    x: DynBoundedI32,
    y: DynBoundedUsize,
    action: NonSerdeAction,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, DynStrideIndex)]
struct TupleDyn(DynBoundedI32, DynBoundedUsize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, DynStrideIndex)]
struct UnitDyn;

#[derive(Clone, Copy, Debug, PartialEq, Eq, DynStrideIndex)]
struct GenericNamed<S: DynStrideIndex, A: DynStrideIndex> {
    state: S,
    action: A,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, DynStrideIndex)]
struct GenericTuple<S: DynStrideIndex, A: DynStrideIndex>(S, A);

type SmallDelta = BoundedI32<-1, 1>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, DynStrideIndex)]
enum DynCommand {
    Noop,
    Move(DynBoundedUsize),
    Jump(DynBoundedI32, DynBoundedUsize),
    Step { pos: DynBoundedI32, delta: SmallDelta },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, DynStrideIndex)]
enum GenericEnum<T: DynStrideIndex + Copy + core::fmt::Debug + PartialEq + Eq + core::hash::Hash> {
    Empty,
    One(T),
    Pair(T, NonSerdeAction),
}

#[test]
fn derived_specs_implement_serialize_and_deserialize() {
    assert_serde::<DynBoundedI32Spec>();
    assert_serde::<NamedDynSpec>();
    assert_serde::<TupleDynSpec>();
    assert_serde::<UnitDynSpec>();
    assert_serde::<DynCommandStepSpec>();
    assert_serde::<DynCommandSpec>();

    // Generic specs work even when S / A themselves do NOT implement Serialize/Deserialize.
    assert_serde::<GenericNamedSpec<NamedDyn, NonSerdeAction>>();
    assert_serde::<GenericTupleSpec<TupleDyn, NonSerdeAction>>();
    assert_serde::<GenericEnumSpec<NamedDyn>>();

    // FlatCursor also derives Serialize/Deserialize when T::Spec does.
    assert_serde::<FlatCursor<NamedDyn>>();
    assert_serde::<FlatCursor<NonSerdeAction>>();
}
