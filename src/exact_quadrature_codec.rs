//! Canonical text representation of exact finite quadrature witnesses.

use num_bigint::BigInt;

use crate::exact::Rational;
use crate::exact_quadrature_certificate::QuadratureCertificate;

const HEADER: &str = "LUCENT-QUADRATURE-1";
const MAX_RATIO_CHARS: usize = 4096;
const MAX_TEXT_CHARS: usize = 65_536;

pub fn ratio_text(x: &Rational) -> String {
    format!("{}/{}", x.numer(), x.denom())
}

pub fn parse_ratio(text: &str) -> Option<Rational> {
    if text.len() > MAX_RATIO_CHARS {
        return None;
    }
    let (left, right) = text.split_once('/')?;
    let numerator = left.parse::<BigInt>().ok()?;
    let denominator = right.parse::<BigInt>().ok()?;
    if denominator <= BigInt::from(0) {
        return None;
    }
    let x = Rational::new(numerator, denominator);
    (ratio_text(&x) == text).then_some(x)
}

fn parse_list(text: &str) -> Option<Vec<Rational>> {
    let parts = text.split(',').collect::<Vec<_>>();
    if !(1..=8).contains(&parts.len()) {
        return None;
    }
    parts.into_iter().map(parse_ratio).collect()
}

fn parse_index(text: &str) -> Option<usize> {
    let index = text.parse::<usize>().ok()?;
    (index.to_string() == text).then_some(index)
}

fn encode_unchecked(c: &QuadratureCertificate) -> String {
    let nodes = c.nodes.iter().map(ratio_text).collect::<Vec<_>>().join(",");
    let weights = c
        .weights
        .iter()
        .map(ratio_text)
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{HEADER}\n{nodes}\n{weights}\n{}\n{}\n{}\n{}\n",
        c.degree,
        c.witness_degree,
        ratio_text(&c.witness_residual),
        u8::from(c.nonnegative_weights)
    )
}

pub fn encode(c: &QuadratureCertificate) -> Option<String> {
    if !c.verify()
        || c.nodes
            .iter()
            .chain(&c.weights)
            .chain(std::iter::once(&c.witness_residual))
            .any(|x| ratio_text(x).len() > MAX_RATIO_CHARS)
    {
        return None;
    }
    let text = encode_unchecked(c);
    (text.len() <= MAX_TEXT_CHARS).then_some(text)
}

pub fn decode(text: &str) -> Option<QuadratureCertificate> {
    if text.len() > MAX_TEXT_CHARS {
        return None;
    }
    let parts = text.split('\n').collect::<Vec<_>>();
    if parts.len() != 8 || parts[0] != HEADER || !parts[7].is_empty() {
        return None;
    }
    let c = QuadratureCertificate {
        nodes: parse_list(parts[1])?,
        weights: parse_list(parts[2])?,
        degree: parse_index(parts[3])?,
        witness_degree: parse_index(parts[4])?,
        witness_residual: parse_ratio(parts[5])?,
        nonnegative_weights: match parts[6] {
            "0" => false,
            "1" => true,
            _ => return None,
        },
    };
    (c.verify() && encode_unchecked(&c) == text).then_some(c)
}
