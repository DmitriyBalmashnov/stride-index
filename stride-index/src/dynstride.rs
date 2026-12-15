#![doc = include_str!("../docs/dynstride.md")]

use crate::cursor::StrideCursor;
use crate::stride::StrideIndex;

/// A runtime-parameterized bijection between a structured Rust type and a contiguous
/// `0..Self::cardinality(spec)` index range.
///
/// Every static [`StrideIndex`] type automatically implements `DynStrideIndex` with `Spec = ()`,
/// allowing static and dynamic fields to compose freely inside `#[derive(DynStrideIndex)]` types.
pub trait DynStrideIndex: Sized + 'static {
    type Spec: Copy + core::fmt::Debug + PartialEq + Eq + core::hash::Hash + Send + Sync + 'static;
    type Cursor: StrideCursor<Item = Self, Spec = Self::Spec>;

    fn cardinality(spec: &Self::Spec) -> usize;
    fn index_with(&self, spec: &Self::Spec) -> usize;

    /// Decodes a flat index in `0..cardinality(spec)`, `debug_assert!`ing bounds in debug builds.
    fn from_index_with(idx: usize, spec: &Self::Spec) -> Self;

    /// Fallible decode: returns `Err` if `idx >= cardinality(spec)`.
    #[inline(always)]
    fn try_from_index_with(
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
            Ok(Self::from_index_with(idx, spec))
        }
    }

    /// Clamped decode: clamps out-of-bounds indices to the last valid index.
    #[inline(always)]
    fn from_index_clamped_with(idx: usize, spec: &Self::Spec) -> Self {
        let card = Self::cardinality(spec);
        let clamped = if card == 0 {
            0
        } else {
            idx.min(card.saturating_sub(1))
        };
        Self::from_index_with(clamped, spec)
    }

    /// Creates a [`StrideCursor`] positioned at `self` under `spec`.
    #[inline(always)]
    fn to_cursor_with(&self, spec: &Self::Spec) -> Self::Cursor {
        Self::Cursor::from_item(self, *spec)
    }

    /// Returns a cursor positioned at index `0` under `spec`, or `None` if `cardinality(spec) == 0`.
    #[inline(always)]
    fn head_cursor_with(spec: &Self::Spec) -> Option<Self::Cursor> {
        Self::Cursor::head(*spec)
    }

    /// Returns a zero-allocation iterator over every value in `0..Self::cardinality(&spec)`.
    #[inline(always)]
    fn iter_with(spec: Self::Spec) -> DynStrideIter<Self> {
        let end = Self::cardinality(&spec);
        DynStrideIter {
            range: 0..end,
            spec,
            _marker: core::marker::PhantomData,
        }
    }
}

/// Iterator over all values of a [`DynStrideIndex`] type under a given runtime spec.
pub struct DynStrideIter<T: DynStrideIndex> {
    range: core::ops::Range<usize>,
    spec: T::Spec,
    _marker: core::marker::PhantomData<fn() -> T>,
}

impl<T: DynStrideIndex> Clone for DynStrideIter<T> {
    #[inline(always)]
    fn clone(&self) -> Self {
        Self {
            range: self.range.clone(),
            spec: self.spec,
            _marker: core::marker::PhantomData,
        }
    }
}

impl<T: DynStrideIndex> core::fmt::Debug for DynStrideIter<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("DynStrideIter")
            .field("range", &self.range)
            .field("spec", &self.spec)
            .finish()
    }
}

impl<T: DynStrideIndex> Iterator for DynStrideIter<T> {
    type Item = T;

    #[inline(always)]
    fn next(&mut self) -> Option<Self::Item> {
        self.range
            .next()
            .map(|idx| T::from_index_with(idx, &self.spec))
    }

    #[inline(always)]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.range.size_hint()
    }
}

impl<T: DynStrideIndex> DoubleEndedIterator for DynStrideIter<T> {
    #[inline(always)]
    fn next_back(&mut self) -> Option<Self::Item> {
        self.range
            .next_back()
            .map(|idx| T::from_index_with(idx, &self.spec))
    }
}

impl<T: DynStrideIndex> ExactSizeIterator for DynStrideIter<T> {
    #[inline(always)]
    fn len(&self) -> usize {
        self.range.len()
    }
}

impl<T: DynStrideIndex> core::iter::FusedIterator for DynStrideIter<T> {}

// Blanket implementation adapting any StrideIndex to DynStrideIndex
impl<T: StrideIndex> DynStrideIndex for T {
    type Spec = ();
    type Cursor = T::Cursor;

    #[inline(always)]
    fn cardinality(_: &()) -> usize {
        T::CARDINALITY
    }
    #[inline(always)]
    fn index_with(&self, _: &()) -> usize {
        StrideIndex::index(self)
    }
    #[inline(always)]
    fn from_index_with(idx: usize, _: &()) -> Self {
        StrideIndex::from_index(idx)
    }
    #[inline(always)]
    fn try_from_index_with(idx: usize, _: &()) -> Result<Self, crate::IndexOutOfBoundsError> {
        StrideIndex::try_from_index(idx)
    }
    #[inline(always)]
    fn from_index_clamped_with(idx: usize, _: &()) -> Self {
        StrideIndex::from_index_clamped(idx)
    }
    #[inline(always)]
    fn to_cursor_with(&self, _: &()) -> Self::Cursor {
        StrideIndex::to_cursor(self)
    }
}
