use lucent::exact::Rational;
use lucent::exact_quadrature::ExactQuadrature;
use num_bigint::BigInt;
use num_traits::{One, Zero};

fn rat(n: i64, d: i64) -> Rational {
    Rational::new(BigInt::from(n), BigInt::from(d))
}

#[test]
fn every_nonempty_subset_of_the_seven_node_grid_matches_exact_moments() {
    for mask in 1..128 {
        let nodes = (0..7)
            .filter(|&i| mask & (1 << i) != 0)
            .map(|i| rat(i, 6))
            .collect::<Vec<_>>();
        let rule = ExactQuadrature::new(nodes.clone()).unwrap();
        for degree in 0..nodes.len() {
            let samples = nodes
                .iter()
                .map(|x| x.pow(degree as i32))
                .collect::<Vec<_>>();
            assert_eq!(
                rule.integrate_samples(&samples),
                Some(rat(1, degree as i64 + 1))
            );
        }
    }
}

#[test]
fn classical_rules_and_reflected_node_weights_are_exact() {
    let trapezoid = ExactQuadrature::new(vec![rat(0, 1), rat(1, 1)]).unwrap();
    assert_eq!(trapezoid.weights(), &[rat(1, 2), rat(1, 2)]);
    let simpson = ExactQuadrature::new(vec![rat(0, 1), rat(1, 2), rat(1, 1)]).unwrap();
    assert_eq!(simpson.weights(), &[rat(1, 6), rat(2, 3), rat(1, 6)]);

    let nodes = vec![rat(0, 1), rat(1, 5), rat(2, 3), rat(1, 1)];
    let reflected = nodes
        .iter()
        .rev()
        .map(|x| Rational::one() - x)
        .collect::<Vec<_>>();
    let a = ExactQuadrature::new(nodes).unwrap();
    let b = ExactQuadrature::new(reflected).unwrap();
    assert_eq!(
        a.weights().iter().rev().cloned().collect::<Vec<_>>(),
        b.weights()
    );
}

#[test]
fn clustered_rational_nodes_and_declared_bounds() {
    let denominator = BigInt::from(1) << 100usize;
    let nodes = (0..8)
        .map(|i| Rational::new(BigInt::from(i), denominator.clone()))
        .collect::<Vec<_>>();
    let rule = ExactQuadrature::new(nodes.clone()).unwrap();
    for k in 0..8 {
        let values = nodes.iter().map(|x| x.pow(k)).collect::<Vec<_>>();
        assert_eq!(
            rule.integrate_samples(&values),
            Some(rat(1, i64::from(k) + 1))
        );
    }
    assert!(ExactQuadrature::new(Vec::new()).is_none());
    assert!(ExactQuadrature::new(vec![rat(0, 1), rat(0, 1)]).is_none());
    assert!(ExactQuadrature::new(vec![rat(1, 1), rat(0, 1)]).is_none());
    assert!(ExactQuadrature::new(vec![rat(-1, 2)]).is_none());
    assert!(ExactQuadrature::new(vec![rat(2, 1)]).is_none());
    assert!(ExactQuadrature::new((0..9).map(|i| rat(i, 8)).collect()).is_none());
    let huge = Rational::new(BigInt::from(1), BigInt::from(1) << 128usize);
    assert!(ExactQuadrature::new(vec![huge]).is_none());
    assert!(rule.integrate_samples(&[Rational::zero()]).is_none());
}
