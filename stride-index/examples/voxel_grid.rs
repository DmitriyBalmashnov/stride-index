//! 3D Voxel chunk indexing + interior subview traversal using `sweep`, `sweep_range`, and `trailing_range`.

use stride_index::{
    StaticView, StrideIndex, StrideView, SweepExt, TrailingView, ViewOf, primitives::BoundedI32,
};

// 16 x 32 x 16 voxel chunk (8,192 blocks)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, StrideIndex)]
pub struct VoxelCoord {
    pub x: BoundedI32<0, 15>,
    pub y: BoundedI32<0, 31>,
    pub z: BoundedI32<0, 15>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockType {
    Air,
    Stone,
    Dirt,
}

fn main() {
    let mut chunk = [BlockType::Air; VoxelCoord::CARDINALITY];

    let coord = VoxelCoord {
        x: 8.into(),
        y: 16.into(),
        z: 8.into(),
    };

    chunk[coord.index()] = BlockType::Stone;
    assert_eq!(chunk[coord.index()], BlockType::Stone);
    assert_eq!(VoxelCoord::from_index(coord.index()), coord);

    // Walk only the interior x-slice (1..15) in cache order — no `mut view`, no manual `set`:
    let view = ViewOf::<VoxelCoord>::static_head().unwrap();
    let stone_count = view
        .sweep_range(|v| &mut v.x, 1..15)
        .sweep(|v| &mut v.y)
        .flat_map(|v| &chunk[v.trailing_range()])
        .filter(|&&block| block == BlockType::Stone)
        .count();

    assert_eq!(stone_count, 1);
    println!(
        "Chunk cardinality: {}, interior stones found: {}",
        VoxelCoord::CARDINALITY,
        stone_count
    );
}
