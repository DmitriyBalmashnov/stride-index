# `stride-index`

**I wrote Horner's fold so you don't have to.**

`stride-index` is a `#![no_std]`, zero-cost mixed-radix indexing library for Rust. Derive `StrideIndex` (compile-time bounds) or `DynStrideIndex` (runtime bounds) on structs and enums to map multi-dimensional coordinates bidirectionally onto flat `0..N` slice indices.

## Quick Example

```rust
use stride_index::{StrideIndex, StrideView, primitives::BoundedI32};

#[derive(StrideIndex, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Wait,
    Move { dx: BoundedI32<-1, 1>, dy: BoundedI32<-1, 1> },
    Cast(BoundedI32<0, 3>),
}

/// Pick the highest-scoring legal action from a flat `&[f32]` score table.
fn best_action(scores: &[f32], can_cast: bool) -> Action {
    assert_eq!(scores.len(), Action::CARDINALITY);
    let mut view = Action::Wait.to_view();

    let best = view
        .iter()
        .map(|i| {
            view.set_unchecked(i);
            view
        })
        .filter(|v| can_cast || !matches!(v, ActionView::Cast(..)))
        .max_by(|a, b| scores[a.index()].total_cmp(&scores[b.index()]))
        .expect("Action::CARDINALITY > 0");

    Action::from_view(best)
}
```

## Learn More

- [`stride-index`](stride-index/README.md) — core traits (`StrideIndex`, `DynStrideIndex`, `StrideView`), built-in primitives, examples, and memory layout.
- [`stride-index-derive`](stride-index-derive/docs/README.md) — derive macro architecture and code-generation stages.

## License

Licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
