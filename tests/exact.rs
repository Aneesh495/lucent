use lucent::exact::{decimal, power, ratio};
use lucent::interval::Issue;

#[test]
fn decimal_provenance_is_exact() {
    assert_eq!(decimal("1.250e-2").unwrap().to_string(), "1/80");
    assert_eq!(decimal(".0002").unwrap().to_string(), "1/5000");
    assert_eq!(
        decimal("1e100").unwrap().to_string(),
        format!("1{}", "0".repeat(100))
    );
    assert_eq!(
        power(&ratio("2/3").unwrap(), -4).unwrap().to_string(),
        "81/16"
    );
    assert_eq!(decimal("1e1000000"), Err(Issue::Budget));
    assert!(ratio("0/0").is_err());
}

#[test]
fn finite_sample_error_envelope_has_sharp_vertex_witness() {
    use lucent::exact::{Rational, sample_error_envelope};
    use num_traits::{One, Signed, Zero};
    let mut cases = 0;
    for n in 1..=6 {
        let nodes: Vec<_> = (0..n).map(|i| decimal(&i.to_string()).unwrap()).collect();
        let point = decimal(&n.to_string()).unwrap();
        let radius = Rational::one();
        let envelope = sample_error_envelope(&nodes, &point, &radius).unwrap();
        let mut actual = Rational::zero();
        for mask in 0..(1usize << n) {
            let mut sum = Rational::zero();
            for (i, weight) in envelope.weights.iter().enumerate() {
                sum += if mask & (1 << i) == 0 {
                    -weight
                } else {
                    weight.clone()
                };
            }
            actual = actual.max(sum.abs());
            cases += 1;
        }
        assert_eq!(envelope.all_samples, actual);
        assert_eq!(actual, decimal(&((1usize << n) - 1).to_string()).unwrap());
        let achieved: Rational = envelope
            .weights
            .iter()
            .zip(&envelope.extremizer)
            .map(|(w, e)| w * e)
            .sum();
        assert_eq!(achieved, actual);
        if n == 6 {
            assert_eq!(envelope.one_sample, decimal("20").unwrap());
        }
    }
    assert_eq!(cases, 126);
    let nodes = [decimal("0").unwrap(), decimal("2").unwrap()];
    let radius = ratio("1/3").unwrap();
    let interior = sample_error_envelope(&nodes, &decimal("1").unwrap(), &radius).unwrap();
    assert_eq!(interior.all_samples, radius);
    assert_eq!(interior.one_sample, ratio("1/6").unwrap());
    assert!(sample_error_envelope(&[], &nodes[0], &radius).is_err());
    assert!(
        sample_error_envelope(&[nodes[0].clone(), nodes[0].clone()], &nodes[0], &radius).is_err()
    );
}

#[test]
fn radial_convolution_matches_literal_finite_subset_overlap() {
    use lucent::exact::{Rational, radial_subset_convolution};
    use num_bigint::BigInt;
    use num_traits::{One, Zero};

    let mut checks = 0;
    for n in 0usize..=8 {
        let population = 1usize << n;
        let a: Vec<_> = (0..=n)
            .map(|k| Rational::new(BigInt::from(k as i64 - 2), BigInt::from(3)))
            .collect();
        let b: Vec<_> = (0..=n)
            .map(|k| Rational::from_integer(BigInt::from(if k % 2 == 0 { 1 } else { -1 })))
            .collect();
        let actual = radial_subset_convolution(&a, &b).unwrap();
        assert_eq!(actual, radial_subset_convolution(&b, &a).unwrap());
        for (x, value) in actual.iter().enumerate() {
            let fixed = (1usize << x) - 1;
            let literal = (0..population).fold(Rational::zero(), |sum, mask| {
                sum + &a[mask.count_ones() as usize] * &b[(mask ^ fixed).count_ones() as usize]
            });
            assert_eq!(value, &literal);
            checks += 1;
        }
        for i in 0..=n.min(6) {
            for j in 0..=n.min(6) {
                let mut left = vec![Rational::zero(); n + 1];
                let mut right = left.clone();
                left[i] = Rational::one();
                right[j] = Rational::one();
                let counts = radial_subset_convolution(&left, &right).unwrap();
                for (x, value) in counts.iter().enumerate() {
                    let fixed = (1usize << x) - 1;
                    let expected = (0..population)
                        .filter(|mask| {
                            mask.count_ones() as usize == i
                                && (mask ^ fixed).count_ones() as usize == j
                        })
                        .count();
                    assert_eq!(value, &Rational::from_integer(BigInt::from(expected)));
                }
            }
        }
    }
    assert_eq!(checks, 45);
    let constant = vec![Rational::one(); 33];
    assert_eq!(
        radial_subset_convolution(&constant, &constant).unwrap(),
        vec![Rational::from_integer(BigInt::from(1u64 << 32)); 33]
    );
    assert!(radial_subset_convolution(&[], &[]).is_err());
    assert!(radial_subset_convolution(&[Rational::one()], &constant).is_err());
}
