// stride-index/src/primitives/boundedi32.rs

use super::boundedusize::clamp_index;
use crate::{DynStrideIndex, FlatCursor, StrideIndex};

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

/// Statically bounded `i32` with inline const-generic bounds (`MIN..=MAX`).
///
/// # IDE / `rust-analyzer` Note
///
/// Current versions of `rust-analyzer` have an upstream limitation where negative const-generic
/// arguments re-emitted by proc-macros (such as `#[derive(StrideIndex)]` or
/// `#[derive(DynStrideIndex)]`) are lowered to `0` (e.g., `BoundedI32<-1, 1>` appears as
/// `BoundedI32<0, 1>` inside generated cursor types). `rustc` and `cargo check` are unaffected.
///
/// `#[derive(StrideIndex)]` avoids triggering false-positive `E0308` diagnostics on the derive
/// itself, but calling typed cursor methods like `cursor.dx.set_item(...)` or embedding a negative
/// `BoundedI32` inside `#[derive(DynStrideIndex)]` can still surface false positives in
/// `rust-analyzer`. If you hit this, place the negative-bound type behind a type alias:
///
/// ```rust
/// use stride_index::{StrideIndex, primitives::BoundedI32};
///
/// type Accel = BoundedI32<-1, 1>;
///
/// #[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)]
/// struct Action {
///     ax: Accel,
///     ay: Accel,
/// }
/// ```
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Copy, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
#[repr(transparent)]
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

    /// Creates a [`BoundedI32`], `debug_assert!`ing that `val` is within `MIN..=MAX`.
    #[must_use]
    #[inline(always)]
    pub const fn new(val: i32) -> Self {
        debug_assert!(val >= MIN && val <= MAX, "BoundedI32::new: value out of bounds");
        Self { val }
    }

    /// Creates a [`BoundedI32`], returning `Err` if `val` is outside `MIN..=MAX`.
    #[inline(always)]
    pub const fn try_new(val: i32) -> Result<Self, crate::IndexOutOfBoundsError> {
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
    pub const fn new_clamped(val: i32) -> Self {
        Self {
            val: clamp_i32(val, MIN, MAX),
        }
    }

    #[must_use]
    #[inline(always)]
    pub const fn get(&self) -> i32 {
        self.val
    }
}

impl<const MIN: i32, const MAX: i32> From<i32> for BoundedI32<MIN, MAX> {
    #[inline(always)]
    fn from(value: i32) -> Self {
        Self::new_clamped(value)
    }
}

impl<const MIN: i32, const MAX: i32> StrideIndex for BoundedI32<MIN, MAX> {
    type Cursor = FlatCursor<Self>;
    const CARDINALITY: usize = Self::CARDINALITY;

    #[inline(always)]
    fn index(&self) -> usize {
        (self.val as i64 - MIN as i64) as usize
    }

    #[inline(always)]
    fn from_index(index: usize) -> Self {
        debug_assert!(
            index < Self::CARDINALITY,
            "BoundedI32::from_index: index {index} out of bounds for cardinality {}",
            Self::CARDINALITY
        );
        Self {
            val: (MIN as i64 + index as i64) as i32,
        }
    }
}

/// A runtime-bounded `i32` indexed relative to a [`DynBoundedI32Spec`] (`min..=max`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
#[repr(transparent)]
pub struct DynBoundedI32(pub i32);

/// Runtime inclusive bounds (`min..=max`) specifying the valid domain of a [`DynBoundedI32`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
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
    /// Creates a [`DynBoundedI32`], `debug_assert!`ing that `val` is within `spec.min()..=spec.max()`.
    #[must_use]
    #[inline(always)]
    pub const fn new(val: i32, spec: &DynBoundedI32Spec) -> Self {
        debug_assert!(
            val >= spec.min && val <= spec.max,
            "DynBoundedI32::new: value out of bounds"
        );
        Self(val)
    }

    /// Creates a [`DynBoundedI32`], returning `Err` if `val` is outside `spec.min()..=spec.max()`.
    #[inline(always)]
    pub const fn try_new(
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
    pub const fn new_clamped(val: i32, spec: &DynBoundedI32Spec) -> Self {
        Self(clamp_i32(val, spec.min, spec.max))
    }

    #[must_use]
    #[inline(always)]
    pub const fn get(&self) -> i32 {
        self.0
    }
}

impl From<i32> for DynBoundedI32 {
    #[inline(always)]
    fn from(val: i32) -> Self {
        Self(val)
    }
}

impl DynStrideIndex for DynBoundedI32 {
    type Spec = DynBoundedI32Spec;
    type Cursor = FlatCursor<Self>;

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
    fn from_index_with(idx: usize, spec: &Self::Spec) -> Self {
        debug_assert!(
            idx < Self::cardinality(spec),
            "DynBoundedI32::from_index_with: index {idx} out of bounds for cardinality {}",
            Self::cardinality(spec)
        );
        Self((spec.min as i64 + idx as i64) as i32)
    }

    #[inline(always)]
    fn from_index_clamped_with(idx: usize, spec: &Self::Spec) -> Self {
        let card = Self::cardinality(spec);
        let clamped = clamp_index(idx, card);
        Self((spec.min as i64 + clamped as i64) as i32)
    }
}
