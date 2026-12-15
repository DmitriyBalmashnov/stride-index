use core::cmp::Ordering;
use core::marker::PhantomData;
use stride_index::{
    DynStrideIndex, FlatView, IndexOutOfBoundsError, StaticView, StrideIndex, StrideView, SweepExt,
    TrailingView, ViewOf,
    primitives::{BoundedI32, DynBoundedI32, DynBoundedI32Spec},
};

// ---------------------------------------------------------------------------
// Test domain types
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)]
enum Axis3 {
    Neg,
    Zero,
    Pos,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)]
struct Action2D {
    ax: Axis3,
    ay: Axis3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)]
enum PayloadAction {
    Wait,
    Move { dx: BoundedI32<-1, 1>, dy: BoundedI32<-1, 1> },
    Boost(BoundedI32<0, 2>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)]
struct SingleField {
    only: BoundedI32<0, 4>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)]
struct Grid3D {
    x: BoundedI32<0, 2>,
    y: BoundedI32<0, 3>,
    z: BoundedI32<0, 1>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, DynStrideIndex)]
struct DynPos {
    x: DynBoundedI32,
    y: DynBoundedI32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, DynStrideIndex)]
struct DynStateAction<S: DynStrideIndex, A: DynStrideIndex> {
    state: S,
    action: A,
}

/// Custom non-clamping `DynStrideIndex` to test `set_item` / `from_item` clamping safety.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct RawCoord {
    x: usize,
    y: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct RawSpec {
    width: usize,
    height: usize,
}

impl DynStrideIndex for RawCoord {
    type Spec = RawSpec;
    type View = FlatView<Self>;

    fn cardinality(spec: &Self::Spec) -> usize {
        spec.width * spec.height
    }

    fn index_with(&self, spec: &Self::Spec) -> usize {
        // Intentionally does NOT clamp to verify StrideView::set_item / FlatView::from_item
        self.y * spec.width + self.x
    }

    fn from_index_with(idx: usize, spec: &Self::Spec) -> Self {
        Self {
            x: idx % spec.width,
            y: idx / spec.width,
        }
    }
}

fn trailing_slice_len<V: TrailingView>(v: &V) -> usize {
    v.trailing_range().len()
}

// ===========================================================================
// 1. View edge cases & invariants
// ===========================================================================

#[test]
fn flat_view_ord_and_eq_are_consistent_across_different_specs() {
    let spec_a = RawSpec { width: 3, height: 2 };
    let spec_b = RawSpec { width: 4, height: 2 };

    let va = FlatView::<RawCoord>::head(spec_a).unwrap();
    let vb = FlatView::<RawCoord>::head(spec_b).unwrap();

    // Same index (0), different specs -> must NOT be Equal under PartialEq OR Ord
    assert_ne!(va, vb);
    assert_ne!(va.cmp(&vb), Ordering::Equal);
    assert_eq!(va.partial_cmp(&vb), Some(va.cmp(&vb)));

    // Same spec -> ordered by index
    let va_next = FlatView::<RawCoord>::from_index(1, spec_a);
    assert!(va < va_next);
}

#[test]
fn set_item_try_and_clamped_semantics() {
    let spec = RawSpec { width: 3, height: 2 }; // cardinality = 6
    let mut v = FlatView::<RawCoord>::head(spec).unwrap();

    // In-bounds `set_item` and `try_set_item`
    v.set_item(&RawCoord { x: 1, y: 1 });
    assert_eq!(v.index(), 4);
    assert_eq!(v.try_set_item(&RawCoord { x: 2, y: 0 }), Ok(()));
    assert_eq!(v.index(), 2);

    // RawCoord::index_with returns 99 * 3 + 99 = 396 (way out of bounds):
    // `try_set_item` rejects it without mutating the view
    assert_eq!(
        v.try_set_item(&RawCoord { x: 99, y: 99 }),
        Err(IndexOutOfBoundsError {
            index: 396,
            cardinality: 6,
        })
    );
    assert_eq!(v.index(), 2);

    // `set_item_clamped` clamps to the last valid index (5)
    v.set_item_clamped(&RawCoord { x: 99, y: 99 });
    assert_eq!(v.index(), 5);
    assert_eq!(v.item(), RawCoord { x: 2, y: 1 });

    // `from_item` also clamps consistently
    let v2 = FlatView::<RawCoord>::from_item(&RawCoord { x: 99, y: 99 }, spec);
    assert_eq!(v2, v);
}

#[test]
fn uniform_primitive_surface_across_all_primitives() {
    use stride_index::{BoundedUsize, DynBoundedUsize, binned_f32};

    binned_f32!(UnitFloat, 0.0, 1.0, 4);

    // BoundedUsize
    let bu = BoundedUsize::<4>::new(2);
    assert_eq!(bu.get(), 2);
    assert_eq!(BoundedUsize::<4>::try_new(2), Ok(bu));
    assert!(BoundedUsize::<4>::try_new(4).is_err());
    assert_eq!(BoundedUsize::<4>::new_clamped(99).get(), 3);
    assert!(BoundedUsize::<4>::new(1) < bu);

    // DynBoundedUsize
    let dbu = DynBoundedUsize::new(2, 4);
    assert_eq!(dbu.get(), 2);
    assert_eq!(dbu.size(), 4);
    assert_eq!(DynBoundedUsize::try_new(2, 4), Ok(dbu));
    assert!(DynBoundedUsize::try_new(4, 4).is_err());
    assert_eq!(DynBoundedUsize::new_clamped(99, 4).get(), 3);
    assert!(DynBoundedUsize::new(1, 4) < dbu);

    // BoundedI32
    let bi = BoundedI32::<-2, 2>::new(1);
    assert_eq!(bi.get(), 1);
    assert_eq!(BoundedI32::<-2, 2>::try_new(1), Ok(bi));
    assert!(BoundedI32::<-2, 2>::try_new(5).is_err());
    assert_eq!(BoundedI32::<-2, 2>::new_clamped(5).get(), 2);
    assert!(BoundedI32::<-2, 2>::new(-1) < bi);

    // DynBoundedI32 & DynBoundedI32Spec
    let spec = DynBoundedI32Spec::new(-2, 2);
    let dbi = DynBoundedI32::new(1, &spec);
    assert_eq!(dbi.get(), 1);
    assert_eq!(DynBoundedI32::from(1), dbi);
    assert_eq!(DynBoundedI32::try_new(1, &spec), Ok(dbi));
    assert!(DynBoundedI32::try_new(5, &spec).is_err());
    assert_eq!(DynBoundedI32::new_clamped(5, &spec).get(), 2);
    assert!(DynBoundedI32::from(-1) < dbi);
    assert!(DynBoundedI32Spec::new(0, 2) < DynBoundedI32Spec::new(0, 3));

    // BinnedFloat
    let bf = UnitFloat::new(0.5);
    assert_eq!(bf.get(), 0.5);
    assert_eq!(UnitFloat::try_new(0.5), Ok(bf));
    assert!(UnitFloat::try_new(1.5).is_err());
    assert!(UnitFloat::try_new(f32::NAN).is_err());
    assert_eq!(UnitFloat::new_clamped(1.5).get(), 1.0);
    assert!(UnitFloat::new(0.25) < bf);
}

#[test]
fn single_element_and_empty_dynamic_views() {
    // 1x1 dynamic space
    let one_spec = DynPosSpec {
        x: DynBoundedI32Spec::new(5, 5),
        y: DynBoundedI32Spec::new(-3, -3),
    };
    let mut v = ViewOf::<DynPos>::head(one_spec).unwrap();
    assert_eq!(v.size(), 1);
    assert!(!v.is_empty());
    assert_eq!(v.item(), DynPos { x: DynBoundedI32(5), y: DynBoundedI32(-3) });
    assert_eq!(v.try_set(0), Ok(()));
    assert_eq!(
        v.try_set(1),
        Err(IndexOutOfBoundsError {
            index: 1,
            cardinality: 1,
        })
    );
    v.set_clamped(42);
    assert_eq!(v.index(), 0);

    // Empty dynamic space via `RawSpec { width: 0, height: 3 }` (cardinality 0)
    let empty_spec = RawSpec { width: 0, height: 3 };
    assert!(ViewOf::<RawCoord>::head(empty_spec).is_none());
    assert!(ViewOf::<RawCoord>::try_from_index(0, empty_spec).is_err());
    assert_eq!(RawCoord::iter_with(empty_spec).count(), 0);
}

#[test]
fn flat_view_and_derived_tree_view_agree_on_all_elements() {
    let spec = DynPosSpec {
        x: DynBoundedI32Spec::new(-1, 1),
        y: DynBoundedI32Spec::new(10, 12),
    };
    let mut tree = ViewOf::<DynPos>::head(spec).unwrap();
    let mut flat = FlatView::<DynPos>::head(spec).unwrap();

    assert_eq!(tree.size(), flat.size());
    assert_eq!(tree.range(), flat.range());
    assert_eq!(tree.spec(), flat.spec());

    for i in 0..tree.size() {
        tree.set(i);
        flat.set(i);
        assert_eq!(tree.index(), flat.index());
        assert_eq!(tree.item(), flat.item());
    }
}

// ===========================================================================
// 2. Sweep & SweepExt edge cases and known footguns
// ===========================================================================

#[test]
fn sweep_row_major_and_reverse_axis_order() {
    let root = ViewOf::<Grid3D>::static_head().unwrap();

    // Row-major order (x -> y -> z) yields strictly sequential 0..CARDINALITY
    let seq: Vec<usize> = root
        .sweep(|v| &mut v.x)
        .sweep(|v| &mut v.y)
        .sweep(|v| &mut v.z)
        .map(|v| v.index())
        .collect();
    assert_eq!(seq, (0..Grid3D::CARDINALITY).collect::<Vec<_>>());

    // Reverse axis order (z -> y -> x) visits every index once, just out of cache order
    let mut rev_order: Vec<usize> = root
        .sweep(|v| &mut v.z)
        .sweep(|v| &mut v.y)
        .sweep(|v| &mut v.x)
        .map(|v| v.index())
        .collect();
    assert_eq!(rev_order.len(), Grid3D::CARDINALITY);
    assert_ne!(rev_order, seq);
    rev_order.sort_unstable();
    assert_eq!(rev_order, seq);
}

#[test]
fn sweep_range_edge_cases_empty_inverted_and_out_of_bounds() {
    let root = ViewOf::<Grid3D>::static_head().unwrap();

    // Empty range
    assert_eq!(root.sweep_range(|v| &mut v.x, 2..2).len(), 0);
    assert_eq!(root.sweep_range(|v| &mut v.x, 2..2).count(), 0);

    // Inverted range (start > end) -> empty
    assert_eq!(root.sweep_range(|v| &mut v.y, 3..1).len(), 0);
    assert_eq!(root.sweep_range(|v| &mut v.y, 3..1).count(), 0);

    // Start beyond size -> clamped to empty
    assert_eq!(root.sweep_range(|v| &mut v.x, 10..20).len(), 0);
    assert_eq!(root.sweep_range(|v| &mut v.x, 10..20).count(), 0);

    // End beyond size -> clamped to size
    let clamped: Vec<i32> = root
        .sweep_range(|v| &mut v.y, 2..999)
        .map(|v| v.y.item().get())
        .collect();
    assert_eq!(clamped, vec![2, 3]);

    // DoubleEndedIterator & ExactSizeIterator on sweep_range / sweep_items
    let mut it = root.sweep_items(|v| &mut v.y, BoundedI32::from(1)..=BoundedI32::from(3));
    assert_eq!(it.len(), 3);
    assert_eq!(it.next_back().unwrap().y.item().get(), 3);
    assert_eq!(it.next().unwrap().y.item().get(), 1);
    assert_eq!(it.len(), 1);
    assert_eq!(it.next().unwrap().y.item().get(), 2);
    assert!(it.next().is_none());
}

#[test]
fn sweep_preserves_fixed_unswept_fields() {
    let mut base = ViewOf::<Grid3D>::static_head().unwrap();
    base.y.set_item(&BoundedI32::from(2));

    let coords: Vec<(i32, i32, i32)> = base
        .sweep(|v| &mut v.x)
        .sweep(|v| &mut v.z)
        .map(|v| (v.x.item().get(), v.y.item().get(), v.z.item().get()))
        .collect();

    assert_eq!(coords.len(), 3 * 2);
    assert!(coords.iter().all(|&(_, y, _)| y == 2));
}

#[test]
fn sweep_over_payload_enum_field_visits_all_variants() {
    let spec = DynStateActionSpec::<DynPos, PayloadAction> {
        state: DynPosSpec {
            x: DynBoundedI32Spec::new(0, 1),
            y: DynBoundedI32Spec::new(0, 0),
        },
        action: (),
        _marker: PhantomData,
    };
    let root = ViewOf::<DynStateAction<DynPos, PayloadAction>>::head(spec).unwrap();

    let visited: Vec<usize> = root
        .sweep(|v| &mut v.state.x)
        .sweep(|v| &mut v.action)
        .map(|v| v.index())
        .collect();

    assert_eq!(visited, (0..2 * PayloadAction::CARDINALITY).collect::<Vec<_>>());
}

#[test]
fn footgun_duplicate_and_overlapping_axis_sweeps_produce_duplicates() {
    let spec = DynPosSpec {
        x: DynBoundedI32Spec::new(0, 2), // 3
        y: DynBoundedI32Spec::new(0, 1), // 2
    };
    let root = ViewOf::<DynPos>::head(spec).unwrap();

    // Sweeping the same axis twice overwrites the outer sweep -> 3 * 3 = 9 entries
    let dup: Vec<usize> = root
        .sweep(|v| &mut v.x)
        .sweep(|v| &mut v.x)
        .map(|v| v.index())
        .collect();
    assert_eq!(dup.len(), 9);

    // Sweeping a parent view AND one of its child axes -> 6 * 3 = 18 entries
    let overlap: Vec<usize> = root
        .sweep(|v| v)
        .sweep(|v| &mut v.x)
        .map(|v| v.index())
        .collect();
    assert_eq!(overlap.len(), 6 * 3);
}

#[test]
fn footgun_mixed_spec_iterator_into_sweep_ext_uses_each_views_own_spec() {
    let small = ViewOf::<DynPos>::head(DynPosSpec {
        x: DynBoundedI32Spec::new(0, 1), // 2
        y: DynBoundedI32Spec::new(0, 0), // 1
    })
    .unwrap();
    let large = ViewOf::<DynPos>::head(DynPosSpec {
        x: DynBoundedI32Spec::new(0, 3), // 4
        y: DynBoundedI32Spec::new(0, 0), // 1
    })
    .unwrap();

    // `SweepExt::sweep` works on heterogeneously-spec'd views, sweeping each over its own bounds
    let xs: Vec<i32> = [small, large]
        .into_iter()
        .sweep(|v| &mut v.x)
        .map(|v| v.x.item().0)
        .collect();
    assert_eq!(xs, vec![0, 1, 0, 1, 2, 3]);
}

#[test]
fn footgun_item_range_clamps_out_of_bounds_on_clamping_types() {
    // DynBoundedI32 clamps out-of-bounds values in `index_with`!
    let spec = DynBoundedI32Spec::new(0, 5); // valid values 0..=5, indices 0..6
    let v = ViewOf::<DynBoundedI32>::head(spec).unwrap();

    // In-bounds ranges work as expected
    assert_eq!(v.item_range(DynBoundedI32(1)..=DynBoundedI32(4)), 1..5);
    assert_eq!(v.item_range(DynBoundedI32(1)..DynBoundedI32(4)), 1..4);

    // Known clamping behavior when bounds exceed the spec:
    // Both 10 and 20 clamp to index 5, so 10..=20 becomes 5..6 (NOT empty!).
    assert_eq!(v.item_range(DynBoundedI32(10)..=DynBoundedI32(20)), 5..6);
    // And 0..10 clamps 10 -> index 5 (exclusive), producing 0..5 (drops value 5!).
    assert_eq!(v.item_range(DynBoundedI32(0)..DynBoundedI32(10)), 0..5);
}

// ===========================================================================
// 3. TrailingView invariants & edge cases
// ===========================================================================

#[test]
fn trailing_range_is_independent_of_current_trailing_value() {
    let root = ViewOf::<Grid3D>::static_head().unwrap();
    let table: Vec<usize> = (0..Grid3D::CARDINALITY).collect();

    for mut v in root.sweep(|v| &mut v.x).sweep(|v| &mut v.y) {
        let range_at_0 = v.trailing_range();
        v.z.set(1);
        let range_at_1 = v.trailing_range();

        // `trailing_range` must not depend on the current cursor position of `z`
        assert_eq!(range_at_0, range_at_1);
        assert_eq!(range_at_0.len(), v.trailing().size());

        // Every element in the slice matches the corresponding view index
        for (offset, &val) in table[range_at_0].iter().enumerate() {
            v.z.set(offset);
            assert_eq!(val, v.index());
        }
    }
}

#[test]
fn trailing_view_composes_for_nested_trailing_structs() {
    let spec = DynStateActionSpec::<DynPos, Action2D> {
        state: DynPosSpec {
            x: DynBoundedI32Spec::new(0, 1),
            y: DynBoundedI32Spec::new(0, 1),
        },
        action: (),
        _marker: PhantomData,
    };
    let total = DynStateAction::<DynPos, Action2D>::cardinality(&spec);
    let table: Vec<usize> = (0..total).collect();
    let root = ViewOf::<DynStateAction<DynPos, Action2D>>::head(spec).unwrap();

    // Generic TrailingView bound works on both static and dynamic derived structs
    assert_eq!(trailing_slice_len(&root), Action2D::CARDINALITY);
    assert_eq!(trailing_slice_len(&root.action), Axis3::CARDINALITY);

    // Slice outer trailing (`action`, len 9), then inner trailing (`ay`, len 3)
    for v in root
        .sweep(|v| &mut v.state.x)
        .sweep(|v| &mut v.state.y)
        .sweep(|v| &mut v.action.ax)
    {
        let action_slice = &table[v.trailing_range()];
        let ay_slice = &action_slice[v.action.trailing_range()];
        assert_eq!(ay_slice.len(), 3);

        for (ay_idx, &flat_idx) in ay_slice.iter().enumerate() {
            let mut probe = v;
            probe.action.ay.set(ay_idx);
            assert_eq!(flat_idx, probe.index());
        }
    }
}

#[test]
fn trailing_view_single_field_struct_covers_full_range() {
    let mut v = ViewOf::<SingleField>::static_head().unwrap();
    v.only.set(3);
    assert_eq!(v.trailing_range(), 0..5);
    assert_eq!(v.trailing().index(), 3);
}

#[test]
fn trailing_view_empty_prefix_or_empty_trailing_returns_empty_range() {
    // Empty prefix (state cardinality = 0), non-empty trailing (action cardinality = 9)
    let empty_prefix_spec = DynStateActionSpec::<RawCoord, Action2D> {
        state: RawSpec { width: 0, height: 3 }, // empty
        action: (),
        _marker: PhantomData,
    };
    let v_empty_prefix = ViewOf::<DynStateAction<RawCoord, Action2D>>::from_item(
        &DynStateAction {
            state: RawCoord { x: 0, y: 0 },
            action: Action2D {
                ax: Axis3::Pos,
                ay: Axis3::Pos,
            },
        },
        empty_prefix_spec,
    );
    assert!(v_empty_prefix.is_empty());
    // Must return 0..0 so indexing a 0-length table never panics!
    let empty_table: [f32; 0] = [];
    assert_eq!(v_empty_prefix.trailing_range(), 0..0);
    assert!(empty_table[v_empty_prefix.trailing_range()].is_empty());

    // Non-empty prefix, empty trailing (action cardinality = 0)
    let empty_trailing_spec = DynStateActionSpec::<Action2D, RawCoord> {
        state: (),
        action: RawSpec { width: 0, height: 3 }, // empty
        _marker: PhantomData,
    };
    let v_empty_trailing = ViewOf::<DynStateAction<Action2D, RawCoord>>::from_item(
        &DynStateAction {
            state: Action2D {
                ax: Axis3::Zero,
                ay: Axis3::Pos,
            },
            action: RawCoord { x: 0, y: 0 },
        },
        empty_trailing_spec,
    );
    assert!(v_empty_trailing.is_empty());
    assert_eq!(v_empty_trailing.trailing_range(), 0..0);
}

#[test]
fn sweep_ext_trailing_ranges_and_trailing_slices() {
    let root = ViewOf::<Grid3D>::static_head().unwrap();
    let mut table = vec![0usize; Grid3D::CARDINALITY];

    // Use `trailing_ranges()` to mutate each row for x = 1..3, y = 0..2
    let mut row_id = 1;
    for r in root
        .sweep_range(|v| &mut v.x, 1..3)
        .sweep_range(|v| &mut v.y, 0..2)
        .trailing_ranges()
    {
        assert_eq!(r.len(), 2); // z cardinality = 2
        table[r].fill(row_id);
        row_id += 1;
    }

    // Use `trailing_slices()` for row-wise sums
    let row_sums: Vec<usize> = root
        .sweep_range(|v| &mut v.x, 1..3)
        .sweep_range(|v| &mut v.y, 0..2)
        .trailing_slices(&table)
        .map(|slice| slice.iter().sum())
        .collect();
    assert_eq!(row_sums, vec![2, 4, 6, 8]);

    // Use `trailing_slices().flatten()` for flat element-wise reduction
    let total: usize = root
        .sweep_range(|v| &mut v.x, 1..3)
        .sweep_range(|v| &mut v.y, 0..2)
        .trailing_slices(&table)
        .flatten()
        .sum();
    assert_eq!(total, 20);
}
