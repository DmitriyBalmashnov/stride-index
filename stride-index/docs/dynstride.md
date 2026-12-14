# Runtime-Bounded Indexing (`DynStrideIndex`)

Use [`DynStrideIndex`] when dimension bounds are only known at runtime (e.g. loaded from config files, level data, or FFI).

## Blanket Implementation

Every static `T:` [`StrideIndex`] automatically implements `DynStrideIndex<Spec = ()>`. This means:
- Generic containers only need to target [`DynStrideIndex`] to support both static and dynamic spaces.
- Static and dynamic fields can be mixed freely inside `#[derive(DynStrideIndex)]` structs and enums.

## Generated Identifiers

For an annotated type `Foo`, `#[derive(DynStrideIndex)]` emits companion types into the **same module** with the **same visibility**:
- **`FooView`**: implements [`StrideView`].
- **`FooSpec`**: holds the runtime bounds for each field.
- **`Foo<Variant>Spec`** *(enums only)*: generated for each non-unit variant and referenced as `<variant>_spec` fields on `FooSpec`.

Make sure those names don't collide with existing items in the same scope.

## Example

```rust
use stride_index::{
    DynStrideIndex,
    primitives::{DynBoundedI32, DynBoundedI32Spec},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, DynStrideIndex)]
struct DynamicGrid {
    pub x: DynBoundedI32,
    pub y: DynBoundedI32,
}

let spec = DynamicGridSpec {
    x: DynBoundedI32Spec::new(-5, 5),
    y: DynBoundedI32Spec::new(0, 10),
};

let coord = DynamicGrid {
    x: DynBoundedI32(2),
    y: DynBoundedI32(5),
};

let flat_idx = coord.index_with(&spec);
let decoded = DynamicGrid::from_index_with(flat_idx, &spec).unwrap();
assert_eq!(coord, decoded);
```
