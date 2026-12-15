use stride_index::{
    CursorOf, DynStrideIndex, FlatCursor, IndexOutOfBoundsError, StaticCursor, StrideCursor,
    StrideIndex, primitives::BoundedI32,
};

// ---------------------------------------------------------------------------
// 1. Manual DynStrideIndex using `type Cursor = FlatCursor<Self>` — only 3 methods!
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct GridPos {
    x: i32,
    y: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
struct GridSpec {
    width: usize,
    height: usize,
}

impl DynStrideIndex for GridPos {
    type Spec = GridSpec;
    type Cursor = FlatCursor<Self>;

    fn cardinality(spec: &Self::Spec) -> usize {
        spec.width * spec.height
    }

    fn index_with(&self, spec: &Self::Spec) -> usize {
        (self.y as usize) * spec.width + (self.x as usize)
    }

    fn from_index_with(idx: usize, spec: &Self::Spec) -> Self {
        Self {
            x: (idx % spec.width) as i32,
            y: (idx / spec.width) as i32,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)]
enum Action {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, DynStrideIndex)]
struct StateAction<S: DynStrideIndex, A: DynStrideIndex> {
    state: S,
    action: A,
}

// Type-aliased so rust-analyzer doesn't lower negative const generics re-emitted by
// `#[derive(DynStrideIndex)]` to `0` (false-positive E0308; rustc is unaffected).
type StepDelta = BoundedI32<-1, 1>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, DynStrideIndex)]
enum DynEvent {
    Idle,
    MoveTo(GridPos),
    Step { pos: GridPos, dx: StepDelta },
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[test]
fn flat_cursor_roundtrip_and_cursor_ops() {
    let spec = GridSpec {
        width: 4,
        height: 3,
    };

    let mut cursor: CursorOf<GridPos> = CursorOf::<GridPos>::head(spec).unwrap();
    assert_eq!(cursor.index(), 0);
    assert_eq!(cursor.range(), 0..12);
    assert_eq!(cursor.size(), 12);
    assert!(!cursor.is_empty());
    assert_eq!(cursor.spec(), spec);
    assert_eq!(cursor.item(), GridPos { x: 0, y: 0 });

    for idx in cursor.range() {
        cursor.set(idx);
        assert_eq!(cursor.index(), idx);
        let decoded = cursor.item();
        assert_eq!(decoded.index_with(&spec), idx);
    }

    // Mutate directly from a domain value via `set_item`
    cursor.set_item(&GridPos { x: 2, y: 1 });
    assert_eq!(cursor.item(), GridPos { x: 2, y: 1 });
    assert_eq!(cursor.index(), 6);

    assert_eq!(
        cursor.try_set(12),
        Err(IndexOutOfBoundsError {
            index: 12,
            cardinality: 12,
        })
    );
    cursor.set_clamped(999);
    assert_eq!(cursor.index(), 11);
    assert_eq!(cursor.item(), GridPos { x: 3, y: 2 });

    assert_eq!(
        FlatCursor::<GridPos>::try_from_index(12, spec),
        Err(IndexOutOfBoundsError {
            index: 12,
            cardinality: 12,
        })
    );
}

#[test]
fn flat_cursor_empty_spec_returns_none_for_head() {
    let empty = GridSpec {
        width: 0,
        height: 5,
    };
    assert_eq!(FlatCursor::<GridPos>::head(empty), None);
    assert_eq!(GridPos::head_cursor_with(&empty), None);
    assert_eq!(GridPos::iter_with(empty).count(), 0);
}

#[test]
fn flat_cursor_composes_inside_derived_tree_cursor_struct_with_trailing_range() {
    let grid_spec = GridSpec {
        width: 3,
        height: 2,
    };
    let spec = StateActionSpec {
        state: grid_spec,
        action: (),
        _marker: core::marker::PhantomData,
    };

    let card = StateAction::<GridPos, Action>::cardinality(&spec);
    assert_eq!(card, 6 * 4);

    let mut q_table = vec![0.0_f32; card];
    let target_state = GridPos { x: 2, y: 1 };
    let target_action = Action::Left;
    let target_key = StateAction {
        state: target_state,
        action: target_action,
    };
    q_table[target_key.index_with(&spec)] = 42.0;

    // 1. Construct cursor directly via `CursorOf::<T>::head(spec)`
    let mut cursor = CursorOf::<StateAction<GridPos, Action>>::head(spec).unwrap();
    assert_eq!(cursor.spec(), spec);

    // 2. Mutate sub-field directly by domain value (no `.index_with` or `&spec`!)
    cursor.state.set_item(&target_state);
    assert_eq!(cursor.state.item(), target_state);

    // 3. Slice contiguous action Q-values directly via `TrailingCursor::trailing_range` — zero loop mutations!
    use stride_index::TrailingCursor;
    let action_qs = &q_table[cursor.trailing_range()];
    let (best_action_idx, &best_q) = action_qs
        .iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| a.total_cmp(b))
        .unwrap();

    assert_eq!(best_q, 42.0);
    assert_eq!(Action::from_index(best_action_idx), target_action);

    // 4. Decode sub-field or full struct directly via `.item()` without `&spec`
    cursor.action.set_item(&target_action);
    assert_eq!(cursor.action.item(), target_action);
    assert_eq!(cursor.item(), target_key);
}

#[test]
fn flat_cursor_composes_inside_derived_dynamic_enum() {
    let grid_spec = GridSpec {
        width: 2,
        height: 2,
    };
    let spec = DynEventSpec {
        move_to_spec: grid_spec,
        step_spec: DynEventStepSpec {
            pos: grid_spec,
            dx: (),
        },
    };

    let total = DynEvent::cardinality(&spec);
    assert_eq!(total, 1 + 4 + (4 * 3));

    let mut cursor = CursorOf::<DynEvent>::head(spec).unwrap();
    assert_eq!(cursor.index(), 0);
    assert_eq!(cursor.spec(), spec);
    assert_eq!(cursor.item(), DynEvent::Idle);

    // Exhaustively sweep across every variant using `cursor.set(idx)` and decode via `cursor.item()`
    for idx in 0..total {
        cursor.set(idx);
        assert_eq!(cursor.index(), idx);
        let decoded = cursor.item();
        assert_eq!(decoded.index_with(&spec), idx);
    }

    // Mutate across variants directly from a domain value via `set_item`
    let step_ev = DynEvent::Step {
        pos: GridPos { x: 1, y: 1 },
        dx: BoundedI32::from(1),
    };
    cursor.set_item(&step_ev);
    assert_eq!(cursor.item(), step_ev);
}

#[test]
fn static_and_dynamic_head_cursor_and_iter() {
    // Static `StaticCursor::static_head()` & `StrideIndex::iter()`
    let head: CursorOf<Action> = CursorOf::<Action>::static_head().unwrap();
    assert_eq!(head.index(), 0);
    assert_eq!(head.item(), Action::Up);

    let forward: Vec<Action> = Action::iter().collect();
    assert_eq!(
        forward,
        vec![Action::Up, Action::Down, Action::Left, Action::Right]
    );
    let reverse: Vec<Action> = Action::iter().rev().collect();
    assert_eq!(
        reverse,
        vec![Action::Right, Action::Left, Action::Down, Action::Up]
    );
    assert_eq!(Action::iter().len(), 4);

    // Static `FlatCursor::static_head()`
    let flat_action = FlatCursor::<Action>::static_head().unwrap();
    assert_eq!(flat_action.item(), Action::Up);

    // Dynamic `iter_with(spec)`
    let spec = GridSpec {
        width: 2,
        height: 2,
    };
    let positions: Vec<GridPos> = GridPos::iter_with(spec).collect();
    assert_eq!(
        positions,
        vec![
            GridPos { x: 0, y: 0 },
            GridPos { x: 1, y: 0 },
            GridPos { x: 0, y: 1 },
            GridPos { x: 1, y: 1 },
        ]
    );
    assert_eq!(GridPos::iter_with(spec).len(), 4);
    assert_eq!(
        GridPos::iter_with(spec).next_back(),
        Some(GridPos { x: 1, y: 1 })
    );
}

#[test]
fn sweep_and_sweep_range_on_axes() {
    let grid_spec = GridSpec {
        width: 3,
        height: 2,
    };
    let spec = StateActionSpec {
        state: grid_spec,
        action: (),
        _marker: core::marker::PhantomData,
    };

    let cursor = CursorOf::<StateAction<GridPos, Action>>::head(spec).unwrap();

    // Full axis sweep over state (6 states) x action (4 actions) via `SweepExt`
    use stride_index::SweepExt;
    let all_indices: Vec<usize> = cursor
        .sweep(|c| &mut c.state)
        .sweep(|c| &mut c.action)
        .map(|c| c.index())
        .collect();
    assert_eq!(all_indices, (0..24).collect::<Vec<_>>());

    // Interleaving `filter` with `SweepExt::sweep_items`
    let filtered_pairs: Vec<(GridPos, Action)> = cursor
        .sweep(|c| &mut c.state)
        .filter(|c| c.state.item().x == 0)
        .sweep_items(|c| &mut c.action, Action::Down..=Action::Left)
        .map(|c| (c.state.item(), c.action.item()))
        .collect();
    assert_eq!(
        filtered_pairs,
        vec![
            (GridPos { x: 0, y: 0 }, Action::Down),
            (GridPos { x: 0, y: 0 }, Action::Left),
            (GridPos { x: 0, y: 1 }, Action::Down),
            (GridPos { x: 0, y: 1 }, Action::Left),
        ]
    );

    // ExactSizeIterator & DoubleEndedIterator on `sweep`
    let mut action_sweep = cursor.sweep(|c| &mut c.action);
    assert_eq!(action_sweep.len(), 4);
    assert_eq!(action_sweep.next_back().unwrap().action.item(), Action::Right);
    assert_eq!(action_sweep.next().unwrap().action.item(), Action::Up);

    // `sweep_range` with clamping (out-of-bounds end clamped to size = 6)
    let partial_states: Vec<GridPos> = cursor
        .sweep_range(|c| &mut c.state, 4..99)
        .map(|c| c.state.item())
        .collect();
    assert_eq!(
        partial_states,
        vec![GridPos { x: 1, y: 1 }, GridPos { x: 2, y: 1 }]
    );

    // `item_range` & `sweep_items` with inclusive, exclusive, open, and inverted domain ranges
    assert_eq!(cursor.action.item_range(Action::Down..=Action::Left), 1..3);
    assert_eq!(cursor.action.item_range(Action::Down..Action::Right), 1..3);
    assert_eq!(cursor.action.item_range(..=Action::Down), 0..2);
    assert_eq!(cursor.action.item_range(Action::Left..), 2..4);
    assert_eq!(cursor.action.item_range(..), 0..4);
    assert_eq!(cursor.action.item_range(Action::Right..Action::Up), 3..3); // inverted -> empty

    let mid_actions: Vec<Action> = cursor
        .sweep_items(|c| &mut c.action, Action::Down..=Action::Left)
        .map(|c| c.action.item())
        .collect();
    assert_eq!(mid_actions, vec![Action::Down, Action::Left]);

    // Dynamic `DynBoundedI32` with negative lower bound (-5..=5)
    use stride_index::primitives::{DynBoundedI32, DynBoundedI32Spec};
    let dyn_spec = DynBoundedI32Spec::new(-5, 5);
    let dyn_cursor = CursorOf::<DynBoundedI32>::head(dyn_spec).unwrap();
    assert_eq!(
        dyn_cursor.item_range(DynBoundedI32(-2)..=DynBoundedI32(2)),
        3..8
    );
}
