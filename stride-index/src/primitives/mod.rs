#![doc = include_str!("../../docs/primitives.md")]

mod binnedfloat;
mod boundedi32;
mod boundedusize;

pub use binnedfloat::{BinnedF32, BinnedF64, BinnedFloat, BinnedFloatScalar, FloatBounds};
pub use boundedi32::{BoundedI32, BoundedView, DynBoundedI32, DynBoundedI32Spec};
pub use boundedusize::{BoundedUsize, DynBoundedUsize};
