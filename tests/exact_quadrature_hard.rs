use lucent::exact::Rational;
use lucent::exact_quadrature::ExactQuadrature;
use lucent::exact_quadrature_certificate::QuadratureCertificate;
use lucent::exact_quadrature_codec::{decode, encode};
use lucent::exact_quadrature_composite::composite_rule;
use num_bigint::BigInt;
use num_traits::Zero;

fn r(n: i64, d: i64) -> Rational {
    Rational::new(BigInt::from(n), BigInt::from(d))
}

#[test]
fn clustered_detached_rule_preserves_exact_unequal_signed_panel_moments() {
    let denominator = BigInt::from(1) << 100usize;
    let nodes = (0..8)
        .map(|i| Rational::new(BigInt::from(i), denominator.clone()))
        .collect::<Vec<_>>();
    let rule = ExactQuadrature::new(nodes).unwrap();
    let certificate = QuadratureCertificate::from_rule(&rule).unwrap();
    assert_eq!(certificate.degree, 7);
    assert!(certificate.verify());
    let restored = decode(&encode(&certificate).unwrap()).unwrap();
    assert_eq!(restored, certificate);

    let left = r(-1, 1);
    let mid = r(-2, 3);
    let right = r(1, 21);
    let combined = composite_rule(&rule, &[left.clone(), mid.clone(), right.clone()]).unwrap();
    for k in 0..8 {
        assert_eq!(
            combined.moment_residual(&left, &right, k),
            Some(Rational::zero())
        );
    }
    // Affine transformation of x^8 has only its leading term beyond
    // the certified degree; panel widths contribute their ninth powers.
    let exact = &restored.witness_residual * (r(1, 3).pow(9) + r(5, 7).pow(9));
    assert_eq!(combined.moment_residual(&left, &right, 8), Some(exact));
}
