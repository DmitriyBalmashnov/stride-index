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
//! #[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)] // Generates `FacingView`
//! pub enum Facing { North, East, South, West }
//!
//! #[derive(Clone, Copy, Debug, PartialEq, StrideIndex)] // Generates `StateView`
//! pub struct State {
//!     pub x: BoundedI32<0, 9>,
//!     pub y: BoundedI32<0, 9>,
//!     pub facing: Facing,
//!     pub hp: Health,
//! }
//!
//! #[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)] // Generates `ActionView`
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
//! ### 3. Wrap in generic containers
//!
//! `#[derive(StrideIndex)]` also works on generic structs and enums, so you can build reusable wrappers
//! like a `(State, Action)` pair:
//!
//! ```rust
//! use stride_index::StrideIndex;
//!
//! #[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)] // Generates `StateActionView<S, A>`
//! pub struct StateAction<S: StrideIndex, A: StrideIndex> {
//!     pub state: S,
//!     pub action: A,
//! }
//! ```
//!
//! ### 4. Inspect and mutate fields with generated `*View` cursors
//!
//! Every `#[derive(StrideIndex)]` generates a companion `<Name>View` type (also accessible as
//! [`ViewOf<T>`]) in the same module, implementing [`StrideView`]. Each view is a self-contained
//! cursor supporting both index-space (`set`, `index`, `range`) and domain-space (`set_item`, `item`)
//! operations on individual fields or the whole container:
//!
//! ```rust
//! # use stride_index::{StaticView, StrideIndex, StrideView, ViewOf, binned_f32, primitives::BoundedI32};
//! # binned_f32!(Health, 0.0, 100.0, 5);
//! # #[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)]
//! # pub enum Facing { North, East, South, West }
//! # #[derive(Clone, Copy, Debug, PartialEq, StrideIndex)]
//! # pub struct State { pub x: BoundedI32<0, 9>, pub y: BoundedI32<0, 9>, pub facing: Facing, pub hp: Health }
//! let state = State { x: 3.into(), y: 7.into(), facing: Facing::North, hp: 85.0.into() };
//!
//! // `StateView` was generated alongside `State` by `#[derive(StrideIndex)]`:
//! let mut view: StateView = ViewOf::<State>::from_static(&state);
//! assert_eq!(view.x.range(), 0..10);
//!
//! // Mutate a field by flat index (`set`) or directly by domain value (`set_item`):
//! view.x.set(5);
//! view.facing.set_item(&Facing::East);
//! assert_eq!(view.x.item(), BoundedI32::from(5));
//! assert_eq!(view.facing.item(), Facing::East);
//! assert_eq!(view.index(), view.item().index());
//! ```
//!
//! ### 5. Put it all together
//!
//! Allocate a single flat table for the entire `State × Action` space, position a cursor at `state`,
//! and slice all 14 contiguous action Q-values directly via [`TrailingView::trailing_range`]:
//!
//! ```rust
//! # use stride_index::{StaticView, StrideIndex, StrideView, TrailingView, ViewOf, BoundedUsize, binned_f32, primitives::BoundedI32};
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
//! let mut view = ViewOf::<QKey>::static_head().unwrap();
//! view.state.set_item(&state);
//!
//! let best_action = q_table[view.trailing_range()]
//!     .iter()
//!     .enumerate()
//!     .max_by(|(_, q1), (_, q2)| q1.total_cmp(q2))
//!     .map(|(a, _)| Action::from_index(a))
//!     .unwrap();
//!
//! assert_eq!(best_action, target);
//! ```
//!
//! ## Generated Identifiers
//!
//! The derive and helper macros emit companion types into the **same module** with the **same visibility** as the annotated type `Foo`:
//! - `#[derive(StrideIndex)]` generates **`FooView`** (implementing [`StrideView`]).
//! - `#[derive(DynStrideIndex)]` generates **`FooView`**, **`FooSpec`**, and — for enums — **`Foo<Variant>Spec`** for each non-unit variant.
//! - [`binned_f32!`] / [`binned_f64!`] generate **`Name`** and **`NameBounds`**.
//!
//! ## Module Guides
//!
//! - [`stride`] — [`StrideIndex`], [`StrideView`], row-major layout, cache locality, and subview slicing.
//! - [`dynstride`] — [`DynStrideIndex`], runtime specs, and the blanket impl for static types.
//! - [`primitives`] — built-in bounded integer, binned float, and view primitives.
//! - [`primitives::custom_primitives`] — implementing [`StrideIndex`] and [`DynStrideIndex`] manually.
//! - [`prelude`] — minimal re-export of core traits, [`IndexOutOfBoundsError`], and derives.
//!
//! ## Features & Portability
//!
//! - **`#![no_std]`**: enabled unconditionally with zero heap allocations.
//! - **`derive`** *(default)*: re-exports `#[derive(StrideIndex)]` and `#[derive(DynStrideIndex)]`.
//! - **`serde`** *(optional)*: enables `no_std`-compatible `Serialize`/`Deserialize` on built-in primitives, [`FlatView`], and `*Spec` types generated by `#[derive(DynStrideIndex)]`.
//! - **32-bit / `wasm32` safety helpers**: [`assert_fits_u32`], [`fits_u32`], and [`dyn_fits_u32`].

extern crate self as stride_index;

pub mod dynstride;
mod flat_view;
pub mod primitives;
pub mod stride;
mod view;

pub use dynstride::{DynStrideIndex, DynStrideIter};
pub use flat_view::FlatView;
pub use stride::{StrideIndex, StrideIter};
pub use view::{StaticView, StrideView, SweepExt, TrailingView};

#[doc(hidden)]
pub use paste;

#[cfg(feature = "serde")]
#[doc(hidden)]
pub use ::serde as __serde;

/// Convenience alias for the [`StrideView`] associated with any [`StrideIndex`] or [`DynStrideIndex`] type.
pub type ViewOf<T> = <T as DynStrideIndex>::View;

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
    pub use crate::dynstride::DynStrideIndex;
    pub use crate::flat_view::FlatView;
    pub use crate::stride::StrideIndex;
    pub use crate::view::{StaticView, StrideView, SweepExt, TrailingView};
    #[cfg(feature = "derive")]
    pub use stride_index_derive::{DynStrideIndex, StrideIndex};
}
