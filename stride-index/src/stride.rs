#![doc = include_str!("../docs/stride.md")]

use core::ops::Range;

/// A compile-time bijection between a structured Rust type and a contiguous `0..CARDINALITY` index range.
///
/// Typically derived via `#[derive(StrideIndex)]` (requires the `derive` feature, enabled by default).
#[diagnostic::on_unimplemented(
    message = "the trait bound `{Self}: StrideIndex` is not satisfied",
    label = "the trait `StrideIndex` is not implemented for `{Self}`",
    note = "consider annotating `{Self}` with `#[derive(StrideIndex)]`"
)]
pub trait StrideIndex: Sized + 'static {
    type View: StrideView;
    const CARDINALITY: usize;

    fn index(&self) -> usize;

    /// Fallible default: returns `Err` if `index >= CARDINALITY`.
    #[inline(always)]
    fn from_index(index: usize) -> Result<Self, crate::IndexOutOfBoundsError> {
        if index >= Self::CARDINALITY {
            Err(crate::IndexOutOfBoundsError {
                index,
                cardinality: Self::CARDINALITY,
            })
        } else {
            Ok(Self::from_index_unchecked(index))
        }
    }

    /// Direct decode without bounds checking.
    fn from_index_unchecked(index: usize) -> Self;

    /// Clamped decode: clamps out-of-bounds indices to the last valid index.
    #[inline(always)]
    fn from_index_clamped(index: usize) -> Self {
        let clamped = if Self::CARDINALITY == 0 {
            0
        } else {
            index.min(Self::CARDINALITY.saturating_sub(1))
        };
        Self::from_index_unchecked(clamped)
    }

    fn to_view(&self) -> Self::View;
    fn from_view(view: Self::View) -> Self;
}

/// A lightweight, copyable view over an indexed value's flat `usize` coordinate space.
///
/// Enables in-place coordinate updates, O(1) range queries, and zero-allocation iteration
/// over all valid flat indices via [`StrideView::iter`].
pub trait StrideView: Copy + Clone + core::fmt::Debug + PartialEq + Send + Sync + 'static {
    // --- Required Methods (Must be implemented per type) ---

    /// Computes the flat scalar index offset.
    fn index(&self) -> usize;

    /// Returns the valid range `0..CARDINALITY` for this view.
    fn range(&self) -> Range<usize>;

    /// Updates the view's value without bounds checking.
    fn set_unchecked(&mut self, val: usize);

    // --- Provided Default Methods (Comes free for all views!) ---

    /// Updates the view's value in-place, returning `Err` if `val >= size()`.
    #[inline(always)]
    fn set(&mut self, val: usize) -> Result<(), crate::IndexOutOfBoundsError> {
        let card = self.size();
        if val >= card {
            Err(crate::IndexOutOfBoundsError {
                index: val,
                cardinality: card,
            })
        } else {
            self.set_unchecked(val);
            Ok(())
        }
    }

    /// Updates the view's value in-place, clamping to valid range boundaries.
    #[inline(always)]
    fn set_clamped(&mut self, val: usize) {
        let card = self.size();
        let clamped = if card == 0 {
            0
        } else {
            val.min(card.saturating_sub(1))
        };
        self.set_unchecked(clamped);
    }

    /// Returns the total size (cardinality) of this view.
    #[inline(always)]
    fn size(&self) -> usize {
        let r = self.range();
        r.end.saturating_sub(r.start)
    }

    /// Returns a stack-allocated iterator over all valid indices in this view.
    #[inline(always)]
    fn iter(&self) -> Range<usize> {
        self.range() // Range<usize> natively implements DoubleEndedIterator + ExactSizeIterator in `core`!
    }

    /// Returns true if the view space has zero elements.
    #[inline(always)]
    fn is_empty(&self) -> bool {
        self.size() == 0
    }
}

// Unit implementation for ()
impl StrideView for () {
    #[inline(always)]
    fn index(&self) -> usize {
        0
    }
    #[inline(always)]
    fn range(&self) -> Range<usize> {
        0..1
    }
    #[inline(always)]
    fn set_unchecked(&mut self, _val: usize) {}
}

impl StrideIndex for () {
    type View = ();
    const CARDINALITY: usize = 1;
    #[inline(always)]
    fn index(&self) -> usize {
        0
    }
    #[inline(always)]
    fn from_index_unchecked(_: usize) -> Self {
        ()
    }
    #[inline(always)]
    fn to_view(&self) -> Self::View {
        ()
    }
    #[inline(always)]
    fn from_view(_: Self::View) -> Self {
        ()
    }
}
