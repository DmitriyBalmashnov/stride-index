//! 3D Voxel chunk indexing + interior slice traversal using `sweep`, `sweep_range`, and `trailing_slices`.

use stride_index::{
    CursorOf, StaticCursor, StrideCursor, StrideIndex, SweepExt, primitives::BoundedI32,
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

    // Walk only the interior x-slice (1..15) in cache order — no `mut cursor`, no manual `set`:
    let cursor = CursorOf::<VoxelCoord>::static_head().unwrap();
    let stone_count = cursor
        .sweep_range(|c| &mut c.x, 1..15)
        .sweep(|c| &mut c.y)
        .trailing_slices(&chunk)
        .flatten()
        .filter(|&&block| block == BlockType::Stone)
        .count();

    assert_eq!(stone_count, 1);
    println!(
        "Chunk cardinality: {}, interior stones found: {}",
        VoxelCoord::CARDINALITY,
        stone_count
    );
}
