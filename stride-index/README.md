# `stride-index`

A compile-time safe, zero-cost, type-driven multidimensional index-mapping library for Rust.

`stride-index` provides compile-time and runtime utilities to seamlessly flatten complex, nested multi-dimensional coordinates directly into a single, contiguous 1D memory offset.

Formally the problem that `stride-index` solves is [Mixed-Radix indexing](https://en.wikipedia.org/wiki/Mixed_radix) using [Horner's method](https://en.wikipedia.org/wiki/Horner%27s_method) for incremental evaluation.


---

## The Core Use Case

In games (voxel grids), graphics (texture framebuffers), and machine learning (state-action tables in reinforcement learning), data is logically represented as multi-dimensional coordinates. However, to maximize cache locality, minimize memory fragmentation, or execute computations on a GPU, this data must be stored in a **flat, contiguous 1D buffer** (such as a standard slice, `Vec`, or stack array).

Calculating these flat offsets manually (e.g., `idx = y * width * depth + z * width + x`) introduces significant developmental challenges:
1.  **High Error Rate:** It is notoriously easy to introduce off-by-one errors or mix up dimension stride multipliers, leading to silent memory-corruption bugs or logical indexing drift.
2.  **Rigidity:** Adding a new dimension or changing a boundary requires manually rewriting and verifying every indexing calculation across your entire codebase.
3.  **Encapsulation Loss:** It forces high-level game or simulation loops to deal directly with raw, low-level memory stride arithmetic.

`stride-index` solves this by automating multidimensional stride arithmetic, giving you compile-time/runtime validated bidirectional index-mapping under a clean, type-driven API.

---

## `stride-index` vs. Alternatives

When looking to map custom Rust types to flat array offsets, there are several standard libraries available. Understanding their design trade-offs helps you choose the correct tool for your project:

## `stride-index` vs. Alternatives

If you need to map Rust types to flat array indices, here is how to choose the right crate for your exact use case:

### Choose `ordinal-map` if:
*   Your indices map over the full range of standard Rust primitive types (e.g., `u8` mapping `0..255`, `i8` mapping `-128..127`).
*   Your structs are completely flat (no nested structures or multi-dimensional strides).

### Choose `enum-ordinalize` if:
*   Your indices map over a standard, flat enum type.
*   Your enums are strictly composed of **unit variants only** (no nested payloads or fields inside the variants).

### Choose `stride-index` if:
*   Your coordinate space is **multi-dimensional and compositional** (e.g., a 3D coordinate struct, or a nested state-action enum containing multiple variables).
*   Your structs or enums contain **nested structures or payload-carrying variants** (e.g., `enum Action { Move(BoundedI32), Rotate(BoundedI32) }`).
*   You need the compiler to automatically calculate and fold the combined multidimensional strides into a single, optimized 1D memory offset.

### 1. `enum-map` / `ordinal-map` / `enum-ordinalize`
*   **The Paradigm:** These libraries map standard, flat, sequential Rust types—primarily **unit enums**—to a single sequential integer index from `0..N`.
*   **When to choose them:** Choose these crates if your coordinate space is represented by a **single, flat, discrete domain** (such as an enum representing a list of error categories or a collection of simple status keys).
*   **Why they fail on multi-dimensional structures:** They cannot handle **nested, heterogeneous, or multi-dimensional coordinate spaces**. If you have a struct with multiple fields, or an enum where variants carry nested payloads (e.g., `enum Action { Move(BoundedI32), Rotate(BoundedI32) }`), these libraries cannot cleanly calculate or fold their multi-dimensional stride offsets together.

### 2. `stride-index`
*   **The Paradigm:** Specifically designed for **nested, composite, and multi-dimensional coordinate spaces**. It uses Horner's method to automatically calculate and fold the strides of highly nested, heterogeneous types (structs, tuple structs, and enums with payloads).
*   **When to choose it:** Choose `stride-index` if your coordinate space is composed of multiple factors (such as a 3D grid with `x`, `y`, `z` fields, or a discretized ML state with continuous floats and bounded integers) and you need to map their combined, multi-dimensional state space to a single contiguous 1D buffer.

---

## Main Traits & Implementation Targets

Depending on your hardware constraints and configuration pipeline, you can target two different traits:

### 1. `StrideIndex`
Target this trait when your coordinate dimensions (cardinality) are fully known at compile-time. This is the standard, static path.

```rust
pub trait StrideIndex {
    const CARDINALITY: usize;

    fn index(&self) -> usize;
    fn from_index(index: usize) -> Self;
}
```

### 2. `DynStrideIndex`
Target this trait when your coordinate bounds are dynamic and only known at runtime (e.g., loaded from a configuration file or passed via a Python FFI/PyO3 binding).

```rust
pub trait DynStrideIndex {
    type Spec;
    fn cardinality(spec: &Self::Spec) -> usize;
    fn index(&self, spec: &Self::Spec) -> usize;
    fn from_index(idx: usize, spec: &Self::Spec) -> Self;
}
```

note: There is a blanket implementation generalizing `StrideIndex` to `DynStrideIndex<Spec=()>`. As such down-stream container implementations can target `DynStrideIndex` to support both.

---

## Primitives Available

The crate provides several ready-to-use primitive wrappers that implement the indexing traits:

*   `BoundedI32<MIN, MAX>`: A compile-time bounded integer. Clamps on conversion.
*   `BinnedF64<B: FloatBounds, BINS>`: A linearly-binned float with compile-time bounds. Uses binary search for numerical stability at boundaries.
*   `DynBoundedI32` & `DynBoundedI32Spec`: A runtime-bounded integer configured dynamically via its companion specification struct.

---

## Examples

### 1. 3D Voxel Grid (Graphics & Games)

In voxel engines, coordinates are traditionally flattened manually. Using `stride-index`, you can declare your coordinate space as a type and allocate contiguous, multi-dimensional chunk data entirely on the stack with zero runtime bounds-checking overhead:

```rust
use stride_index::{StrideIndex, BoundedI32};

// Define a 3D coordinate representing a 16x256x16 voxel chunk
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, StrideIndex)]
pub struct VoxelCoord {
    pub x: BoundedI32<0, 15>,   // Width (16 blocks)
    pub y: BoundedI32<0, 255>,  // Height (256 blocks)
    pub z: BoundedI32<0, 15>,   // Depth (16 blocks)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockType {
    Air,
    Stone,
    Dirt,
}

fn main() {
    // Allocate the entire chunk contiguous memory directly on the stack!
    // VoxelCoord::CARDINALITY evaluates to exactly 65,536 (16 * 256 * 16) at compile time.
    let mut chunk_data = [BlockType::Air; VoxelCoord::CARDINALITY];

    let coord = VoxelCoord {
        x: 8.into(),
        y: 128.into(),
        z: 8.into(),
    };

    // Safely write to the chunk using type-safe indexing
    let flat_idx = coord.index();
    chunk_data[flat_idx] = BlockType::Stone;

    // Retrieve the block with zero manual index math or allocation overhead
    assert_eq!(chunk_data[coord.index()], BlockType::Stone);
}
```

### 2. Reinforcement Learning (Discretized Continuous State)

For continuous systems (like CartPole or robotics control), continuous variables can be safely binned into discrete compile-time intervals:

```rust
use stride_index::{binned_f64, StrideIndex, BoundedI32};

// Declare a binned float representation with compile-time f64 bounds
binned_f64!(CartPolePos, -2.4, 2.4, 10);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, StrideIndex)]
pub struct CartPoleState {
    pub x: CartPolePos,
    pub step: BoundedI32<0, 4>,
}

fn main() {
    let state = CartPoleState {
        x: CartPolePos::from(1.2),
        step: 2.into(),
    };

    // Calculate flat index offset
    let flat_idx = state.index();
    
    // Decode index back to type-safe representation
    let decoded_state = CartPoleState::from_index(flat_idx);
    assert_eq!(state, decoded_state);
}
```

### 3. Dynamic (Runtime-Sized) Indexing

If coordinate sizes and bounds are only known at runtime (e.g., parsed from a configuration file), use the dynamic mapping pipeline:

```rust
use stride_index::{DynStrideIndex, DynBoundedI32, DynBoundedI32Spec};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, DynStrideIndex)]
struct DynamicGrid {
    pub x: DynBoundedI32,
    pub y: DynBoundedI32,
}

fn main() {
    // Generate the specification dynamically (DynamicGridSpec is generated automatically)
    let spec = DynamicGridSpec {
        x: DynBoundedI32Spec { min: -5, max: 5 },
        y: DynBoundedI32Spec { min: 0, max: 10 },
    };

    let coordinate = DynamicGrid {
        x: DynBoundedI32(2),
        y: DynBoundedI32(5),
    };

    let flat_idx = coordinate.index(&spec);
    let decoded = DynamicGrid::from_index(flat_idx, &spec);
    assert_eq!(coordinate, decoded);
}
```

---

## Memory Layout & Cache Locality

`stride-index` generates a **Row-Major (C-contiguous)** logical memory layout. The **last defined field** in your struct is the fastest-varying dimension (stride of 1), while the **first defined field** is the slowest-varying dimension.

### Optimization Best Practice
To maximize CPU cache-line efficiency (L1/L2 cache hits) during nested iterations, always structure your innermost loops to iterate over the **last defined field** of your coordinate struct:

```rust
// Optimal: Innermost loop matches the fastest-varying (last) field
for x in 0..16 {
    for y in 0..256 {
        for z in 0..16 {
            let coord = VoxelCoord { x: x.into(), y: y.into(), z: z.into() };
            let voxel = chunk[coord.index()]; // Sequential, cache-friendly memory access!
        }
    }
}
```

---

## Roadmap & Planned Extensions

*   **`index_checked` / `index_unchecked` / `from_index_unchecked`:** Safely validate coordinates on raw inputs, or bypass bounds checking completely inside performance-critical inner loops.
*   **`StrideSlice<'a, T>` / `StrideSliceMut<'a, T>`:** A non-contiguous, strided slice abstraction. This will allow developers to extract zero-copy, multi-dimensional sub-slices (like a single 1D vertical column out of a 3D voxel chunk) and iterate over them natively.

---

## License

This project is licensed under either the [MIT License](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE), at your option.
```
