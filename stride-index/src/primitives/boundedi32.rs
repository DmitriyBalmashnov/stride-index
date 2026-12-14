// stride-index/src/primitives/boundedi32.rs

use super::DynBoundedUsize;
use super::boundedusize::clamp_index;
use crate::{DynStrideIndex, StrideIndex, StrideView};
use core::marker::PhantomData;
use core::ops::{Deref, Range};

#[inline(always)]
const fn clamp_i32(val: i32, min: i32, max: i32) -> i32 {
    if val < min {
        min
    } else if val > max {
        max
    } else {
        val
    }
}

/// A zero-cost, transparent single-word View parameterized by the indexed type `T`.
#[repr(transparent)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent, bound = ""))]
pub struct BoundedView<T> {
    index: usize,
    _marker: PhantomData<fn() -> T>,
}

impl<T: StrideIndex> BoundedView<T> {
    #[inline(always)]
    pub const fn new(index: usize) -> Result<Self, crate::IndexOutOfBoundsError> {
        if index >= T::CARDINALITY {
            Err(crate::IndexOutOfBoundsError {
                index,
                cardinality: T::CARDINALITY,
            })
        } else {
            Ok(Self {
                index,
                _marker: PhantomData,
            })
        }
    }

    #[must_use]
    #[inline(always)]
    pub const fn new_unchecked(index: usize) -> Self {
        Self {
            index,
            _marker: PhantomData,
        }
    }

    #[must_use]
    #[inline(always)]
    pub const fn new_clamped(index: usize) -> Self {
        Self {
            index: clamp_index(index, T::CARDINALITY),
            _marker: PhantomData,
        }
    }

    #[must_use]
    #[inline(always)]
    pub const fn get(&self) -> usize {
        self.index
    }
}

impl<T: StrideIndex> StrideView for BoundedView<T> {
    #[inline(always)]
    fn index(&self) -> usize {
        self.index
    }

    #[inline(always)]
    fn range(&self) -> Range<usize> {
        0..T::CARDINALITY
    }

    #[inline(always)]
    fn set_unchecked(&mut self, val: usize) {
        self.index = val;
    }

    #[inline(always)]
    fn set_clamped(&mut self, val: usize) {
        self.index = clamp_index(val, T::CARDINALITY);
    }
}

// --- Unconditional Core Traits (Bypasses derive trait-bound trap) ---

impl<T> Copy for BoundedView<T> {}

impl<T> Clone for BoundedView<T> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> PartialEq for BoundedView<T> {
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index
    }
}

impl<T> Eq for BoundedView<T> {}

impl<T> PartialOrd for BoundedView<T> {
    #[inline(always)]
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl<T> Ord for BoundedView<T> {
    #[inline(always)]
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        self.index.cmp(&other.index)
    }
}

impl<T> core::hash::Hash for BoundedView<T> {
    #[inline(always)]
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        self.index.hash(state);
    }
}

impl<T> core::fmt::Debug for BoundedView<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple("BoundedView").field(&self.index).finish()
    }
}

impl<T> core::fmt::Display for BoundedView<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}", self.index)
    }
}

impl<T> Deref for BoundedView<T> {
    type Target = usize;

    #[inline(always)]
    fn deref(&self) -> &Self::Target {
        &self.index
    }
}

impl<T: StrideIndex> Default for BoundedView<T> {
    #[inline(always)]
    fn default() -> Self {
        Self::new_clamped(0)
    }
}

// Type alias for backwards compatibility or explicit naming
#[allow(dead_code)]
pub type BoundedI32View<const MIN: i32, const MAX: i32> = BoundedView<BoundedI32<MIN, MAX>>;

/// Statically bounded i32 with clean inline const generics.
#[derive(Debug, PartialEq, Hash, Eq, Copy, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct BoundedI32<const MIN: i32, const MAX: i32> {
    val: i32,
}

impl<const MIN: i32, const MAX: i32> BoundedI32<MIN, MAX> {
    pub const CARDINALITY: usize = {
        assert!(MIN <= MAX, "BoundedI32: MIN must be <= MAX");
        let span = (MAX as i64)
            .checked_sub(MIN as i64)
            .expect("BoundedI32: span underflow")
            .checked_add(1)
            .expect("BoundedI32: span overflow");
        assert!(
            (span as u128) <= usize::MAX as u128,
            "BoundedI32: cardinality exceeds usize::MAX"
        );
        span as usize
    };

    #[inline(always)]
    pub const fn new(val: i32) -> Result<Self, crate::IndexOutOfBoundsError> {
        if val < MIN || val > MAX {
            let diff = val as i64 - MIN as i64;
            let idx = if diff < 0 { 0 } else { diff } as usize;
            Err(crate::IndexOutOfBoundsError {
                index: idx,
                cardinality: Self::CARDINALITY,
            })
        } else {
            Ok(Self { val })
        }
    }

    #[must_use]
    #[inline(always)]
    pub const fn new_unchecked(val: i32) -> Self {
        Self { val }
    }

    #[must_use]
    #[inline(always)]
    pub const fn new_clamped(val: i32) -> Self {
        Self {
            val: clamp_i32(val, MIN, MAX),
        }
    }

    #[must_use]
    #[inline(always)]
    pub fn get(&self) -> i32 {
        self.val
    }

    #[inline(always)]
    pub fn from_index(index: usize) -> Result<Self, crate::IndexOutOfBoundsError> {
        <Self as StrideIndex>::from_index(index)
    }
    #[inline(always)]
    pub fn from_index_unchecked(index: usize) -> Self {
        <Self as StrideIndex>::from_index_unchecked(index)
    }
    #[inline(always)]
    pub fn from_index_clamped(index: usize) -> Self {
        <Self as StrideIndex>::from_index_clamped(index)
    }
    #[inline(always)]
    pub fn index(&self) -> usize {
        <Self as StrideIndex>::index(self)
    }
    #[inline(always)]
    pub fn to_view(&self) -> BoundedView<Self> {
        <Self as StrideIndex>::to_view(self)
    }
    #[inline(always)]
    pub fn from_view(view: BoundedView<Self>) -> Self {
        <Self as StrideIndex>::from_view(view)
    }
}

impl<const MIN: i32, const MAX: i32> From<i32> for BoundedI32<MIN, MAX> {
    #[inline(always)]
    fn from(value: i32) -> Self {
        Self::new_clamped(value)
    }
}

impl<const MIN: i32, const MAX: i32> StrideIndex for BoundedI32<MIN, MAX> {
    type View = BoundedView<Self>;
    const CARDINALITY: usize = Self::CARDINALITY;

    #[inline(always)]
    fn index(&self) -> usize {
        (self.val as i64 - MIN as i64) as usize
    }

    #[inline(always)]
    fn from_index_unchecked(index: usize) -> Self {
        Self {
            val: (MIN as i64 + index as i64) as i32,
        }
    }

    #[inline(always)]
    fn to_view(&self) -> Self::View {
        BoundedView {
            index: self.index(),
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    fn from_view(view: Self::View) -> Self {
        Self::from_index_unchecked(view.index)
    }
}

/// A runtime-bounded `i32` indexed relative to a [`DynBoundedI32Spec`] (`min..=max`).
#[derive(Clone, Copy, Debug, PartialEq, Hash, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct DynBoundedI32(pub i32);

/// Runtime inclusive bounds (`min..=max`) specifying the valid domain of a [`DynBoundedI32`].
#[derive(Clone, Copy, Debug, PartialEq, Hash, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct DynBoundedI32Spec {
    min: i32,
    max: i32,
}

impl DynBoundedI32Spec {
    #[must_use]
    #[inline(always)]
    pub const fn new(min: i32, max: i32) -> Self {
        assert!(min <= max, "DynBoundedI32Spec: min must be <= max");
        Self { min, max }
    }
    #[must_use]
    #[inline(always)]
    pub const fn min(&self) -> i32 {
        self.min
    }
    #[must_use]
    #[inline(always)]
    pub const fn max(&self) -> i32 {
        self.max
    }
}

impl DynBoundedI32 {
    #[inline(always)]
    pub const fn new(
        val: i32,
        spec: &DynBoundedI32Spec,
    ) -> Result<Self, crate::IndexOutOfBoundsError> {
        if val < spec.min || val > spec.max {
            let span = spec.max as i64 - spec.min as i64 + 1;
            let card = if span < 0 { 0 } else { span } as usize;
            let diff = val as i64 - spec.min as i64;
            let idx = if diff < 0 { 0 } else { diff } as usize;
            Err(crate::IndexOutOfBoundsError {
                index: idx,
                cardinality: card,
            })
        } else {
            Ok(Self(val))
        }
    }

    #[must_use]
    #[inline(always)]
    pub const fn new_unchecked(val: i32) -> Self {
        Self(val)
    }

    #[must_use]
    #[inline(always)]
    pub const fn new_clamped(val: i32, spec: &DynBoundedI32Spec) -> Self {
        Self(clamp_i32(val, spec.min, spec.max))
    }
}

impl DynStrideIndex for DynBoundedI32 {
    type Spec = DynBoundedI32Spec;
    type View = DynBoundedUsize;

    #[inline(always)]
    fn cardinality(spec: &Self::Spec) -> usize {
        let span = (spec.max as i64)
            .checked_sub(spec.min as i64)
            .expect("DynBoundedI32: span underflow")
            .checked_add(1)
            .expect("DynBoundedI32: span overflow");
        (if span < 0 { 0 } else { span }) as usize
    }

    #[inline(always)]
    fn index_with(&self, spec: &Self::Spec) -> usize {
        let clamped = clamp_i32(self.0, spec.min, spec.max);
        let diff = clamped as i64 - spec.min as i64;
        (if diff < 0 { 0 } else { diff }) as usize
    }

    #[inline(always)]
    fn from_index_unchecked_with(idx: usize, spec: &Self::Spec) -> Self {
        Self((spec.min as i64 + idx as i64) as i32)
    }

    #[inline(always)]
    fn from_index_clamped_with(idx: usize, spec: &Self::Spec) -> Self {
        let card = Self::cardinality(spec);
        let clamped = clamp_index(idx, card);
        Self((spec.min as i64 + clamped as i64) as i32)
    }

    #[inline(always)]
    fn to_view_with(&self, spec: &Self::Spec) -> Self::View {
        DynBoundedUsize::new_clamped(self.index_with(spec), Self::cardinality(spec))
    }

    #[inline(always)]
    fn from_view_with(view: Self::View, spec: &Self::Spec) -> Self {
        Self::from_index_clamped_with(view.get(), spec)
    }
}
