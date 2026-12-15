use core::cmp::Ordering;
use core::fmt;
use core::hash::{Hash, Hasher};
use core::marker::PhantomData;
use core::ops::Range;

use crate::{DynStrideIndex, IndexOutOfBoundsError, StrideCursor, StrideIndex};

/// A self-contained flat [`StrideCursor`] storing `(index, spec)` for any [`DynStrideIndex`] type.
///
/// For static [`StrideIndex`] types (`Spec = ()`), `FlatCursor<T>` is a single `usize` with zero
/// runtime overhead. For dynamic types, it retains `T::Spec` so [`StrideCursor::item`] and
/// [`StrideCursor::set_item`] work without threading `&spec`.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(
    feature = "serde",
    serde(bound(
        serialize = "T::Spec: serde::Serialize",
        deserialize = "T::Spec: serde::Deserialize<'de>"
    ))
)]
pub struct FlatCursor<T: DynStrideIndex> {
    index: usize,
    spec: T::Spec,
    #[cfg_attr(feature = "serde", serde(skip))]
    _marker: PhantomData<fn() -> T>,
}

impl<T: DynStrideIndex> FlatCursor<T> {
    /// Returns the flat `usize` index.
    #[must_use]
    #[inline(always)]
    pub const fn get(&self) -> usize {
        self.index
    }
}

impl<T: StrideIndex> FlatCursor<T> {
    /// Creates a flat cursor for a static [`StrideIndex`] index, `debug_assert!`ing it is in bounds.
    #[must_use]
    #[inline(always)]
    pub const fn new(index: usize) -> Self {
        debug_assert!(
            index < T::CARDINALITY,
            "FlatCursor::new: index out of bounds"
        );
        Self {
            index,
            spec: (),
            _marker: PhantomData,
        }
    }

    /// Creates a flat cursor for a static [`StrideIndex`] index, returning `Err` if out of bounds.
    #[inline(always)]
    pub const fn try_new(index: usize) -> Result<Self, IndexOutOfBoundsError> {
        if index >= T::CARDINALITY {
            Err(IndexOutOfBoundsError {
                index,
                cardinality: T::CARDINALITY,
            })
        } else {
            Ok(Self {
                index,
                spec: (),
                _marker: PhantomData,
            })
        }
    }

    /// Creates a static flat cursor positioned at `index`, clamping to `0..T::CARDINALITY`.
    #[must_use]
    #[inline(always)]
    pub const fn new_clamped(index: usize) -> Self {
        let clamped = if index >= T::CARDINALITY {
            T::CARDINALITY.saturating_sub(1)
        } else {
            index
        };
        Self {
            index: clamped,
            spec: (),
            _marker: PhantomData,
        }
    }
}

impl<T: DynStrideIndex> Copy for FlatCursor<T> {}

impl<T: DynStrideIndex> Clone for FlatCursor<T> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: DynStrideIndex> fmt::Debug for FlatCursor<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FlatCursor")
            .field("index", &self.index)
            .field("spec", &self.spec)
            .finish()
    }
}

impl<T: DynStrideIndex> PartialEq for FlatCursor<T> {
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index && self.spec == other.spec
    }
}

impl<T: DynStrideIndex> Eq for FlatCursor<T> {}

impl<T: DynStrideIndex> PartialOrd for FlatCursor<T>
where
    T::Spec: PartialOrd,
{
    #[inline(always)]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        match self.spec.partial_cmp(&other.spec) {
            Some(Ordering::Equal) => self.index.partial_cmp(&other.index),
            ord => ord,
        }
    }
}

impl<T: DynStrideIndex> Ord for FlatCursor<T>
where
    T::Spec: Ord,
{
    #[inline(always)]
    fn cmp(&self, other: &Self) -> Ordering {
        self.spec
            .cmp(&other.spec)
            .then_with(|| self.index.cmp(&other.index))
    }
}

impl<T: DynStrideIndex> Hash for FlatCursor<T> {
    #[inline(always)]
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.index.hash(state);
        self.spec.hash(state);
    }
}

impl<T: StrideIndex> Default for FlatCursor<T> {
    #[inline(always)]
    fn default() -> Self {
        Self {
            index: 0,
            spec: (),
            _marker: PhantomData,
        }
    }
}

impl<T: DynStrideIndex> StrideCursor for FlatCursor<T> {
    type Item = T;
    type Spec = T::Spec;

    #[inline(always)]
    fn from_item(item: &Self::Item, spec: Self::Spec) -> Self {
        let card = T::cardinality(&spec);
        let idx = item.index_with(&spec);
        let clamped = if idx >= card {
            card.saturating_sub(1)
        } else {
            idx
        };
        Self {
            index: clamped,
            spec,
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    fn from_index(index: usize, spec: Self::Spec) -> Self {
        debug_assert!(
            index < T::cardinality(&spec),
            "FlatCursor::from_index: index {index} out of bounds for cardinality {}",
            T::cardinality(&spec)
        );
        Self {
            index,
            spec,
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    fn spec(&self) -> Self::Spec {
        self.spec
    }

    #[inline(always)]
    fn index(&self) -> usize {
        self.index
    }

    #[inline(always)]
    fn range(&self) -> Range<usize> {
        0..T::cardinality(&self.spec)
    }

    #[inline(always)]
    fn set(&mut self, val: usize) {
        debug_assert!(
            val < self.size(),
            "FlatCursor::set: index {val} out of bounds for cardinality {}",
            self.size()
        );
        self.index = val;
    }

    #[inline(always)]
    fn item(&self) -> Self::Item {
        T::from_index_with(self.index, &self.spec)
    }
}
