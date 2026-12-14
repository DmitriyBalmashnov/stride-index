use std::marker::PhantomData;
use stride_index::StrideView;
use stride_index::{
    DynStrideIndex, StrideIndex, binned_f64,
    primitives::{BoundedI32, DynBoundedI32, DynBoundedI32Spec},
};

binned_f64!(FloatDim, -1.0, 1.0, 4);

// =========================================================================
// 1. Generic Static Structs (StrideIndex)
// =========================================================================

#[derive(Clone, Copy, Debug, PartialEq, StrideIndex)]
struct StaticStateAction<O: StrideIndex, A: StrideIndex> {
    pub state: O,
    pub action: A,
}

#[derive(Clone, Copy, Debug, PartialEq, StrideIndex)]
struct StaticTuplePair<A: StrideIndex, B: StrideIndex>(pub A, pub B);

#[test]
fn test_generic_static_struct_invariants() {
    type TestPair = StaticStateAction<FloatDim, BoundedI32<0, 2>>; // 4 * 3 = 12 cardinality
    assert_eq!(TestPair::CARDINALITY, 12);

    for i in 0..TestPair::CARDINALITY {
        let sa = TestPair::from_index(i).unwrap();
        let view = sa.to_view();

        // 1. Index parity
        assert_eq!(sa.index(), i);
        assert_eq!(view.index(), i);

        // 2. Round-trip view reconstruction
        assert_eq!(TestPair::from_view(view), sa);

        // 3. Round-trip index reconstruction
        assert_eq!(TestPair::from_index(sa.index()).unwrap(), sa);
    }
    assert!(TestPair::from_index(TestPair::CARDINALITY).is_err());
}

#[test]
fn test_generic_static_tuple_invariants() {
    type TestTuple = StaticTuplePair<BoundedI32<0, 3>, BoundedI32<-1, 1>>; // 4 * 3 = 12
    assert_eq!(TestTuple::CARDINALITY, 12);

    for i in 0..TestTuple::CARDINALITY {
        let pair = TestTuple::from_index(i).unwrap();
        let view = pair.to_view();

        assert_eq!(pair.index(), i);
        assert_eq!(view.index(), i);
        assert_eq!(TestTuple::from_view(view), pair);
    }
    assert!(TestTuple::from_index(TestTuple::CARDINALITY).is_err());
}

// =========================================================================
// 2. Generic Dynamic Structs (DynStrideIndex)
// =========================================================================

#[derive(Clone, Copy, Debug, PartialEq, DynStrideIndex)]
struct DynStateAction<O: DynStrideIndex, A: DynStrideIndex> {
    pub state: O,
    pub action: A,
}

#[derive(Clone, Copy, Debug, PartialEq, DynStrideIndex)]
struct DynTuplePair<A: DynStrideIndex, B: DynStrideIndex>(pub A, pub B);

#[test]
fn test_generic_dynamic_struct_invariants() {
    let spec = DynStateActionSpec::<DynBoundedI32, DynBoundedI32> {
        state: DynBoundedI32Spec::new(-5, 5), // 11 elements
        action: DynBoundedI32Spec::new(0, 3), // 4 elements
        _marker: PhantomData,
    };

    let card = DynStateAction::<DynBoundedI32, DynBoundedI32>::cardinality(&spec);
    assert_eq!(card, 44); // 11 * 4

    for i in 0..card {
        let sa = DynStateAction::<DynBoundedI32, DynBoundedI32>::from_index_with(i, &spec).unwrap();
        let view = sa.to_view_with(&spec);

        // 1. Dynamic index parity
        assert_eq!(sa.index_with(&spec), i);
        assert_eq!(view.index(), i);

        // 2. Round-trip view reconstruction
        assert_eq!(
            DynStateAction::<DynBoundedI32, DynBoundedI32>::from_view_with(view, &spec),
            sa
        );

        // 3. Round-trip index reconstruction
        assert_eq!(
            DynStateAction::<DynBoundedI32, DynBoundedI32>::from_index_with(
                sa.index_with(&spec),
                &spec
            )
            .unwrap(),
            sa
        );
    }
    assert!(DynStateAction::<DynBoundedI32, DynBoundedI32>::from_index_with(card, &spec).is_err());
}

#[test]
fn test_generic_dynamic_tuple_invariants() {
    // PhantomData is now an unnamed tuple field
    let spec = DynTuplePairSpec::<DynBoundedI32, DynBoundedI32>(
        DynBoundedI32Spec::new(0, 2),
        DynBoundedI32Spec::new(0, 4),
        std::marker::PhantomData,
    );

    let card = DynTuplePair::<DynBoundedI32, DynBoundedI32>::cardinality(&spec);
    assert_eq!(card, 15); // 3 * 5

    for i in 0..card {
        let pair = DynTuplePair::<DynBoundedI32, DynBoundedI32>::from_index_with(i, &spec).unwrap();
        let view = pair.to_view_with(&spec);

        assert_eq!(pair.index_with(&spec), i);
        assert_eq!(view.index(), i);
        assert_eq!(
            DynTuplePair::<DynBoundedI32, DynBoundedI32>::from_view_with(view, &spec),
            pair
        );
    }
    assert!(DynTuplePair::<DynBoundedI32, DynBoundedI32>::from_index_with(card, &spec).is_err());
}

// =========================================================================
// 3. Composition: Static & Dynamic Types in Generic Wrappers
// =========================================================================

#[test]
fn test_blanket_static_inside_generic_dynamic_struct() {
    // Proves that static types (BoundedI32) slot seamlessly into generic dynamic wrappers
    // via the `impl<T: StrideIndex> DynStrideIndex for T { type Spec = (); }` blanket impl
    let spec = DynStateActionSpec::<BoundedI32<0, 3>, DynBoundedI32> {
        state: (), // Static type has unit spec ()
        action: DynBoundedI32Spec::new(0, 2),
        _marker: PhantomData,
    };

    let card = DynStateAction::<BoundedI32<0, 3>, DynBoundedI32>::cardinality(&spec);
    assert_eq!(card, 12); // 4 * 3

    let sa = DynStateAction {
        state: BoundedI32::<0, 3>::from(2),
        action: DynBoundedI32(1),
    };

    // Stride math: 2 * 3 + 1 = 7
    assert_eq!(sa.index_with(&spec), 7);
    assert_eq!(sa.to_view_with(&spec).index(), 7);
}
