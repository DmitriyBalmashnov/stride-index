//! Discretized continuous RL state (CartPole position & pole angle) using `binned_f64!`.

use stride_index::{StrideIndex, binned_f64};

// 10 linear bins across [-2.4, 2.4] (cart position)
binned_f64!(CartPos, -2.4, 2.4, 10);
// 12 linear bins across [-0.21, 0.21] rad (~±12° pole angle)
binned_f64!(PoleAngle, -0.21, 0.21, 12);

#[derive(Clone, Copy, Debug, PartialEq, StrideIndex)]
pub struct CartPoleState {
    pub x: CartPos,
    pub theta: PoleAngle,
}

fn main() {
    assert_eq!(CartPoleState::CARDINALITY, 120);

    let state = CartPoleState {
        x: CartPos::from(1.2),
        theta: PoleAngle::from(-0.05),
    };

    let flat_idx = state.index();
    let decoded = CartPoleState::from_index(flat_idx).unwrap();
    assert_eq!(decoded.index(), flat_idx);

    println!(
        "CartPole state {:?} -> flat index {} (of {})",
        state,
        flat_idx,
        CartPoleState::CARDINALITY
    );
}
