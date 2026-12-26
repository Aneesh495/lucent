use lucent::exact::Rational;
use lucent::exact_quadrature::ExactQuadrature;
use lucent::exact_quadrature_composite::composite_rule;
use num_bigint::BigInt;
use num_traits::Zero;

fn r(n: i64, d: i64) -> Rational {
    Rational::new(BigInt::from(n), BigInt::from(d))
}

#[test]
fn composite_simpson_merges_shared_nodes_and_integrates_cubics_exactly() {
    let rule = ExactQuadrature::new(vec![r(0, 1), r(1, 2), r(1, 1)]).unwrap();
    let composite = composite_rule(&rule, &[r(-1, 1), r(0, 1), r(1, 1)]).unwrap();
    assert_eq!(
        composite.nodes,
        vec![r(-1, 1), r(-1, 2), r(0, 1), r(1, 2), r(1, 1)]
    );
    assert_eq!(
        composite.weights,
        vec![r(1, 6), r(2, 3), r(1, 3), r(2, 3), r(1, 6)]
    );
    for k in 0..4 {
        assert_eq!(
            composite.moment_residual(&r(-1, 1), &r(1, 1), k),
            Some(Rational::zero())
        );
    }
    assert_eq!(
        composite.moment_residual(&r(-1, 1), &r(1, 1), 4),
        Some(r(1, 60))
    );
}

#[test]
fn unequal_signed_rational_panels_match_independent_exact_moments() {
    let rule = ExactQuadrature::new(vec![r(0, 1), r(1, 3), r(4, 5), r(1, 1)]).unwrap();
    for k in -5..5 {
        let left = r(k, 3);
        let middle = &left + r(1, 7);
        let right = &middle + r(5, 9);
        let composed = composite_rule(&rule, &[left.clone(), middle, right.clone()]).unwrap();
        for degree in 0..4 {
            assert_eq!(
                composed.moment_residual(&left, &right, degree),
                Some(Rational::zero())
            );
        }
    }
    assert!(composite_rule(&rule, &[r(0, 1), r(0, 1)]).is_none());
    assert!(composite_rule(&rule, &[r(1, 1), r(0, 1)]).is_none());
    assert!(composite_rule(&rule, &[r(-17, 1), r(0, 1)]).is_none());
}
