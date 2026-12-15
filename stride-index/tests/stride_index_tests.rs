//! `stride-index`'s integration tests, built as one binary: each file in
//! `suites/` is a module.

#[path = "suites/bounded_types_tests.rs"]
mod bounded_types_tests;
#[path = "suites/derive_tests.rs"]
mod derive_tests;
#[path = "suites/enum_view_tests.rs"]
mod enum_view_tests;
#[path = "suites/flat_view_tests.rs"]
mod flat_view_tests;
#[path = "suites/generics_tests.rs"]
mod generics_tests;
#[cfg(feature = "serde")]
#[path = "suites/serde_tests.rs"]
mod serde_tests;
#[path = "suites/struct_view_tests.rs"]
mod struct_view_tests;
#[path = "suites/view_invariant_tests.rs"]
mod view_invariant_tests;
#[path = "suites/view_sweep_trailing_tests.rs"]
mod view_sweep_trailing_tests;
