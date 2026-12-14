#![no_std]
#![doc = include_str!("../README.md")]

extern crate self as stride_index;

pub mod dynstride;
pub mod primitives;
pub mod stride;

pub use dynstride::DynStrideIndex;
pub use stride::{StrideIndex, StrideView};

#[doc(hidden)]
pub use paste;

/// Convenience alias for the [`StrideView`] associated with a static [`StrideIndex`] type.
pub type ViewOf<T> = <T as StrideIndex>::View;
/// Convenience alias for the [`StrideView`] associated with a dynamic [`DynStrideIndex`] type.
pub type DynViewOf<T> = <T as DynStrideIndex>::View;

#[cfg(feature = "derive")]
pub use stride_index_derive::{DynStrideIndex, StrideIndex};

pub use primitives::{BoundedUsize, BoundedView, DynBoundedUsize};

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
        let val = T::from_index_unchecked(*state % card);
        *state /= card;
        val
    }

    #[inline(always)]
    pub fn dynamic_decode_step<T: DynStrideIndex>(state: &mut usize, spec: &T::Spec) -> T {
        let card = T::cardinality(spec);
        let val = T::from_index_unchecked_with(*state % card, spec);
        *state /= card;
        val
    }
}

/// Prelude containing strictly the core traits, types and derives.
pub mod prelude {
    pub use crate::IndexOutOfBoundsError;
    pub use crate::dynstride::DynStrideIndex;
    pub use crate::stride::{StrideIndex, StrideView};
    #[cfg(feature = "derive")]
    pub use stride_index_derive::{DynStrideIndex, StrideIndex};
}
