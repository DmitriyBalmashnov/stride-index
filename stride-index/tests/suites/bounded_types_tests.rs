#[cfg(test)]
mod tests {
    use stride_index::helpers::{dynamic_decode_step, static_decode_step};
    use stride_index::primitives::*;
    use stride_index::{DynStrideIndex, StrideCursor, StrideIndex};

    #[test]
    fn test_single_value_bounds() {
        assert_eq!(BoundedI32::<3, 3>::CARDINALITY, 1);
        let val = BoundedI32::<3, 3>::from(3);
        assert_eq!(val.index(), 0);
        assert_eq!(BoundedI32::<3, 3>::from_index(0).get(), 3);
        assert!(BoundedI32::<3, 3>::try_from_index(100).is_err());
        assert_eq!(BoundedI32::<3, 3>::from_index_clamped(100).get(), 3);
    }

    #[test]
    fn test_dyn_bounded_i32() {
        let spec = DynBoundedI32Spec::new(-2, 4);
        assert_eq!(DynBoundedI32::cardinality(&spec), 7);

        let val = DynBoundedI32(-2);
        assert_eq!(val.index_with(&spec), 0);
        assert_eq!(DynBoundedI32::from_index_with(0, &spec).0, -2);
        assert_eq!(DynBoundedI32::from_index_with(6, &spec).0, 4);
        assert!(DynBoundedI32::try_from_index_with(100, &spec).is_err());
        assert_eq!(DynBoundedI32::from_index_clamped_with(100, &spec).0, 4);
    }

    #[test]
    fn test_stride_cursor_set_clamping() {
        let mut static_cursor = BoundedUsize::<5>::new(2);
        assert_eq!(static_cursor.index(), 2);
        assert!(static_cursor.try_set(4).is_ok());
        assert_eq!(static_cursor.index(), 4);
        assert!(static_cursor.try_set(100).is_err());
        static_cursor.set_clamped(100);
        assert_eq!(static_cursor.index(), 4);

        let mut dyn_cursor = DynBoundedUsize::new(1, 3);
        assert!(dyn_cursor.try_set(100).is_err());
        dyn_cursor.set_clamped(100);
        assert_eq!(dyn_cursor.index(), 2);
    }

    #[test]
    fn test_decode_steps_mixed_radix() {
        // Encode a 2D coordinate: x in 0..3, y in 0..4 -> index = x * 4 + y
        // For x=2, y=3: index = 2 * 4 + 3 = 11
        let mut state = 11;
        let y = static_decode_step::<BoundedI32<0, 3>>(&mut state); // CARDINALITY = 4
        let x = static_decode_step::<BoundedI32<0, 2>>(&mut state); // CARDINALITY = 3

        assert_eq!(y.get(), 3);
        assert_eq!(x.get(), 2);
        assert_eq!(state, 0);

        // Dynamic decode test
        let spec_y = DynBoundedI32Spec::new(0, 3);
        let spec_x = DynBoundedI32Spec::new(0, 2);
        let mut dyn_state = 11;
        let dyn_y = dynamic_decode_step::<DynBoundedI32>(&mut dyn_state, &spec_y);
        let dyn_x = dynamic_decode_step::<DynBoundedI32>(&mut dyn_state, &spec_x);

        assert_eq!(dyn_y.0, 3);
        assert_eq!(dyn_x.0, 2);
        assert_eq!(dyn_state, 0);
    }
}
