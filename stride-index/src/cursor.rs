use core::ops::{Bound, Range, RangeBounds};

/// A self-contained, copyable cursor over an indexed type's flat `usize` coordinate space.
///
/// Every `StrideCursor` knows its domain [`Item`](Self::Item) and runtime [`Spec`](Self::Spec)
/// (`()` for static types), enabling in-place coordinate updates, direct domain decoding via
/// [`item()`](Self::item), domain mutation via [`set_item()`](Self::set_item), and O(1) range
/// queries without threading `&spec` through call sites.
pub trait StrideCursor: Copy + Clone + core::fmt::Debug + PartialEq + Send + Sync + 'static {
    /// The domain type this cursor indexes and decodes to.
    type Item: crate::DynStrideIndex<Spec = Self::Spec>;
    /// The runtime spec parameterizing this cursor (`()` for static types).
    type Spec: Copy + core::fmt::Debug + PartialEq + Eq + core::hash::Hash + Send + Sync + 'static;

    // --- Required Methods ---

    /// Constructs a cursor positioned at `item` under `spec`.
    fn from_item(item: &Self::Item, spec: Self::Spec) -> Self;

    /// Constructs a cursor positioned at `index` under `spec`, `debug_assert!`ing that
    /// `index < cardinality(&spec)`.
    fn from_index(index: usize, spec: Self::Spec) -> Self;

    /// Returns the runtime spec held by this cursor (`()` for static types).
    fn spec(&self) -> Self::Spec;

    /// Computes the flat scalar index offset.
    fn index(&self) -> usize;

    /// Returns the valid range `0..cardinality` for this cursor.
    fn range(&self) -> Range<usize>;

    /// Updates the cursor's value in-place, `debug_assert!`ing that `val < self.size()`.
    fn set(&mut self, val: usize);

    /// Decodes the current cursor position back into its domain value.
    fn item(&self) -> Self::Item;

    // --- Provided Default Methods ---

    /// Fallibly constructs a cursor positioned at `index`, returning `Err` if `index >= cardinality`.
    #[inline(always)]
    fn try_from_index(
        index: usize,
        spec: Self::Spec,
    ) -> Result<Self, crate::IndexOutOfBoundsError> {
        let cardinality = <Self::Item as crate::DynStrideIndex>::cardinality(&spec);
        if index >= cardinality {
            Err(crate::IndexOutOfBoundsError { index, cardinality })
        } else {
            Ok(Self::from_index(index, spec))
        }
    }

    /// Constructs a cursor positioned at index `0`, or `None` if `cardinality(&spec) == 0`.
    #[inline(always)]
    fn head(spec: Self::Spec) -> Option<Self> {
        if <Self::Item as crate::DynStrideIndex>::cardinality(&spec) == 0 {
            None
        } else {
            Some(Self::from_index(0, spec))
        }
    }

    /// Updates the cursor's value in-place, returning `Err` if `val >= self.size()`.
    #[inline(always)]
    fn try_set(&mut self, val: usize) -> Result<(), crate::IndexOutOfBoundsError> {
        let card = self.size();
        if val >= card {
            Err(crate::IndexOutOfBoundsError {
                index: val,
                cardinality: card,
            })
        } else {
            self.set(val);
            Ok(())
        }
    }

    /// Updates the cursor's value in-place, clamping to valid range boundaries.
    #[inline(always)]
    fn set_clamped(&mut self, val: usize) {
        let card = self.size();
        if card == 0 {
            return;
        }
        self.set(val.min(card - 1));
    }

    /// Updates the cursor's position directly from a domain value, `debug_assert!`ing that the
    /// resulting index is in bounds (`< self.size()`).
    #[inline(always)]
    fn set_item(&mut self, item: &Self::Item) {
        let spec = self.spec();
        let idx = <Self::Item as crate::DynStrideIndex>::index_with(item, &spec);
        self.set(idx);
    }

    /// Updates the cursor's position from a domain value, returning `Err` if the resulting
    /// index is out of bounds (`>= self.size()`).
    #[inline(always)]
    fn try_set_item(&mut self, item: &Self::Item) -> Result<(), crate::IndexOutOfBoundsError> {
        let spec = self.spec();
        let idx = <Self::Item as crate::DynStrideIndex>::index_with(item, &spec);
        self.try_set(idx)
    }

    /// Updates the cursor's position from a domain value, clamping the resulting index to
    /// `0..self.size()`.
    #[inline(always)]
    fn set_item_clamped(&mut self, item: &Self::Item) {
        let spec = self.spec();
        let idx = <Self::Item as crate::DynStrideIndex>::index_with(item, &spec);
        self.set_clamped(idx);
    }

    /// Returns the total size (cardinality) of this cursor.
    #[inline(always)]
    fn size(&self) -> usize {
        let r = self.range();
        r.end.saturating_sub(r.start)
    }

    /// Returns `true` if the cursor space has zero elements.
    #[inline(always)]
    fn is_empty(&self) -> bool {
        self.size() == 0
    }

    /// Resolves a domain-value range (`a..b`, `a..=b`, `a..`, `..b`, `..=b`, `..`) into a
    /// clamped flat index `Range<usize>` within `0..self.size()`.
    #[inline(always)]
    fn item_range(&self, bounds: impl RangeBounds<Self::Item>) -> Range<usize> {
        let spec = self.spec();
        let size = self.size();
        let start = match bounds.start_bound() {
            Bound::Included(item) => {
                <Self::Item as crate::DynStrideIndex>::index_with(item, &spec).min(size)
            }
            Bound::Excluded(item) => {
                <Self::Item as crate::DynStrideIndex>::index_with(item, &spec)
                    .saturating_add(1)
                    .min(size)
            }
            Bound::Unbounded => 0,
        };
        let end = match bounds.end_bound() {
            Bound::Included(item) => {
                <Self::Item as crate::DynStrideIndex>::index_with(item, &spec)
                    .saturating_add(1)
                    .min(size)
            }
            Bound::Excluded(item) => {
                <Self::Item as crate::DynStrideIndex>::index_with(item, &spec).min(size)
            }
            Bound::Unbounded => size,
        };
        start..end.max(start)
    }

    /// Returns a zero-allocation iterator yielding updated copies of `self` as `axis` sweeps
    /// across its full `0..size()` range.
    #[inline(always)]
    fn sweep<C: StrideCursor>(
        mut self,
        mut axis: impl FnMut(&mut Self) -> &mut C,
    ) -> impl DoubleEndedIterator<Item = Self> + ExactSizeIterator {
        let range = axis(&mut self).range();
        range.map(move |i| {
            let mut next = self;
            axis(&mut next).set(i);
            next
        })
    }

    /// Returns a zero-allocation iterator yielding updated copies of `self` as `axis` sweeps
    /// across `range` (clamped to `0..axis.size()`).
    #[inline(always)]
    fn sweep_range<C: StrideCursor>(
        mut self,
        mut axis: impl FnMut(&mut Self) -> &mut C,
        range: Range<usize>,
    ) -> impl DoubleEndedIterator<Item = Self> + ExactSizeIterator {
        let max = axis(&mut self).size();
        let clamped = range.start.min(max)..range.end.min(max);
        clamped.map(move |i| {
            let mut next = self;
            axis(&mut next).set(i);
            next
        })
    }

    /// Returns a zero-allocation iterator yielding updated copies of `self` as `axis` sweeps
    /// across a domain-value range (`a..b`, `a..=b`, `a..`, `..=b`, `..`).
    #[inline(always)]
    fn sweep_items<C: StrideCursor>(
        mut self,
        mut axis: impl FnMut(&mut Self) -> &mut C,
        bounds: impl RangeBounds<C::Item>,
    ) -> impl DoubleEndedIterator<Item = Self> + ExactSizeIterator {
        let range = axis(&mut self).item_range(bounds);
        self.sweep_range(axis, range)
    }
}

/// A [`StrideCursor`] whose last (trailing) field is guaranteed to be contiguous (stride 1).
///
/// Automatically implemented by `#[derive(StrideIndex)]` and `#[derive(DynStrideIndex)]`
/// for non-empty structs. Because the trailing field is fixed at compile time,
/// [`trailing_range`](TrailingCursor::trailing_range) cannot be misused with a non-trailing field.
pub trait TrailingCursor: StrideCursor {
    /// The cursor type of the trailing (stride-1) field.
    type Trailing: StrideCursor;

    /// Returns a reference to the trailing (stride-1) child cursor.
    fn trailing(&self) -> &Self::Trailing;

    /// Returns the contiguous flat index range for the trailing (stride-1) field
    /// (`start..start + self.trailing().size()`) in O(1) without mutating `self`.
    #[inline(always)]
    fn trailing_range(&self) -> Range<usize> {
        if self.is_empty() {
            return 0..0;
        }
        let last = self.trailing();
        let start = self.index() - last.index();
        start..start + last.size()
    }
}

/// Extension trait for chaining [`StrideCursor::sweep`], [`StrideCursor::sweep_range`], and
/// [`StrideCursor::sweep_items`] directly on any `Iterator<Item = C>` without writing
/// `.flat_map(|c| c.sweep(...))`.
pub trait SweepExt<C: StrideCursor>: Iterator<Item = C> + Sized {
    /// Sweeps `axis` across its full `0..size()` range for every cursor yielded by `self`.
    #[inline(always)]
    fn sweep<Child: StrideCursor>(
        self,
        axis: impl FnMut(&mut C) -> &mut Child + Copy,
    ) -> impl Iterator<Item = C> {
        self.flat_map(move |c| c.sweep(axis))
    }

    /// Sweeps `axis` across `range` (clamped to `0..axis.size()`) for every cursor yielded by `self`.
    #[inline(always)]
    fn sweep_range<Child: StrideCursor>(
        self,
        axis: impl FnMut(&mut C) -> &mut Child + Copy,
        range: Range<usize>,
    ) -> impl Iterator<Item = C> {
        self.flat_map(move |c| c.sweep_range(axis, range.clone()))
    }

    /// Sweeps `axis` across a domain-value range for every cursor yielded by `self`.
    #[inline(always)]
    fn sweep_items<Child: StrideCursor>(
        self,
        axis: impl FnMut(&mut C) -> &mut Child + Copy,
        bounds: impl RangeBounds<Child::Item> + Clone,
    ) -> impl Iterator<Item = C> {
        self.flat_map(move |c| c.sweep_items(axis, bounds.clone()))
    }

    /// Yields the contiguous [`trailing_range`](TrailingCursor::trailing_range) for every cursor
    /// yielded by `self`.
    ///
    /// Useful for mutable slice loops (`for r in cursor.sweep(...).trailing_ranges() { data[r].fill(0); }`).
    #[inline(always)]
    fn trailing_ranges(self) -> impl Iterator<Item = Range<usize>>
    where
        C: TrailingCursor,
    {
        self.map(|c| c.trailing_range())
    }

    /// Yields the contiguous trailing slice `&data[c.trailing_range()]` for every cursor
    /// yielded by `self`.
    ///
    /// Pair with [`.flatten()`](Iterator::flatten) for element-wise reductions, or map over
    /// each slice directly for row-wise operations (e.g. per-state `argmax`).
    #[inline(always)]
    fn trailing_slices<'a, T>(self, data: &'a [T]) -> impl Iterator<Item = &'a [T]>
    where
        C: TrailingCursor,
    {
        self.map(|c| &data[c.trailing_range()])
    }
}

impl<C: StrideCursor, I: Iterator<Item = C>> SweepExt<C> for I {}

/// Convenience constructors for static [`StrideCursor`]s (`Spec = ()`) so callers never pass `()`.
pub trait StaticCursor: StrideCursor<Spec = ()> {
    #[inline(always)]
    fn from_static(item: &Self::Item) -> Self {
        Self::from_item(item, ())
    }

    #[inline(always)]
    fn from_static_index(index: usize) -> Self {
        Self::from_index(index, ())
    }

    #[inline(always)]
    fn try_from_static_index(index: usize) -> Result<Self, crate::IndexOutOfBoundsError> {
        Self::try_from_index(index, ())
    }

    #[inline(always)]
    fn static_head() -> Option<Self> {
        Self::head(())
    }
}

impl<C: StrideCursor<Spec = ()>> StaticCursor for C {}

// Unit implementation for ()
impl StrideCursor for () {
    type Item = ();
    type Spec = ();

    #[inline(always)]
    fn from_item(_: &(), _: ()) -> Self {}
    #[inline(always)]
    fn from_index(index: usize, _: ()) -> Self {
        debug_assert!(index < 1, "()::from_index: index {index} out of bounds");
    }
    #[inline(always)]
    fn spec(&self) -> () {}
    #[inline(always)]
    fn index(&self) -> usize {
        0
    }
    #[inline(always)]
    fn range(&self) -> Range<usize> {
        0..1
    }
    #[inline(always)]
    fn set(&mut self, val: usize) {
        debug_assert!(val < 1, "()::set: index {val} out of bounds");
    }
    #[inline(always)]
    fn item(&self) -> () {}
}
