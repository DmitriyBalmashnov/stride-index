# `stride-index`

A `#![no_std]`, zero-cost, type-driven multidimensional index-mapping library for Rust.

Formally, `stride-index` solves [mixed-radix indexing](https://en.wikipedia.org/wiki/Mixed_radix) using [Horner's method](https://en.wikipedia.org/wiki/Horner%27s_method) for incremental evaluation.

Informally, `stride-index` keeps track of the indices and multiplication ordering of constructs like:

```rust,ignore
let (max_idx, max_value) = data
    .iter()
    .enumerate()
    .max_by(|(_, a), (_, b)| a.total_cmp(b))
    .unwrap();

// Without stride-index:
let (x, y, z) = some_coord();
let value = data[x * HEIGHT * DEPTH + y * DEPTH + z];
let max_coords = (
    max_idx / (HEIGHT * DEPTH), // x
    (max_idx / DEPTH) % HEIGHT, // y
    max_idx % DEPTH,            // z
);

// With stride-index:
let coord = some_coord();
let value = data[coord.index()];
let max_coords = Coord::from_index(max_idx);
// (or `coord.index_with(&spec)` / `Coord::from_index_with(max_idx, &spec)` when bounds are only known at runtime)
```

---

## When to Use `stride-index`

- **Use `stride-index`** when you store structured coordinates in a **flat 1D buffer** (slice, `Vec`, or stack array) and your space is **multi-dimensional or compositional** — nested structs, discretized continuous floats, runtime-bounded dimensions, or **enums whose variants carry payloads**.
- **Choose `enum-map` / `enum-ordinalize` / `ordinal-map`** if your domain is a single flat enum (unit variants only) or a single primitive range.

---

## Quick Start

### 1. Add `stride-index`

```sh
cargo add stride-index
```

This enables the `derive` feature by default (for `#[derive(StrideIndex)]` and `#[derive(DynStrideIndex)]`). Pass `--features serde` if you want `Serialize`/`Deserialize` on built-in primitives, `FlatCursor`, and derived `*Spec` types:

```sh
cargo add stride-index --features serde
```

### 2. Start with bounded primitives

Every indexed type bottoms out in bounded leaf primitives whose cardinality is known. `stride-index` ships with the common ones out of the box:

**`BoundedI32<MIN, MAX>`** — an inclusive compile-time bounded signed integer (`CARDINALITY = MAX - MIN + 1`):

```rust
use stride_index::{StrideIndex, primitives::BoundedI32};

let delta = BoundedI32::<-1, 1>::from(0);
assert_eq!(BoundedI32::<-1, 1>::CARDINALITY, 3);
assert_eq!(delta.index(), 1); // -1 -> 0, 0 -> 1, 1 -> 2
```

**`BoundedUsize<N>`** — a zero-cost `#[repr(transparent)]` index in `0..N`:

```rust
use stride_index::{StrideIndex, BoundedUsize};

let slot = BoundedUsize::<4>::new(2);
assert_eq!(BoundedUsize::<4>::CARDINALITY, 4);
assert_eq!(slot.index(), 2);
```

**`BinnedF32` / `BinnedF64`** — continuous floats uniformly discretized into compile-time bins via `binned_f32!` / `binned_f64!`:

```rust
use stride_index::{StrideIndex, binned_f32};

binned_f32!(Health, 0.0, 100.0, 5); // 5 equal bins over [0.0, 100.0]
let hp = Health::from(85.0);
assert_eq!(Health::CARDINALITY, 5);
assert_eq!(hp.index(), 4);
```

See the full [Built-In Primitives guide](https://github.com/DmitriyBalmashnov/stride-index/blob/main/stride-index/docs/primitives.md) for runtime-bounded primitives (`DynBoundedI32`, `DynBoundedUsize`) and [how to implement your own custom primitives](https://github.com/DmitriyBalmashnov/stride-index/blob/main/stride-index/docs/custom_primitives.md).

### 3. Compose structs and enums

Derive `StrideIndex` on structs and enums built from those primitives — unit enums, nested structs, and enums with tuple or named payloads all compose automatically:

```rust
use stride_index::{StrideIndex, BoundedUsize, binned_f32, primitives::BoundedI32};

binned_f32!(Health, 0.0, 100.0, 5); // Generates `Health` and `HealthBounds`

#[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)] // Generates `FacingCursor`
pub enum Facing { North, East, South, West }

#[derive(Clone, Copy, Debug, PartialEq, StrideIndex)] // Generates `StateCursor`
pub struct State {
    pub x: BoundedI32<0, 9>,
    pub y: BoundedI32<0, 9>,
    pub facing: Facing,
    pub hp: Health,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)] // Generates `ActionCursor`
pub enum Action {
    Wait,
    Move { dx: BoundedI32<-1, 1>, dy: BoundedI32<-1, 1> },
    Cast(BoundedUsize<4>),
}

assert_eq!(State::CARDINALITY, 10 * 10 * 4 * 5); // 2,000
assert_eq!(Action::CARDINALITY, 1 + 9 + 4);      // 14
```

### 4. Wrap in generic containers & allocate a flat table

`#[derive(StrideIndex)]` also works on generic structs and enums, so you can build reusable wrappers like a `(State, Action)` Q-table key:

```rust
use stride_index::StrideIndex;

#[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)] // Generates `StateActionCursor<S, A>`
pub struct StateAction<S: StrideIndex, A: StrideIndex> {
    pub state: S,
    pub action: A,
}

type QKey = StateAction<State, Action>;
assert_eq!(QKey::CARDINALITY, 28_000);

let mut q_table = vec![0.0_f32; QKey::CARDINALITY];

let state = State { x: 3.into(), y: 7.into(), facing: Facing::North, hp: 85.0.into() };
let target = Action::Cast(BoundedUsize::new(2));
q_table[QKey { state, action: target }.index()] = 1.0;
```

---

## Cursors, Sweeps & Trailing Slices

Once you have a flat buffer, you rarely want to only index single points — you want to fix some axes, iterate over others, or slice a contiguous row for reductions like `argmax`. `stride-index` models this with three composable primitives: **Cursors**, **Sweeps**, and **Trailing Slices**.

### 1. Cursors (`StrideCursor`, `CursorOf<T>`, `StaticCursor`)

Every `StrideIndex` / `DynStrideIndex` type has an associated `Cursor` implementing `StrideCursor`, accessible uniformly as `CursorOf<T>` (for derived types, this is the generated `<Name>Cursor` struct or enum; for leaf primitives, `FlatCursor<T>`).

A cursor is a **`Copy`, self-contained position handle**: it owns both the current position and its `Spec`, so you can read and mutate in either **index-space** (`index`, `set`, `range`) or **domain-space** (`item`, `set_item`) without re-threading `&spec`:

```rust
use stride_index::{CursorOf, StaticCursor, StrideCursor};

// Construct from a value, or start at index 0 with `static_head()` (or `head(spec)` for dynamic types):
let mut cursor: StateCursor = CursorOf::<State>::from_static(&state);
assert_eq!(cursor.x.range(), 0..10);

// Mutate individual fields by flat index (`set`) or directly by domain value (`set_item`):
cursor.x.set(5);
cursor.facing.set_item(&Facing::East);

assert_eq!(cursor.x.item(), BoundedI32::from(5));
assert_eq!(cursor.facing.item(), Facing::East);
assert_eq!(cursor.index(), cursor.item().index());
```

For runtime-bounded (`DynStrideIndex`) types, cursors carry the `Spec` inside each field so `cursor.item()` and `cursor.set_item(&val)` work identically without passing `&spec` again.

### 2. Chained Axis Sweeps (`sweep`, `sweep_range`, `sweep_items`, `SweepExt`)

Instead of writing nested `for` loops and manually mutating a cursor, call `sweep`, `sweep_range`, or `sweep_items` on a cursor — and chain them across multiple axes via `SweepExt`. Every unswept field stays fixed at its current value:

- **`.sweep(|c| &mut c.axis)`** — visits every valid index `0..axis.size()` along that axis.
- **`.sweep_range(|c| &mut c.axis, 2..6)`** — visits a subrange of flat indices along that axis.
- **`.sweep_items(|c| &mut c.axis, lo..=hi)`** — visits an inclusive range of domain values along that axis (converted via `axis`'s own spec).

```rust
use stride_index::{CursorOf, StaticCursor, StrideCursor, StrideIndex, SweepExt, primitives::BoundedI32};

#[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)]
struct VoxelCoord {
    x: BoundedI32<0, 7>,
    y: BoundedI32<0, 7>,
    z: BoundedI32<0, 7>,
}

let chunk = [1u32; VoxelCoord::CARDINALITY];
let mut cursor = CursorOf::<VoxelCoord>::static_head().unwrap();
cursor.z.set(3); // fix z = 3

// Sweep x in [1..=4] (domain values) and y across 2..6 (indices) at z = 3:
let slice_sum: u32 = cursor
    .sweep_items(|c| &mut c.x, BoundedI32::new(1)..=BoundedI32::new(4))
    .sweep_range(|c| &mut c.y, 2..6)
    .map(|c| chunk[c.index()])
    .sum();

assert_eq!(slice_sum, 4 * 4);
```

Sweeps nest in the order you chain them: the first call is the outermost loop and the last call is the innermost loop. For sequential memory access, sweep outer struct fields first and inner fields last.

### 3. Contiguous Trailing Slices (`TrailingCursor::trailing_range`)

`stride-index` lays out struct fields in **row-major order**: the **last field** in declaration order has stride `1`, meaning all of its values occupy a single contiguous slice of the flat buffer.

Every non-empty derived struct cursor implements `TrailingCursor`, whose **`trailing_range()`** method returns that contiguous `Range<usize>` in O(1) — regardless of what the trailing field is currently set to:

```rust
use stride_index::{CursorOf, StaticCursor, StrideCursor, StrideIndex, TrailingCursor};

// Position a QKey cursor at `state` and slice all 14 contiguous action Q-values directly:
let mut cursor = CursorOf::<QKey>::static_head().unwrap();
cursor.state.set_item(&state);

let best_action = q_table[cursor.trailing_range()]
    .iter()
    .enumerate()
    .max_by(|(_, q1), (_, q2)| q1.total_cmp(q2))
    .map(|(a, _)| Action::from_index(a))
    .unwrap();

assert_eq!(best_action, target);
```

### 4. Putting Sweeps + Trailing Together

The idiomatic hot-loop pattern is to **sweep outer axes** with `SweepExt` and **slice the innermost axis** directly with `trailing_slices(&data)` (or `trailing_ranges()` for mutable loops):

```rust
let cursor = CursorOf::<VoxelCoord>::static_head().unwrap();

// Sum the interior 4×4×8 sub-volume without per-z index arithmetic:
let interior_sum: u32 = cursor
    .sweep_range(|c| &mut c.x, 2..6)
    .sweep_range(|c| &mut c.y, 2..6)
    .trailing_slices(&chunk)
    .flatten()
    .sum();

assert_eq!(interior_sum, 4 * 4 * 8);
```

See [`examples/racetrack_argmax.rs`](https://github.com/DmitriyBalmashnov/stride-index/blob/main/stride-index/examples/racetrack_argmax.rs) for a full tabular-RL example combining multi-axis sweeps over `(x, y, vx, vy)` with `trailing_range()` argmax over actions.

---

## API Conventions

`stride-index` follows three consistent conventions across traits, cursors, and built-in primitives:

- **Bounds triad (`foo` / `try_foo` / `foo_clamped`)**:
  - Direct constructors and setters (`new`, `set`, `set_item`, `from_index`, `from_index_with`) are **infallible** and validate bounds via `debug_assert!` (catching mistakes in debug/test builds with zero branch overhead in release hot loops).
  - **`try_*`** variants (`try_new`, `try_set`, `try_from_index`, `try_from_index_with`) return `Result<_, IndexOutOfBoundsError>` for untrusted or external input.
  - **`*_clamped`** variants (`new_clamped`, `set_clamped`, `from_index_clamped`, `from_index_with_clamped`) saturate into the valid range.
- **Self-contained cursors**: Every `StrideCursor` (generated `*Cursor` or `FlatCursor<T>`, accessed uniformly via `CursorOf<T>`) owns its `Spec` and supports both index-space (`index`, `set`, `range`, `sweep_range`, `trailing_range`) and domain-space (`item`, `set_item`, `sweep`, `sweep_items`) operations without re-threading `&spec`.
- **Explicit `.get()` (no `Deref`)**: Bounded primitives (`BoundedI32`, `BoundedUsize`, `DynBoundedI32`, `DynBoundedUsize`, `BinnedF32`/`BinnedF64`) and `FlatCursor` expose their underlying value via `.get()` rather than `Deref`, keeping domain values distinct from flat `0..CARDINALITY` indices.

---

## Generated Identifiers

> **Namespace note:** The derive and helper macros emit companion types into the **same module** and with the **same visibility** as the annotated type `Foo`:
> - `#[derive(StrideIndex)]` generates **`FooCursor`**.
> - `#[derive(DynStrideIndex)]` generates **`FooCursor`**, **`FooSpec`**, and — for enums — **`Foo<Variant>Spec`** for each non-unit variant (referenced as `<variant>_spec` fields on `FooSpec`).
> - `binned_f32!(Name, ...)` / `binned_f64!(Name, ...)` generate **`Name`** and **`NameBounds`**.

---

## Guides & Examples

API documentation and module guides are published on [docs.rs/stride-index](https://docs.rs/stride-index) (source in [`docs/`](https://github.com/DmitriyBalmashnov/stride-index/tree/main/stride-index/docs)):

- **Static indexing, cursors, row-major layout & slicing**: [`stride` on docs.rs](https://docs.rs/stride-index/latest/stride_index/stride/index.html) / [`docs/stride.md`](https://github.com/DmitriyBalmashnov/stride-index/blob/main/stride-index/docs/stride.md)
- **Runtime-bounded indexing & blanket impl**: [`dynstride` on docs.rs](https://docs.rs/stride-index/latest/stride_index/dynstride/index.html) / [`docs/dynstride.md`](https://github.com/DmitriyBalmashnov/stride-index/blob/main/stride-index/docs/dynstride.md)
- **Built-in primitives**: [`primitives` on docs.rs](https://docs.rs/stride-index/latest/stride_index/primitives/index.html) / [`docs/primitives.md`](https://github.com/DmitriyBalmashnov/stride-index/blob/main/stride-index/docs/primitives.md)
- **Implementing custom primitives**: [`custom_primitives` on docs.rs](https://docs.rs/stride-index/latest/stride_index/primitives/custom_primitives/index.html) / [`docs/custom_primitives.md`](https://github.com/DmitriyBalmashnov/stride-index/blob/main/stride-index/docs/custom_primitives.md)

Runnable examples (`cargo run --example <name>`):
- [`state_action`](https://github.com/DmitriyBalmashnov/stride-index/blob/main/stride-index/examples/state_action.rs) — generic `StateAction<S, A>` + nested `State` + payload `Action` enum
- [`voxel_grid`](https://github.com/DmitriyBalmashnov/stride-index/blob/main/stride-index/examples/voxel_grid.rs) — 3D voxel chunk + interior slice traversal via `sweep_range()` and `trailing_slices()`
- [`cartpole`](https://github.com/DmitriyBalmashnov/stride-index/blob/main/stride-index/examples/cartpole.rs) — discretized continuous RL state with `binned_f64!`
- [`dynamic_grid`](https://github.com/DmitriyBalmashnov/stride-index/blob/main/stride-index/examples/dynamic_grid.rs) — runtime-sized bounds with `DynStrideIndex`
- [`racetrack_argmax`](https://github.com/DmitriyBalmashnov/stride-index/blob/main/stride-index/examples/racetrack_argmax.rs) — tabular Q-table per-position argmax over velocity & action axes using `sweep()` and `trailing_range()`

---

## Features & Portability

- **`#![no_std]`**: Enabled unconditionally with zero heap allocations.
- **`derive`** *(default)*: Re-exports `#[derive(StrideIndex)]` and `#[derive(DynStrideIndex)]` from `stride-index-derive`.
- **`serde`** *(optional)*: Enables `no_std`-compatible `Serialize`/`Deserialize` on built-in primitives, `FlatCursor`, and `*Spec` types generated by `#[derive(DynStrideIndex)]`.
- **32-bit / `wasm32` safety helpers**: Use `assert_fits_u32::<T>()`, `fits_u32::<T>()`, and `dyn_fits_u32::<T>(&spec)` on 64-bit dev machines to guarantee a state space won't overflow `usize` on 32-bit targets.

---

## License

Licensed under either of [MIT](https://github.com/DmitriyBalmashnov/stride-index/blob/main/LICENSE-MIT) or [Apache-2.0](https://github.com/DmitriyBalmashnov/stride-index/blob/main/LICENSE-APACHE), at your option.
