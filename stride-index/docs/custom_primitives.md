# Implementing Custom Primitives

Most composite types should just use `#[derive(StrideIndex)]` or `#[derive(DynStrideIndex)]`. When you need a custom **leaf** primitive (e.g., a domain-specific bitfield, non-uniformly spaced float bins, or an external newtype), implement the trait manually.

## 1. Manual `StrideIndex` (Compile-Time Bounds)

Implement [`StrideIndex`](crate::StrideIndex) and reuse [`BoundedView<Self>`](crate::BoundedView) as your `View` type so you get a zero-cost `#[repr(transparent)]` [`StrideView`](crate::StrideView) for free:

```rust
use stride_index::{BoundedView, StrideIndex};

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
    type View = BoundedView<Self>;
    const CARDINALITY: usize = 16;

    #[inline(always)]
    fn index(&self) -> usize {
        self.0 as usize
    }

    #[inline(always)]
    fn from_index_unchecked(index: usize) -> Self {
        Self(index as u8)
    }

    #[inline(always)]
    fn to_view(&self) -> Self::View {
        BoundedView::new_unchecked(self.index())
    }

    #[inline(always)]
    fn from_view(view: Self::View) -> Self {
        Self::from_index_unchecked(view.get())
    }
}
```

Once `StrideIndex` is implemented:
- `from_index` (fallible) and `from_index_clamped` come for free.
- `DynStrideIndex<Spec = ()>` is implemented automatically via the blanket impl, so `Nibble` can be used inside both `#[derive(StrideIndex)]` and `#[derive(DynStrideIndex)]` containers.

---

## 2. Manual `DynStrideIndex` (Runtime Bounds)

For a leaf type whose domain depends on a runtime `Spec`, implement [`DynStrideIndex`](crate::DynStrideIndex) and reuse [`DynBoundedUsize`](crate::DynBoundedUsize) as your `View` type. Your `Spec` must satisfy `Copy + Debug + PartialEq + Eq + Hash + Send + Sync + 'static`:

```rust
use stride_index::{DynBoundedUsize, DynStrideIndex};

/// A runtime-bounded 0-based tile ID (`0..count`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TileId(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TileSetSpec {
    pub count: u16,
}

impl DynStrideIndex for TileId {
    type Spec = TileSetSpec;
    type View = DynBoundedUsize;

    #[inline(always)]
    fn cardinality(spec: &Self::Spec) -> usize {
        spec.count as usize
    }

    #[inline(always)]
    fn index_with(&self, _spec: &Self::Spec) -> usize {
        self.0 as usize
    }

    #[inline(always)]
    fn from_index_unchecked_with(idx: usize, _spec: &Self::Spec) -> Self {
        Self(idx as u16)
    }

    #[inline(always)]
    fn to_view_with(&self, spec: &Self::Spec) -> Self::View {
        DynBoundedUsize::new_clamped(self.index_with(spec), Self::cardinality(spec))
    }

    #[inline(always)]
    fn from_view_with(view: Self::View, spec: &Self::Spec) -> Self {
        Self::from_index_clamped_with(view.get(), spec)
    }
}
```

`TileId` can now be embedded directly in any `#[derive(DynStrideIndex)]` struct or enum alongside other static or dynamic fields.
