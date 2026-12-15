#![doc = include_str!("../docs/stride.md")]

use core::ops::Range;

use crate::cursor::StrideCursor;

/// A compile-time bijection between a structured Rust type and a contiguous `0..CARDINALITY` index range.
///
/// Typically derived via `#[derive(StrideIndex)]` (requires the `derive` feature, enabled by default).
#[diagnostic::on_unimplemented(
    message = "the trait bound `{Self}: StrideIndex` is not satisfied",
    label = "the trait `StrideIndex` is not implemented for `{Self}`",
    note = "consider annotating `{Self}` with `#[derive(StrideIndex)]`"
)]
pub trait StrideIndex: Sized + 'static {
    type Cursor: StrideCursor<Item = Self, Spec = ()>;
    const CARDINALITY: usize;

    fn index(&self) -> usize;

    /// Decodes a flat index in `0..CARDINALITY`, `debug_assert!`ing bounds in debug builds.
    fn from_index(index: usize) -> Self;

    /// Fallible decode: returns `Err` if `index >= CARDINALITY`.
    #[inline(always)]
    fn try_from_index(index: usize) -> Result<Self, crate::IndexOutOfBoundsError> {
        if index >= Self::CARDINALITY {
            Err(crate::IndexOutOfBoundsError {
                index,
                cardinality: Self::CARDINALITY,
            })
        } else {
            Ok(Self::from_index(index))
        }
    }

    /// Clamped decode: clamps out-of-bounds indices to the last valid index.
    #[inline(always)]
    fn from_index_clamped(index: usize) -> Self {
        let clamped = if Self::CARDINALITY == 0 {
            0
        } else {
            index.min(Self::CARDINALITY.saturating_sub(1))
        };
        Self::from_index(clamped)
    }

    /// Creates a [`StrideCursor`] positioned at `self`.
    #[inline(always)]
    fn to_cursor(&self) -> Self::Cursor {
        Self::Cursor::from_item(self, ())
    }

    /// Returns a cursor positioned at index `0`, or `None` if `Self::CARDINALITY == 0`.
    #[inline(always)]
    fn head_cursor() -> Option<Self::Cursor> {
        Self::Cursor::head(())
    }

    /// Returns a zero-allocation iterator over every value in `0..Self::CARDINALITY`.
    #[inline(always)]
    fn iter() -> StrideIter<Self> {
        StrideIter {
            range: 0..Self::CARDINALITY,
            _marker: core::marker::PhantomData,
        }
    }
}

/// Iterator over all values of a static [`StrideIndex`] type in row-major index order.
pub struct StrideIter<T: StrideIndex> {
    range: Range<usize>,
    _marker: core::marker::PhantomData<fn() -> T>,
}

impl<T: StrideIndex> Clone for StrideIter<T> {
    #[inline(always)]
    fn clone(&self) -> Self {
        Self {
            range: self.range.clone(),
            _marker: core::marker::PhantomData,
        }
    }
}

impl<T: StrideIndex> core::fmt::Debug for StrideIter<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("StrideIter")
            .field("range", &self.range)
            .finish()
    }
}

impl<T: StrideIndex> Iterator for StrideIter<T> {
    type Item = T;

    #[inline(always)]
    fn next(&mut self) -> Option<Self::Item> {
        self.range.next().map(T::from_index)
    }

    #[inline(always)]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.range.size_hint()
    }
}

impl<T: StrideIndex> DoubleEndedIterator for StrideIter<T> {
    #[inline(always)]
    fn next_back(&mut self) -> Option<Self::Item> {
        self.range.next_back().map(T::from_index)
    }
}

impl<T: StrideIndex> ExactSizeIterator for StrideIter<T> {
    #[inline(always)]
    fn len(&self) -> usize {
        self.range.len()
    }
}

impl<T: StrideIndex> core::iter::FusedIterator for StrideIter<T> {}

impl StrideIndex for () {
    type Cursor = ();
    const CARDINALITY: usize = 1;
    #[inline(always)]
    fn index(&self) -> usize {
        0
    }
    #[inline(always)]
    fn from_index(index: usize) -> Self {
        debug_assert!(index < 1, "()::from_index: index {index} out of bounds");
    }
}
