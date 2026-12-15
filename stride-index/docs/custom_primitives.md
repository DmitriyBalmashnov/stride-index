# Implementing Custom Primitives

Most composite types should just use `#[derive(StrideIndex)]` or `#[derive(DynStrideIndex)]`. When you need a custom **leaf** primitive (e.g., a domain-specific bitfield, non-uniformly spaced float bins, or an external newtype), implement the trait manually.

## 1. Manual `StrideIndex` (Compile-Time Bounds)

Implement [`StrideIndex`](crate::StrideIndex) and reuse [`FlatView<Self>`](crate::FlatView) as your `View` type so you get a zero-cost single-`usize` [`StrideView`](crate::StrideView) for free (`to_view`, `head_view`, and `iter` are all provided automatically):

```rust
use stride_index::{FlatView, StrideIndex};

/// A 4-bit unsigned value (`0..=15`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Nibble(u8);

impl Nibble {
    pub const fn new(val: u8) -> Option<Self> {
        if val < 16 { Some(Self(val)) } else { None }
    }
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl StrideIndex for Nibble {
    type View = FlatView<Self>;
    const CARDINALITY: usize = 16;

    #[inline(always)]
    fn index(&self) -> usize {
        self.0 as usize
    }

    #[inline(always)]
    fn from_index(index: usize) -> Self {
        debug_assert!(index < Self::CARDINALITY);
        Self(index as u8)
    }
}
```

Once `StrideIndex` is implemented:
- `try_from_index` (fallible), `from_index_clamped`, `to_view`, `head_view`, and `iter` come for free.
- `DynStrideIndex<Spec = ()>` is implemented automatically via the blanket impl, so `Nibble` can be used inside both `#[derive(StrideIndex)]` and `#[derive(DynStrideIndex)]` containers.

---

## 2. Manual `DynStrideIndex` (Runtime Bounds)

For a leaf type whose domain depends on a runtime `Spec`, implement [`DynStrideIndex`](crate::DynStrideIndex) and reuse [`FlatView<Self>`](crate::FlatView) as your `View` type. Your `Spec` must satisfy `Copy + Debug + PartialEq + Eq + Hash + Send + Sync + 'static`:

```rust
use stride_index::{DynStrideIndex, FlatView};

/// A runtime-bounded 0-based tile ID (`0..count`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TileId(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TileSetSpec {
    pub count: u16,
}

impl DynStrideIndex for TileId {
    type Spec = TileSetSpec;
    type View = FlatView<Self>;

    #[inline(always)]
    fn cardinality(spec: &Self::Spec) -> usize {
        spec.count as usize
    }

    #[inline(always)]
    fn index_with(&self, _spec: &Self::Spec) -> usize {
        self.0 as usize
    }

    #[inline(always)]
    fn from_index_with(idx: usize, spec: &Self::Spec) -> Self {
        debug_assert!(idx < Self::cardinality(spec));
        Self(idx as u16)
    }
}
```

`TileId` can now be embedded directly in any `#[derive(DynStrideIndex)]` struct or enum alongside other static or dynamic fields, and its `FlatView<TileId>` retains `TileSetSpec` so `view.item()` and `view.set_item(&tile)` work without threading `&spec`.

> **Note (`serde` feature):** When `stride-index`'s `serde` feature is enabled, `#[derive(DynStrideIndex)]` automatically derives `Serialize` and `Deserialize` on generated `*Spec` types. If your custom `DynStrideIndex` type is embedded inside a derived dynamic struct or enum, derive `Serialize` and `Deserialize` on your custom `Spec` as well (e.g. `#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]`).
