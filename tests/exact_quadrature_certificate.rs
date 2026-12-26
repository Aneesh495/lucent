use lucent::exact::Rational;
use lucent::exact_quadrature::ExactQuadrature;
use lucent::exact_quadrature_certificate::QuadratureCertificate;
use num_bigint::BigInt;

fn r(n: i64, d: i64) -> Rational {
    Rational::new(BigInt::from(n), BigInt::from(d))
}

#[test]
fn standard_rules_have_exact_first_failed_monomials() {
    for (nodes, degree, residual) in [
        (vec![r(0, 1), r(1, 1)], 1, r(1, 6)),
        (vec![r(1, 2)], 1, r(-1, 12)),
        (vec![r(0, 1), r(1, 2), r(1, 1)], 3, r(1, 120)),
    ] {
        let rule = ExactQuadrature::new(nodes).unwrap();
        let proof = QuadratureCertificate::from_rule(&rule).unwrap();
        assert!(proof.verify());
        assert_eq!(proof.degree, degree);
        assert_eq!(proof.witness_residual, residual);
        assert!(proof.nonnegative_weights);
    }
}

#[test]
fn independently_replay_every_seven_grid_subset_and_reject_false_witnesses() {
    let mut negative_rules = 0;
    let mut enhanced_degree = 0;
    for mask in 1..128 {
        let nodes = (0..7)
            .filter(|&i| mask & (1 << i) != 0)
            .map(|i| r(i, 6))
            .collect::<Vec<_>>();
        let rule = ExactQuadrature::new(nodes).unwrap();
        let proof = QuadratureCertificate::from_rule(&rule).unwrap();
        assert!(proof.verify());
        if !proof.nonnegative_weights {
            negative_rules += 1;
        }
        if proof.degree >= rule.nodes().len() {
            enhanced_degree += 1;
        }

        let mut false_weight = proof.clone();
        false_weight.weights[0] += r(1, 1);
        assert!(!false_weight.verify());

        let mut false_degree = proof.clone();
        false_degree.degree += 1;
        assert!(!false_degree.verify());

        let mut false_residual = proof.clone();
        false_residual.witness_residual += r(1, 1);
        assert!(!false_residual.verify());

        let mut false_sign = proof.clone();
        false_sign.nonnegative_weights = !proof.nonnegative_weights;
        assert!(!false_sign.verify());
    }
    assert_eq!(negative_rules, 60);
    assert_eq!(enhanced_degree, 12);
}
