// stride-index/src/primitives/binnedfloat.rs

use crate::{BoundedView, StrideIndex};
use core::marker::PhantomData;

pub trait FloatBounds<T> {
    const MIN: T;
    const MAX: T;
}

pub trait BinnedFloatScalar<B: FloatBounds<Self>, const BINS: usize>:
    Copy + PartialOrd + PartialEq + 'static
{
    const BINBOUNDS: [Self; BINS];
    fn clamp_bounds(val: Self) -> Self;
}

impl<B: FloatBounds<f32>, const BINS: usize> BinnedFloatScalar<B, BINS> for f32 {
    const BINBOUNDS: [f32; BINS] = {
        assert!(BINS > 0, "BinnedF32 must have at least 1 bin.");
        assert!(
            B::MAX > B::MIN,
            "BinnedF32 MAX must be strictly greater than MIN."
        );

        let binsize = (B::MAX - B::MIN) / BINS as f32;
        let mut filled = [B::MIN; BINS];
        let mut i = 0;
        while i < BINS {
            filled[i] += i as f32 * binsize;
            i += 1;
        }
        filled
    };

    #[inline(always)]
    fn clamp_bounds(val: Self) -> Self {
        val.clamp(B::MIN, B::MAX)
    }
}

impl<B: FloatBounds<f64>, const BINS: usize> BinnedFloatScalar<B, BINS> for f64 {
    const BINBOUNDS: [f64; BINS] = {
        assert!(BINS > 0, "BinnedF64 must have at least 1 bin.");
        assert!(
            B::MAX > B::MIN,
            "BinnedF64 MAX must be strictly greater than MIN."
        );

        let binsize = (B::MAX - B::MIN) / BINS as f64;
        let mut filled = [B::MIN; BINS];
        let mut i = 0;
        while i < BINS {
            filled[i] += i as f64 * binsize;
            i += 1;
        }
        filled
    };

    #[inline(always)]
    fn clamp_bounds(val: Self) -> Self {
        val.clamp(B::MIN, B::MAX)
    }
}

#[derive(Debug, PartialEq, Copy, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(
    feature = "serde",
    serde(
        transparent,
        bound(serialize = "T: serde::Serialize", deserialize = "T: serde::Deserialize<'de>")
    )
)]
pub struct BinnedFloat<T, B, const BINS: usize>
where
    T: BinnedFloatScalar<B, BINS>,
    B: FloatBounds<T>,
{
    val: T,
    _marker: PhantomData<B>,
}

pub type BinnedF32<B, const BINS: usize> = BinnedFloat<f32, B, BINS>;
pub type BinnedF64<B, const BINS: usize> = BinnedFloat<f64, B, BINS>;

impl<T, B, const BINS: usize> BinnedFloat<T, B, BINS>
where
    T: BinnedFloatScalar<B, BINS>,
    B: FloatBounds<T>,
{
    #[inline(always)]
    pub fn get(&self) -> T {
        self.val
    }

    pub const BINBOUNDS: [T; BINS] = T::BINBOUNDS;
}

impl<T, B, const BINS: usize> From<T> for BinnedFloat<T, B, BINS>
where
    T: BinnedFloatScalar<B, BINS>,
    B: FloatBounds<T>,
{
    #[inline(always)]
    fn from(value: T) -> Self {
        Self {
            val: T::clamp_bounds(value),
            _marker: PhantomData,
        }
    }
}

impl<T, B, const BINS: usize> StrideIndex for BinnedFloat<T, B, BINS>
where
    T: BinnedFloatScalar<B, BINS>,
    B: FloatBounds<T> + 'static,
{
    type View = BoundedView<Self>;
    const CARDINALITY: usize = BINS;

    #[inline(always)]
    fn index(&self) -> usize {
        T::BINBOUNDS
            .partition_point(|&x| x <= self.val)
            .saturating_sub(1)
            .clamp(0, BINS.saturating_sub(1))
    }

    #[inline(always)]
    fn from_index_unchecked(index: usize) -> Self {
        Self {
            val: T::BINBOUNDS[index],
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    fn from_index_clamped(index: usize) -> Self {
        let clamped = index.min(BINS.saturating_sub(1));
        Self {
            val: T::BINBOUNDS[clamped],
            _marker: PhantomData,
        }
    }

    #[inline(always)]
    fn to_view(&self) -> Self::View {
        BoundedView::new_clamped(self.index())
    }

    #[inline(always)]
    fn from_view(view: Self::View) -> Self {
        Self::from_index_unchecked(view.get())
    }
}

#[macro_export]
macro_rules! binned_f64 {
    ($alias_name:ident, $min:expr, $max:expr, $bins:expr) => {
        $crate::binned_f64!(pub $alias_name, $min, $max, $bins);
    };
    ($vis:vis $alias_name:ident, $min:expr, $max:expr, $bins:expr) => {
        $crate::paste::paste! {
            #[derive(::core::fmt::Debug, ::core::clone::Clone, ::core::marker::Copy, ::core::cmp::PartialEq, ::core::cmp::Eq, ::core::hash::Hash)]
            $vis struct [<$alias_name Bounds>];

            impl $crate::primitives::FloatBounds<f64> for [<$alias_name Bounds>] {
                const MIN: f64 = $min;
                const MAX: f64 = $max;
            }

            $vis type $alias_name = $crate::primitives::BinnedF64<[<$alias_name Bounds>], { $bins as usize }>;
        }
    };
}

#[macro_export]
macro_rules! binned_f32 {
    ($alias_name:ident, $min:expr, $max:expr, $bins:expr) => {
        $crate::binned_f32!(pub $alias_name, $min, $max, $bins);
    };
    ($vis:vis $alias_name:ident, $min:expr, $max:expr, $bins:expr) => {
        $crate::paste::paste! {
            #[derive(::core::fmt::Debug, ::core::clone::Clone, ::core::marker::Copy, ::core::cmp::PartialEq, ::core::cmp::Eq, ::core::hash::Hash)]
            $vis struct [<$alias_name Bounds>];

            impl $crate::primitives::FloatBounds<f32> for [<$alias_name Bounds>] {
                const MIN: f32 = $min;
                const MAX: f32 = $max;
            }

            $vis type $alias_name = $crate::primitives::BinnedF32<[<$alias_name Bounds>], { $bins as usize }>;
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_relative_eq;
    use rstest::rstest;

    #[rstest]
    #[case(-10.0, 0)]
    #[case(2.0, 2)]
    #[case(5.0, 2)]
    #[case(-5.0, 1)]
    fn binnedf64_index(#[case] val: f64, #[case] idx: usize) {
        binned_f64!(A, -10.0, 5.0, 3);
        let a = A::from(val);
        assert_eq!(StrideIndex::index(&a), idx);
    }

    #[rstest]
    #[case(0, -10.0)]
    #[case(1, -5.0)]
    #[case(2, 0.0)]
    fn binnedf64_from_index(#[case] idx: usize, #[case] val: f64) {
        binned_f64!(A, -10.0, 5.0, 3);
        let a = A::from_index(idx).unwrap();
        assert_relative_eq!(a.get(), val);
    }
}
