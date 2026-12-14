#![doc = include_str!("../../docs/primitives.md")]

mod binnedfloat;
mod boundedi32;
mod boundedusize;

pub use binnedfloat::{BinnedF32, BinnedF64, BinnedFloat, BinnedFloatScalar, FloatBounds};
pub use boundedi32::{BoundedI32, BoundedView, DynBoundedI32, DynBoundedI32Spec};
pub use boundedusize::{BoundedUsize, DynBoundedUsize};

/// Guide for manually implementing [`StrideIndex`](crate::StrideIndex) and
/// [`DynStrideIndex`](crate::DynStrideIndex) on custom leaf primitives.
#[cfg(any(doc, doctest))]
#[doc = include_str!("../../docs/custom_primitives.md")]
pub mod custom_primitives {}
