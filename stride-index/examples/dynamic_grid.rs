//! Runtime-bounded indexing using `#[derive(DynStrideIndex)]`.

use stride_index::{
    DynStrideIndex,
    primitives::{DynBoundedI32, DynBoundedI32Spec},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, DynStrideIndex)]
struct DynamicGrid {
    pub x: DynBoundedI32,
    pub y: DynBoundedI32,
}

fn main() {
    // `DynamicGridSpec` is generated automatically by `#[derive(DynStrideIndex)]`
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

    println!(
        "DynamicGrid {:?} -> flat index {} (cardinality {})",
        coord,
        flat_idx,
        DynamicGrid::cardinality(&spec)
    );
}
