use super::*;

fn check(inputs: &[Option<f64>], expected: Result<Option<u64>, ()>) {
    for reverse in [false, true] {
        for split in 0..=inputs.len() {
            let mut sum = Binary64Sum::default();
            let mut present = 0;
            for i in 0..=inputs.len() {
                if i == split {
                    // Simulate restoring numeric state through little-endian bytes.
                    let saved = sum.checkpoint();
                    sum = Binary64Sum::default();
                    sum.restore(present, saved.as_flattened()).unwrap();
                }
                if i < inputs.len()
                    && let Some(value) = inputs[if reverse { inputs.len() - 1 - i } else { i }]
                {
                    sum.add(Float64::try_new(value).unwrap());
                    present += 1;
                }
            }
            let result = sum
                .finish(1)
                .map(|x| (present != 0).then(|| x.get().to_bits()))
                .map_err(|_| ());
            assert_eq!(result, expected);
        }
    }
}

#[test]
fn verify_float_sum() {
    let tiny = f64::from_bits(1);
    let max = f64::MAX;
    let half = 2_f64.powi(-53);
    check(&[None], Ok(None));
    check(&[Some(-0.0)], Ok(Some(0)));
    check(
        &[Some(1e16), None, Some(1.0), Some(-1e16)],
        Ok(Some(1.0_f64.to_bits())),
    );
    check(&[Some(max), Some(max), Some(-max)], Ok(Some(max.to_bits())));
    check(
        &[Some(max), Some(-max), Some(-tiny)],
        Ok(Some((-tiny).to_bits())),
    );
    check(&[Some(1.0), Some(half)], Ok(Some(1.0_f64.to_bits())));
    check(
        &[Some(1.0), Some(half), Some(tiny)],
        Ok(Some(1.0_f64.to_bits() + 1)),
    );
    check(
        &[Some(f64::from_bits(1.0_f64.to_bits() + 1)), Some(half)],
        Ok(Some(1.0_f64.to_bits() + 2)),
    );
    check(
        &[Some(f64::MIN_POSITIVE), Some(-tiny)],
        Ok(Some(f64::MIN_POSITIVE.to_bits() - 1)),
    );
    check(&[Some(max), Some(tiny)], Ok(Some(max.to_bits())));
    check(&[Some(max), Some(2_f64.powi(970))], Err(()));
    check(&[Some(-max), Some(-max)], Err(()));
    let mut sum = Binary64Sum::default();
    for _ in 0..500_000 {
        sum.add(Float64::try_new(max).unwrap());
    }
    for _ in 0..500_000 {
        sum.add(Float64::try_new(-max).unwrap());
    }
    assert_eq!(sum.finish(1).unwrap(), Float64::default());
}

#[test]
fn checkpoint_refuses_an_impossible_sum_for_its_count() {
    let mut sum = Binary64Sum::default();
    for value in [f64::MAX, -f64::MAX] {
        let mut source = Binary64Sum::default();
        source.add(Float64::try_new(value).unwrap());
        source.add(Float64::try_new(value).unwrap());
        let saved = source.checkpoint();
        assert!(matches!(
            sum.restore(1, saved.as_flattened()),
            Err(Error::Corrupt)
        ));
        assert!(matches!(
            sum.restore(2, &saved.as_flattened()[1..]),
            Err(Error::Corrupt)
        ));
        sum.restore(2, saved.as_flattened()).unwrap();
        assert!(matches!(sum.finish(1), Err(Error::ArithmeticOverflow)));
    }
}

#[test]
fn averages_round_the_exact_quotient_once() {
    let tiny = f64::from_bits(1);
    let next = f64::from_bits(1.0_f64.to_bits() + 1);
    for (inputs, expected) in [
        (vec![f64::MAX, f64::MAX], f64::MAX),
        (vec![-tiny, 0.0], 0.0),
        (vec![tiny, tiny, 0.0], tiny),
        (vec![tiny, 2.0 * tiny], 2.0 * tiny),
        (vec![1.0, next], 1.0),
        // One fractional subnormal unit in the quotient breaks a normal midpoint tie.
        (vec![2.0, next * 2.0, tiny, 0.0], next),
    ] {
        let mut total = Binary64Sum::default();
        for value in &inputs {
            total.add(Float64::try_new(*value).unwrap());
        }
        assert_eq!(
            total.finish(inputs.len() as u64).unwrap().get().to_bits(),
            expected.to_bits()
        );
    }
}

#[test]
fn binary32_uses_its_own_units_and_rounds_directly() {
    let next = f32::from_bits(1_f32.to_bits() + 1);
    let tiny = f32::from_bits(1);
    for (values, divisor, expected) in [
        (vec![1.0, 2_f32.powi(-24), tiny], 1, next),
        (vec![2.0, 2.0 * next, tiny, 0.0], 4, next),
        (vec![f32::MAX, tiny, -f32::MAX], 1, tiny),
        (vec![f32::MAX, f32::MAX], 2, f32::MAX),
        (vec![-tiny, 0.0], 2, 0.0),
    ] {
        let mut sum = Binary32Sum::default();
        for value in &values {
            sum.add(Float32::try_new(*value).unwrap());
        }
        let saved = sum.checkpoint();
        let mut restored = Binary32Sum::default();
        restored
            .restore(values.len() as u64, saved.as_flattened())
            .unwrap();
        assert_eq!(
            restored.finish(divisor).unwrap().get().to_bits(),
            expected.to_bits()
        );
    }
    let mut sum = Binary32Sum::default();
    for _ in 0..2 {
        sum.add(Float32::try_new(f32::MAX).unwrap());
    }
    assert!(matches!(sum.finish(1), Err(Error::ArithmeticOverflow)));
    assert!(matches!(
        Binary32Sum::default().restore(1, sum.checkpoint().as_flattened()),
        Err(Error::Corrupt)
    ));
}
