use lucent::exact::Rational;
use lucent::exact_quadrature::ExactQuadrature;
use lucent::exact_quadrature_certificate::QuadratureCertificate;
use lucent::exact_quadrature_codec::{decode, encode};
use num_bigint::BigInt;

fn r(n: i64, d: i64) -> Rational {
    Rational::new(BigInt::from(n), BigInt::from(d))
}

#[test]
fn all_small_rules_have_canonical_independently_replayable_text() {
    for mask in 1..128 {
        let nodes = (0..7)
            .filter(|&i| mask & (1 << i) != 0)
            .map(|i| r(i, 6))
            .collect::<Vec<_>>();
        let rule = ExactQuadrature::new(nodes).unwrap();
        let c = QuadratureCertificate::from_rule(&rule).unwrap();
        let text = encode(&c).unwrap();
        assert_eq!(decode(&text), Some(c));
        assert_eq!(encode(&decode(&text).unwrap()), Some(text));
    }
}

#[test]
fn reject_noncanonical_and_false_mathematical_witnesses() {
    let rule = ExactQuadrature::new(vec![r(0, 1), r(1, 2), r(1, 1)]).unwrap();
    let c = QuadratureCertificate::from_rule(&rule).unwrap();
    let text = encode(&c).unwrap();
    for bad in [
        text.replace("1/2", "2/4"),
        text.replace("1/120", "2/120"),
        text.replace("1/6", "1/5"),
        text.replace("\n3\n4\n", "\n03\n4\n"),
        text.trim_end().to_string(),
        text.clone() + "\n",
    ] {
        assert!(decode(&bad).is_none());
    }
}

#[test]
fn clustered_rational_nodes_roundtrip_with_exact_witness() {
    let denominator = BigInt::from(1) << 100usize;
    let nodes = (0..8)
        .map(|i| Rational::new(BigInt::from(i), denominator.clone()))
        .collect::<Vec<_>>();
    let rule = ExactQuadrature::new(nodes).unwrap();
    let c = QuadratureCertificate::from_rule(&rule).unwrap();
    assert!(c.verify());
    let text = encode(&c).unwrap();
    assert_eq!(decode(&text), Some(c));
    assert!(text.len() < 65_536);
}
