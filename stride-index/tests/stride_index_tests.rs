//! `stride-index`'s integration tests, built as one binary: each file in
//! `suites/` is a module.

#[path = "suites/bounded_types_tests.rs"]
mod bounded_types_tests;
#[path = "suites/cursor_invariant_tests.rs"]
mod cursor_invariant_tests;
#[path = "suites/cursor_sweep_trailing_tests.rs"]
mod cursor_sweep_trailing_tests;
#[path = "suites/derive_tests.rs"]
mod derive_tests;
#[path = "suites/enum_cursor_tests.rs"]
mod enum_cursor_tests;
#[path = "suites/flat_cursor_tests.rs"]
mod flat_cursor_tests;
#[path = "suites/generics_tests.rs"]
mod generics_tests;
#[cfg(feature = "serde")]
#[path = "suites/serde_tests.rs"]
mod serde_tests;
#[path = "suites/struct_cursor_tests.rs"]
mod struct_cursor_tests;
