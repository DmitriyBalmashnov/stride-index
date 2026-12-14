//! 3D Voxel chunk indexing + interior subview traversal using `range()` and `set_unchecked`.

use stride_index::{StrideIndex, StrideView, primitives::BoundedI32};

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
    assert_eq!(VoxelCoord::from_index(coord.index()).unwrap(), coord);

    // Walk only the interior x-slice (1..15) in cache order without hardcoding bounds:
    let mut view = VoxelCoord::from_index(0).unwrap().to_view();
    let mut x_inner = view.x.range();
    x_inner.next();
    x_inner.next_back();

    let mut stone_count = 0usize;
    for x in x_inner {
        view.x.set_unchecked(x);
        for y in view.y.range() {
            view.y.set_unchecked(y);
            for z in view.z.range() {
                view.z.set_unchecked(z);
                if chunk[view.index()] == BlockType::Stone {
                    stone_count += 1;
                }
            }
        }
    }

    assert_eq!(stone_count, 1);
    println!(
        "Chunk cardinality: {}, interior stones found: {}",
        VoxelCoord::CARDINALITY,
        stone_count
    );
}
