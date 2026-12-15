//! Stress-test: 4D dynamic Racetrack state `(x, y, vx, vy)` x static 2D `Action` Q-table,
//! computing:
//! 1. By-position, per-velocity argmax over actions (`(x, y) -> (vx, vy) -> best Action`)
//! 2. Fixed-velocity 2D policy/value heatmap (`(vx, vy) = (1, 0) -> (x, y) -> best Action`)

use core::marker::PhantomData;
use stride_index::{
    DynStrideIndex, StrideIndex, StrideView, SweepExt, TrailingView, ViewOf,
    primitives::{DynBoundedI32, DynBoundedI32Spec},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)]
enum Accel {
    Dec,
    None,
    Acc,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, StrideIndex)]
struct Action {
    ax: Accel,
    ay: Accel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, DynStrideIndex)]
struct CarState {
    x: DynBoundedI32,
    y: DynBoundedI32,
    vx: DynBoundedI32,
    vy: DynBoundedI32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, DynStrideIndex)]
struct StateAction<S: DynStrideIndex, A: DynStrideIndex> {
    state: S,
    action: A,
}

fn main() {
    let state_spec = CarStateSpec {
        x: DynBoundedI32Spec::new(0, 3),   // width = 4
        y: DynBoundedI32Spec::new(0, 2),   // height = 3
        vx: DynBoundedI32Spec::new(-1, 1), // 3 velocities
        vy: DynBoundedI32Spec::new(-1, 1), // 3 velocities
    };
    let spec = StateActionSpec::<CarState, Action> {
        state: state_spec,
        action: (),
        _marker: PhantomData,
    };

    let total = StateAction::<CarState, Action>::cardinality(&spec);
    assert_eq!(total, 4 * 3 * 3 * 3 * 9); // 972

    // Populate a synthetic Q-table where every (x, y, vx, vy) has a unique known best action.
    let mut q_table = vec![-1.0_f32; total];
    let root = ViewOf::<StateAction<CarState, Action>>::head(spec).unwrap();

    for mut v in root
        .sweep(|v| &mut v.state.x)
        .sweep(|v| &mut v.state.y)
        .sweep(|v| &mut v.state.vx)
        .sweep(|v| &mut v.state.vy)
    {
        let target_action_idx = (v.state.index()) % Action::CARDINALITY;
        v.action.set(target_action_idx);
        q_table[v.index()] = 10.0 + v.state.index() as f32;
    }

    // -----------------------------------------------------------------------
    // 1. By position (x, y), per velocity (vx, vy): argmax over Action
    // -----------------------------------------------------------------------
    let mut checked = 0usize;
    for pos_view in root.sweep(|v| &mut v.state.x).sweep(|v| &mut v.state.y) {
        let (x, y) = (pos_view.state.x.item().0, pos_view.state.y.item().0);

        for vel_view in pos_view
            .sweep(|v| &mut v.state.vx)
            .sweep(|v| &mut v.state.vy)
        {
            let (vx, vy) = (vel_view.state.vx.item().0, vel_view.state.vy.item().0);

            let (best_action, best_q) = q_table[vel_view.trailing_range()]
                .iter()
                .enumerate()
                .max_by(|(_, a), (_, b)| a.total_cmp(b))
                .map(|(a_idx, &q)| (Action::from_index(a_idx), q))
                .unwrap();

            let expected = Action::from_index(vel_view.state.index() % Action::CARDINALITY);
            assert_eq!(best_action, expected, "mismatch at ({x},{y}) vel ({vx},{vy})");
            assert_eq!(best_q, 10.0 + vel_view.state.index() as f32);
            checked += 1;
        }
    }
    assert_eq!(checked, 4 * 3 * 3 * 3);

    // -----------------------------------------------------------------------
    // 2. Fixed velocity (vx = 1, vy = 0): 2D policy & value heatmap over (x, y)
    // -----------------------------------------------------------------------
    let mut fixed_vel = root;
    fixed_vel.state.vx.set_item(&DynBoundedI32(1));
    fixed_vel.state.vy.set_item(&DynBoundedI32(0));

    let heatmap: Vec<(i32, i32, Action, f32)> = fixed_vel
        .sweep(|v| &mut v.state.x)
        .sweep(|v| &mut v.state.y)
        .map(|v| {
            let (best_idx, &best_q) = q_table[v.trailing_range()]
                .iter()
                .enumerate()
                .max_by(|(_, a), (_, b)| a.total_cmp(b))
                .unwrap();
            (
                v.state.x.item().0,
                v.state.y.item().0,
                Action::from_index(best_idx),
                best_q,
            )
        })
        .collect();

    assert_eq!(heatmap.len(), 4 * 3);
    println!("Verified {} (pos, vel) argmax entries.", checked);
    println!("Sample heatmap at vel=(1, 0): {:?}", &heatmap[..3]);
}
