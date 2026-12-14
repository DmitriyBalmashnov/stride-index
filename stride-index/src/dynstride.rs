#![doc = include_str!("../docs/dynstride.md")]

use crate::stride::{StrideIndex, StrideView};

/// A runtime-parameterized bijection between a structured Rust type and a contiguous
/// `0..Self::cardinality(spec)` index range.
///
/// Every static [`StrideIndex`] type automatically implements `DynStrideIndex` with `Spec = ()`,
/// allowing static and dynamic fields to compose freely inside `#[derive(DynStrideIndex)]` types.
pub trait DynStrideIndex: Sized + 'static {
    type Spec: Copy + core::fmt::Debug + PartialEq + Eq + core::hash::Hash + Send + Sync + 'static;
    type View: StrideView;

    fn cardinality(spec: &Self::Spec) -> usize;
    fn index_with(&self, spec: &Self::Spec) -> usize;

    /// Fallible default: returns `Err` if `idx >= cardinality(spec)`.
    #[inline(always)]
    fn from_index_with(
        idx: usize,
        spec: &Self::Spec,
    ) -> Result<Self, crate::IndexOutOfBoundsError> {
        let card = Self::cardinality(spec);
        if idx >= card {
            Err(crate::IndexOutOfBoundsError {
                index: idx,
                cardinality: card,
            })
        } else {
            Ok(Self::from_index_unchecked_with(idx, spec))
        }
    }

    /// Direct decode without bounds checking.
    fn from_index_unchecked_with(idx: usize, spec: &Self::Spec) -> Self;

    /// Clamped decode: clamps out-of-bounds indices to the last valid index.
    #[inline(always)]
    fn from_index_clamped_with(idx: usize, spec: &Self::Spec) -> Self {
        let card = Self::cardinality(spec);
        let clamped = if card == 0 {
            0
        } else {
            idx.min(card.saturating_sub(1))
        };
        Self::from_index_unchecked_with(clamped, spec)
    }

    fn to_view_with(&self, spec: &Self::Spec) -> Self::View;
    fn from_view_with(view: Self::View, spec: &Self::Spec) -> Self;
}

// Blanket implementation adapting any StrideIndex to DynStrideIndex
impl<T: StrideIndex> DynStrideIndex for T {
    type Spec = ();
    type View = T::View;

    #[inline(always)]
    fn cardinality(_: &()) -> usize {
        T::CARDINALITY
    }
    #[inline(always)]
    fn index_with(&self, _: &()) -> usize {
        StrideIndex::index(self)
    }
    #[inline(always)]
    fn from_index_with(idx: usize, _: &()) -> Result<Self, crate::IndexOutOfBoundsError> {
        StrideIndex::from_index(idx)
    }
    #[inline(always)]
    fn from_index_unchecked_with(idx: usize, _: &()) -> Self {
        StrideIndex::from_index_unchecked(idx)
    }
    #[inline(always)]
    fn from_index_clamped_with(idx: usize, _: &()) -> Self {
        StrideIndex::from_index_clamped(idx)
    }
    #[inline(always)]
    fn to_view_with(&self, _: &()) -> Self::View {
        StrideIndex::to_view(self)
    }
    #[inline(always)]
    fn from_view_with(view: Self::View, _: &()) -> Self {
        StrideIndex::from_view(view)
    }
}
