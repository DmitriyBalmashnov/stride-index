// stride-index/src/primitives/boundedusize.rs

use crate::{DynStrideIndex, StrideCursor, StrideIndex};
use core::cmp::Ordering;
use core::ops::Range;

#[inline(always)]
pub(crate) const fn clamp_index(index: usize, cardinality: usize) -> usize {
    if index >= cardinality {
        cardinality.saturating_sub(1)
    } else {
        index
    }
}

/// A zero-cost, type-safe wrapper over a compile-time bounded index in `0..CARDINALITY`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
#[repr(transparent)]
pub struct BoundedUsize<const CARDINALITY: usize> {
    index: usize,
}

impl<const CARDINALITY: usize> BoundedUsize<CARDINALITY> {
    pub const SIZE: usize = CARDINALITY;

    /// Creates a [`BoundedUsize`], `debug_assert!`ing that `index < CARDINALITY`.
    #[must_use]
    #[inline(always)]
    pub const fn new(index: usize) -> Self {
        debug_assert!(index < CARDINALITY, "BoundedUsize::new: index out of bounds");
        Self { index }
    }

    /// Creates a [`BoundedUsize`], returning `Err` if `index >= CARDINALITY`.
    #[inline(always)]
    pub const fn try_new(index: usize) -> Result<Self, crate::IndexOutOfBoundsError> {
        if index >= CARDINALITY {
            Err(crate::IndexOutOfBoundsError {
                index,
                cardinality: CARDINALITY,
            })
        } else {
            Ok(Self { index })
        }
    }

    #[must_use]
    #[inline(always)]
    pub const fn new_clamped(index: usize) -> Self {
        Self {
            index: clamp_index(index, CARDINALITY),
        }
    }

    #[must_use]
    #[inline(always)]
    pub const fn get(&self) -> usize {
        self.index
    }

    #[must_use]
    #[inline(always)]
    pub const fn index(&self) -> usize {
        self.index
    }
}

impl<const CARDINALITY: usize> StrideIndex for BoundedUsize<CARDINALITY> {
    type Cursor = Self;
    const CARDINALITY: usize = CARDINALITY;

    #[inline(always)]
    fn index(&self) -> usize {
        self.index
    }

    #[inline(always)]
    fn from_index(index: usize) -> Self {
        Self::new(index)
    }

    #[inline(always)]
    fn from_index_clamped(index: usize) -> Self {
        Self::new_clamped(index)
    }
}

impl<const CARDINALITY: usize> StrideCursor for BoundedUsize<CARDINALITY> {
    type Item = Self;
    type Spec = ();

    #[inline(always)]
    fn from_item(item: &Self::Item, _: ()) -> Self {
        *item
    }

    #[inline(always)]
    fn from_index(index: usize, _: ()) -> Self {
        Self::new(index)
    }

    #[inline(always)]
    fn spec(&self) -> () {}

    #[inline(always)]
    fn index(&self) -> usize {
        self.index
    }
    #[inline(always)]
    fn range(&self) -> Range<usize> {
        0..CARDINALITY
    }

    #[inline(always)]
    fn set(&mut self, val: usize) {
        debug_assert!(
            val < CARDINALITY,
            "BoundedUsize::set: index {val} out of bounds for cardinality {CARDINALITY}"
        );
        self.index = val;
    }

    #[inline(always)]
    fn set_clamped(&mut self, val: usize) {
        self.index = clamp_index(val, CARDINALITY);
    }

    #[inline(always)]
    fn item(&self) -> Self::Item {
        *self
    }
}

impl<const CARDINALITY: usize> Default for BoundedUsize<CARDINALITY> {
    #[inline(always)]
    fn default() -> Self {
        Self { index: 0 }
    }
}

impl<const CARDINALITY: usize> From<usize> for BoundedUsize<CARDINALITY> {
    #[inline(always)]
    fn from(val: usize) -> Self {
        Self::new_clamped(val)
    }
}

/// A zero-cost, runtime-bounded index wrapper designed for dynamic cursors.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct DynBoundedUsize {
    index: usize,
    cardinality: usize,
}

impl PartialOrd for DynBoundedUsize {
    #[inline(always)]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for DynBoundedUsize {
    #[inline(always)]
    fn cmp(&self, other: &Self) -> Ordering {
        self.cardinality
            .cmp(&other.cardinality)
            .then_with(|| self.index.cmp(&other.index))
    }
}

impl DynBoundedUsize {
    /// Creates a [`DynBoundedUsize`], `debug_assert!`ing that `index < cardinality`.
    #[must_use]
    #[inline(always)]
    pub const fn new(index: usize, cardinality: usize) -> Self {
        debug_assert!(index < cardinality, "DynBoundedUsize::new: index out of bounds");
        Self { index, cardinality }
    }

    /// Creates a [`DynBoundedUsize`], returning `Err` if `index >= cardinality`.
    #[inline(always)]
    pub const fn try_new(
        index: usize,
        cardinality: usize,
    ) -> Result<Self, crate::IndexOutOfBoundsError> {
        if index >= cardinality {
            Err(crate::IndexOutOfBoundsError { index, cardinality })
        } else {
            Ok(Self { index, cardinality })
        }
    }

    #[must_use]
    #[inline(always)]
    pub const fn new_clamped(index: usize, cardinality: usize) -> Self {
        Self {
            index: clamp_index(index, cardinality),
            cardinality,
        }
    }

    #[must_use]
    #[inline(always)]
    pub const fn get(&self) -> usize {
        self.index
    }
}

impl StrideCursor for DynBoundedUsize {
    type Item = Self;
    type Spec = usize;

    #[inline(always)]
    fn from_item(item: &Self::Item, spec: usize) -> Self {
        Self::new_clamped(item.index, spec)
    }

    #[inline(always)]
    fn from_index(index: usize, spec: usize) -> Self {
        Self::new(index, spec)
    }

    #[inline(always)]
    fn spec(&self) -> usize {
        self.cardinality
    }

    #[inline(always)]
    fn index(&self) -> usize {
        self.index
    }
    #[inline(always)]
    fn range(&self) -> Range<usize> {
        0..self.cardinality
    }

    #[inline(always)]
    fn set(&mut self, val: usize) {
        debug_assert!(
            val < self.cardinality,
            "DynBoundedUsize::set: index {val} out of bounds for cardinality {}",
            self.cardinality
        );
        self.index = val;
    }

    #[inline(always)]
    fn set_clamped(&mut self, val: usize) {
        self.index = clamp_index(val, self.cardinality);
    }

    #[inline(always)]
    fn item(&self) -> Self::Item {
        Self::new_clamped(self.index, self.cardinality)
    }
}

impl DynStrideIndex for DynBoundedUsize {
    /// The spec IS the cardinality — the leg's whole domain is
    /// `0..cardinality`, so a bare `usize` carries every bound.
    type Spec = usize;
    type Cursor = DynBoundedUsize;

    #[inline(always)]
    fn cardinality(spec: &Self::Spec) -> usize {
        *spec
    }

    #[inline(always)]
    fn index_with(&self, spec: &Self::Spec) -> usize {
        clamp_index(self.index, Self::cardinality(spec))
    }

    #[inline(always)]
    fn from_index_with(idx: usize, spec: &Self::Spec) -> Self {
        Self::new(idx, *spec)
    }

    #[inline(always)]
    fn try_from_index_with(
        idx: usize,
        spec: &Self::Spec,
    ) -> Result<Self, crate::IndexOutOfBoundsError> {
        Self::try_new(idx, *spec)
    }

    #[inline(always)]
    fn from_index_clamped_with(idx: usize, spec: &Self::Spec) -> Self {
        Self::new_clamped(idx, *spec)
    }
}
