#![no_std]
//! A `#![no_std]`, zero-cost, type-driven multidimensional index-mapping library for Rust.
//!
//! Formally, `stride-index` solves [mixed-radix indexing](https://en.wikipedia.org/wiki/Mixed_radix)
//! using [Horner's method](https://en.wikipedia.org/wiki/Horner%27s_method) for incremental evaluation.
//!
//! Informally, `stride-index` keeps track of the indices and multiplication ordering of constructs like:
//!
//! ```rust,ignore
//! let (max_idx, max_value) = data
//!     .iter()
//!     .enumerate()
//!     .max_by(|(_, a), (_, b)| a.total_cmp(b))
//!     .unwrap();
//!
//! // Without stride-index:
//! let (x, y, z) = some_coord();
//! let value = data[x * HEIGHT * DEPTH + y * DEPTH + z];
//! let max_coords = (
//!     max_idx / (HEIGHT * DEPTH), // x
//!     (max_idx / DEPTH) % HEIGHT, // y
//!     max_idx % DEPTH,            // z
//! );
//!
//! // With stride-index:
//! let coord = some_coord();
//! let value = data[coord.index()];
//! let max_coords = Coord::from_index(max_idx);
//! // (or `coord.index_with(&spec)` / `Coord::from_index_with(max_idx, &spec)` when bounds are only known at runtime)
//! ```
//!
//! ## Quick Start
//!
//! ### 1. Start with bounded primitives
//!
//! Every indexed type bottoms out in bounded leaf primitives whose cardinality is known.
//! `stride-index` ships with the common ones out of the box:
//!
//! **[`primitives::BoundedI32<MIN, MAX>`]** — an inclusive compile-time bounded signed integer (`CARDINALITY = MAX - MIN + 1`):
//!
//! ```rust
//! use stride_index::{StrideIndex, primitives::BoundedI32};
//!
//! let delta = BoundedI32::<-1, 1>::from(0);
//! assert_eq!(BoundedI32::<-1, 1>::CARDINALITY, 3);
//! assert_eq!(delta.index(), 1); // -1 -> 0, 0 -> 1, 1 -> 2
//! ```
//!
//! **[`BoundedUsize<N>`]** — a zero-cost `#[repr(transparent)]` index in `0..N`:
//!
//! ```rust
//! use stride_index::{StrideIndex, BoundedUsize};
//!
//! let slot = BoundedUsize::<4>::new(2);
//! assert_eq!(BoundedUsize::<4>::CARDINALITY, 4);
//! assert_eq!(slot.index(), 2);
//! ```
//!
//! **[`primitives::BinnedF32`] / [`primitives::BinnedF64`]** — continuous floats uniformly discretized
//! into compile-time bins via [`binned_f32!`] / [`binned_f64!`]:
//!
//! ```rust
//! use stride_index::{StrideIndex, binned_f32};
//!
//! binned_f32!(Health, 0.0, 100.0, 5); // 5 equal bins over [0.0, 100.0]
//! let hp = Health::from(85.0);
//! assert_eq!(Health::CARDINALITY, 5);
//! assert_eq!(hp.index(), 4);
//! ```
//!
//! See [`primitives`] for runtime-bounded primitives ([`primitives::DynBoundedI32`], [`DynBoundedUsize`])
//! and [`primitives::custom_primitives`] for implementing [`StrideIndex`] / [`DynStrideIndex`] manually.
//!
//! ### 2. Compose structs and enums
//!
//! Derive [`StrideIndex`] on structs and enums built from those primitives — unit enums, nested structs,
//! and enums with tuple or named payloads all compose automatically:
//!
//! ```rust
//! use stride_index::{StrideIndex, BoundedUsize, binned_f32, primitives::BoundedI32};
//!
//! binned_f32!(Health, 0.0, 100.0, 5); // Generates `Health` and `HealthBounds`
//!
//! #[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)] // Generates `FacingCursor`
//! pub enum Facing { North, East, South, West }
//!
//! #[derive(Clone, Copy, Debug, PartialEq, StrideIndex)] // Generates `StateCursor`
//! pub struct State {
//!     pub x: BoundedI32<0, 9>,
//!     pub y: BoundedI32<0, 9>,
//!     pub facing: Facing,
//!     pub hp: Health,
//! }
//!
//! #[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)] // Generates `ActionCursor`
//! pub enum Action {
//!     Wait,
//!     Move { dx: BoundedI32<-1, 1>, dy: BoundedI32<-1, 1> },
//!     Cast(BoundedUsize<4>),
//! }
//!
//! assert_eq!(State::CARDINALITY, 10 * 10 * 4 * 5); // 2,000
//! assert_eq!(Action::CARDINALITY, 1 + 9 + 4);      // 14
//! ```
//!
//! ### 3. Wrap in generic containers & allocate a flat table
//!
//! `#[derive(StrideIndex)]` also works on generic structs and enums, so you can build reusable wrappers
//! like a `(State, Action)` Q-table key:
//!
//! ```rust
//! use stride_index::StrideIndex;
//!
//! #[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)] // Generates `StateActionCursor<S, A>`
//! pub struct StateAction<S: StrideIndex, A: StrideIndex> {
//!     pub state: S,
//!     pub action: A,
//! }
//! ```
//!
//! ## Cursors, Sweeps & Trailing Slices
//!
//! Once you have a flat buffer, you rarely want to only index single points — you want to fix some
//! axes, iterate over others, or slice a contiguous row for reductions like `argmax`. `stride-index`
//! models this with three composable primitives: **Cursors**, **Sweeps**, and **Trailing Slices**.
//!
//! ### 1. Cursors ([`StrideCursor`], [`CursorOf<T>`], [`StaticCursor`])
//!
//! Every [`StrideIndex`] / [`DynStrideIndex`] type has an associated `Cursor` implementing [`StrideCursor`],
//! accessible uniformly as [`CursorOf<T>`] (for derived types, this is the generated `<Name>Cursor` struct
//! or enum; for leaf primitives, [`FlatCursor<T>`]).
//!
//! A cursor is a **`Copy`, self-contained position handle**: it owns both the current position and its `Spec`,
//! so you can read and mutate in either **index-space** (`index`, `set`, `range`) or **domain-space**
//! (`item`, `set_item`) without re-threading `&spec`:
//!
//! ```rust
//! # use stride_index::{StaticCursor, StrideIndex, StrideCursor, CursorOf, binned_f32, primitives::BoundedI32};
//! # binned_f32!(Health, 0.0, 100.0, 5);
//! # #[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)]
//! # pub enum Facing { North, East, South, West }
//! # #[derive(Clone, Copy, Debug, PartialEq, StrideIndex)]
//! # pub struct State { pub x: BoundedI32<0, 9>, pub y: BoundedI32<0, 9>, pub facing: Facing, pub hp: Health }
//! let state = State { x: 3.into(), y: 7.into(), facing: Facing::North, hp: 85.0.into() };
//!
//! // Construct from a value, or start at index 0 with `static_head()` (or `head(spec)` for dynamic types):
//! let mut cursor: StateCursor = CursorOf::<State>::from_static(&state);
//! assert_eq!(cursor.x.range(), 0..10);
//!
//! // Mutate individual fields by flat index (`set`) or directly by domain value (`set_item`):
//! cursor.x.set(5);
//! cursor.facing.set_item(&Facing::East);
//! assert_eq!(cursor.x.item(), BoundedI32::from(5));
//! assert_eq!(cursor.facing.item(), Facing::East);
//! assert_eq!(cursor.index(), cursor.item().index());
//! ```
//!
//! ### 2. Chained Axis Sweeps ([`StrideCursor::sweep`], [`StrideCursor::sweep_range`], [`StrideCursor::sweep_items`], [`SweepExt`])
//!
//! Instead of writing nested `for` loops and manually mutating a cursor, call `sweep`, `sweep_range`,
//! or `sweep_items` on a cursor — and chain them across multiple axes via [`SweepExt`]. Every unswept
//! field stays fixed at its current value:
//!
//! ```rust
//! use stride_index::{StaticCursor, StrideIndex, StrideCursor, SweepExt, CursorOf, primitives::BoundedI32};
//!
//! #[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)]
//! struct VoxelCoord {
//!     x: BoundedI32<0, 7>,
//!     y: BoundedI32<0, 7>,
//!     z: BoundedI32<0, 7>,
//! }
//!
//! let chunk = [1u32; VoxelCoord::CARDINALITY];
//! let mut cursor = CursorOf::<VoxelCoord>::static_head().unwrap();
//! cursor.z.set(3); // fix z = 3
//!
//! // Sweep x in [1..=4] (domain values) and y across 2..6 (indices) at z = 3:
//! let slice_sum: u32 = cursor
//!     .sweep_items(|c| &mut c.x, BoundedI32::new(1)..=BoundedI32::new(4))
//!     .sweep_range(|c| &mut c.y, 2..6)
//!     .map(|c| chunk[c.index()])
//!     .sum();
//!
//! assert_eq!(slice_sum, 4 * 4);
//! ```
//!
//! ### 3. Contiguous Trailing Slices ([`TrailingCursor::trailing_range`])
//!
//! Struct fields are laid out in **row-major order**: the **last field** has stride `1`, so all of its
//! values occupy a single contiguous slice of the flat buffer. Every non-empty derived struct cursor
//! implements [`TrailingCursor`], whose [`trailing_range()`](TrailingCursor::trailing_range) returns that
//! contiguous `Range<usize>` in O(1):
//!
//! ```rust
//! # use stride_index::{StaticCursor, StrideIndex, StrideCursor, TrailingCursor, CursorOf, BoundedUsize, binned_f32, primitives::BoundedI32};
//! # #[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)]
//! # pub struct StateAction<S: StrideIndex, A: StrideIndex> { pub state: S, pub action: A }
//! # binned_f32!(Health, 0.0, 100.0, 5);
//! # #[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)]
//! # pub enum Facing { North, East, South, West }
//! # #[derive(Clone, Copy, Debug, PartialEq, StrideIndex)]
//! # pub struct State { pub x: BoundedI32<0, 9>, pub y: BoundedI32<0, 9>, pub facing: Facing, pub hp: Health }
//! # #[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)]
//! # pub enum Action { Wait, Move { dx: BoundedI32<-1, 1>, dy: BoundedI32<-1, 1> }, Cast(BoundedUsize<4>) }
//! type QKey = StateAction<State, Action>;
//! assert_eq!(QKey::CARDINALITY, 28_000);
//!
//! let mut q_table = vec![0.0_f32; QKey::CARDINALITY];
//!
//! let state = State { x: 3.into(), y: 7.into(), facing: Facing::North, hp: 85.0.into() };
//! let target = Action::Cast(BoundedUsize::new(2));
//! q_table[QKey { state, action: target }.index()] = 1.0;
//!
//! // Position a cursor at `state` and slice all 14 contiguous actions directly:
//! let mut cursor = CursorOf::<QKey>::static_head().unwrap();
//! cursor.state.set_item(&state);
//!
//! let best_action = q_table[cursor.trailing_range()]
//!     .iter()
//!     .enumerate()
//!     .max_by(|(_, q1), (_, q2)| q1.total_cmp(q2))
//!     .map(|(a, _)| Action::from_index(a))
//!     .unwrap();
//!
//! assert_eq!(best_action, target);
//! ```
//!
//! ### 4. Putting Sweeps + Trailing Together
//!
//! The idiomatic hot-loop pattern is to **sweep outer axes** with [`SweepExt`] and **slice the
//! innermost axis** directly with [`SweepExt::trailing_slices`] (or [`SweepExt::trailing_ranges`]
//! for mutable loops):
//!
//! ```rust
//! # use stride_index::{StaticCursor, StrideIndex, StrideCursor, SweepExt, CursorOf, primitives::BoundedI32};
//! # #[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)]
//! # struct VoxelCoord { x: BoundedI32<0, 7>, y: BoundedI32<0, 7>, z: BoundedI32<0, 7> }
//! # let chunk = [1u32; VoxelCoord::CARDINALITY];
//! let cursor = CursorOf::<VoxelCoord>::static_head().unwrap();
//!
//! // Sum the interior 4×4×8 sub-volume without per-z index arithmetic:
//! let interior_sum: u32 = cursor
//!     .sweep_range(|c| &mut c.x, 2..6)
//!     .sweep_range(|c| &mut c.y, 2..6)
//!     .trailing_slices(&chunk)
//!     .flatten()
//!     .sum();
//!
//! assert_eq!(interior_sum, 4 * 4 * 8);
//! ```
//!
//! ## API Conventions
//!
//! - **Bounds triad (`foo` / `try_foo` / `foo_clamped`)**: direct methods (`new`, `set`, `set_item`,
//!   `from_index`, `from_index_with`) are infallible and validate via `debug_assert!`; `try_*`
//!   returns `Result<_, IndexOutOfBoundsError>`; `*_clamped` saturates to the valid range.
//! - **Self-contained cursors**: every [`StrideCursor`] owns its `Spec` and
//!   supports both index-space and domain-space operations without re-threading `&spec`.
//! - **Explicit `.get()` (no `Deref`)**: bounded primitives and [`FlatCursor`] expose their underlying
//!   value via `.get()` rather than `Deref`, keeping domain values distinct from flat indices.
//!
//! ## Generated Identifiers
//!
//! The derive and helper macros emit companion types into the **same module** with the **same visibility** as the annotated type `Foo`:
//! - `#[derive(StrideIndex)]` generates **`FooCursor`** (implementing [`StrideCursor`]).
//! - `#[derive(DynStrideIndex)]` generates **`FooCursor`**, **`FooSpec`**, and — for enums — **`Foo<Variant>Spec`** for each non-unit variant.
//! - [`binned_f32!`] / [`binned_f64!`] generate **`Name`** and **`NameBounds`**.
//!
//! ## Module Guides
//!
//! - [`stride`] — [`StrideIndex`], [`StrideCursor`], row-major layout, cache locality, and sub-cursor slicing.
//! - [`dynstride`] — [`DynStrideIndex`], runtime specs, and the blanket impl for static types.
//! - [`primitives`] — built-in bounded integer, binned float, and cursor primitives.
//! - [`primitives::custom_primitives`] — implementing [`StrideIndex`] and [`DynStrideIndex`] manually.
//! - [`prelude`] — minimal re-export of core traits, [`IndexOutOfBoundsError`], and derives.
//!
//! ## Features & Portability
//!
//! - **`#![no_std]`**: enabled unconditionally with zero heap allocations.
//! - **`derive`** *(default)*: re-exports `#[derive(StrideIndex)]` and `#[derive(DynStrideIndex)]`.
//! - **`serde`** *(optional)*: enables `no_std`-compatible `Serialize`/`Deserialize` on built-in primitives, [`FlatCursor`], and `*Spec` types generated by `#[derive(DynStrideIndex)]`.
//! - **32-bit / `wasm32` safety helpers**: [`assert_fits_u32`], [`fits_u32`], and [`dyn_fits_u32`].

extern crate self as stride_index;

mod cursor;
pub mod dynstride;
mod flat_cursor;
pub mod primitives;
pub mod stride;

pub use cursor::{StaticCursor, StrideCursor, SweepExt, TrailingCursor};
pub use dynstride::{DynStrideIndex, DynStrideIter};
pub use flat_cursor::FlatCursor;
pub use stride::{StrideIndex, StrideIter};

#[doc(hidden)]
pub use paste;

#[cfg(feature = "serde")]
#[doc(hidden)]
pub use ::serde as __serde;

/// Convenience alias for the [`StrideCursor`] associated with any [`StrideIndex`] or [`DynStrideIndex`] type.
pub type CursorOf<T> = <T as DynStrideIndex>::Cursor;

#[cfg(feature = "derive")]
pub use stride_index_derive::{DynStrideIndex, StrideIndex};

pub use primitives::{BoundedUsize, DynBoundedUsize};

/// Compile-time check that `T::CARDINALITY` fits within `u32::MAX` (e.g. safe for `wasm32` / 32-bit targets).
pub const fn assert_fits_u32<T: StrideIndex>() {
    assert!(
        (T::CARDINALITY as u128) <= (u32::MAX as u128),
        "StrideIndex cardinality exceeds u32::MAX (unsafe for 32-bit/wasm32 targets)"
    );
}

/// Returns `true` if `T::CARDINALITY` fits within `u32::MAX`.
#[must_use]
#[inline(always)]
pub const fn fits_u32<T: StrideIndex>() -> bool {
    (T::CARDINALITY as u128) <= (u32::MAX as u128)
}

/// Returns `true` if `T::cardinality(spec)` fits within `u32::MAX`.
#[must_use]
#[inline(always)]
pub fn dyn_fits_u32<T: DynStrideIndex>(spec: &T::Spec) -> bool {
    (T::cardinality(spec) as u128) <= (u32::MAX as u128)
}

/// Error returned when an index or value falls outside a type's valid `[0, cardinality)` range.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IndexOutOfBoundsError {
    pub index: usize,
    pub cardinality: usize,
}

impl core::fmt::Display for IndexOutOfBoundsError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "Index {} is out of bounds for cardinality {}",
            self.index, self.cardinality
        )
    }
}

impl core::error::Error for IndexOutOfBoundsError {}

#[doc(hidden)]
pub mod helpers {
    use crate::dynstride::DynStrideIndex;
    use crate::stride::StrideIndex;

    #[inline(always)]
    pub fn static_decode_step<T: StrideIndex>(state: &mut usize) -> T {
        let card = T::CARDINALITY;
        let val = T::from_index(*state % card);
        *state /= card;
        val
    }

    #[inline(always)]
    pub fn dynamic_decode_step<T: DynStrideIndex>(state: &mut usize, spec: &T::Spec) -> T {
        let card = T::cardinality(spec);
        let val = T::from_index_with(*state % card, spec);
        *state /= card;
        val
    }
}

/// Prelude containing strictly the core traits, types and derives.
pub mod prelude {
    pub use crate::IndexOutOfBoundsError;
    pub use crate::cursor::{StaticCursor, StrideCursor, SweepExt, TrailingCursor};
    pub use crate::dynstride::DynStrideIndex;
    pub use crate::flat_cursor::FlatCursor;
    pub use crate::stride::StrideIndex;
    #[cfg(feature = "derive")]
    pub use stride_index_derive::{DynStrideIndex, StrideIndex};
}
