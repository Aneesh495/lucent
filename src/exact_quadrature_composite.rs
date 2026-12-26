//! Exact affine composition of bounded mathematical quadrature rules.

use std::collections::BTreeMap;

use num_bigint::BigInt;
use num_traits::Zero;

use crate::exact::Rational;
use crate::exact_quadrature::ExactQuadrature;

/// Exact weighted nodes in canonical ascending order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompositeRule {
    pub nodes: Vec<Rational>,
    pub weights: Vec<Rational>,
}

fn valid_endpoint(x: &Rational) -> bool {
    let lower = Rational::from_integer(BigInt::from(-16));
    let upper = Rational::from_integer(BigInt::from(16));
    x.numer().bits().max(x.denom().bits()) <= 128 && x >= &lower && x <= &upper
}

/// Compose up to eight panels, transforming a unit-interval rule exactly
/// and combining duplicate boundary nodes (including cancelled weights).
pub fn composite_rule(rule: &ExactQuadrature, boundaries: &[Rational]) -> Option<CompositeRule> {
    if !(2..=9).contains(&boundaries.len())
        || !boundaries.iter().all(valid_endpoint)
        || boundaries.windows(2).any(|w| w[0] >= w[1])
    {
        return None;
    }

    let mut terms = BTreeMap::<Rational, Rational>::new();
    for pair in boundaries.windows(2) {
        let width = &pair[1] - &pair[0];
        for (x, w) in rule.nodes().iter().zip(rule.weights()) {
            let coordinate = &pair[0] + &width * x;
            let weight = &width * w;
            *terms.entry(coordinate).or_insert_with(Rational::zero) += weight;
        }
    }
    terms.retain(|_, weight| !weight.is_zero());
    let (nodes, weights) = terms.into_iter().unzip();
    Some(CompositeRule { nodes, weights })
}

impl CompositeRule {
    /// Exact moment residual on a declared interval. Does not infer a
    /// heuristic error bound or validate production integration.
    pub fn moment_residual(
        &self,
        left: &Rational,
        right: &Rational,
        degree: usize,
    ) -> Option<Rational> {
        if degree > 16
            || self.nodes.is_empty()
            || self.nodes.len() > 64
            || self.nodes.len() != self.weights.len()
            || !valid_endpoint(left)
            || !valid_endpoint(right)
            || left >= right
            || self
                .nodes
                .iter()
                .any(|x| x.numer().bits().max(x.denom().bits()) > 512 || x < left || x > right)
            || self
                .weights
                .iter()
                .any(|w| w.numer().bits().max(w.denom().bits()) > 8192)
        {
            return None;
        }
        let actual: Rational = self
            .nodes
            .iter()
            .zip(&self.weights)
            .map(|(x, w)| w * x.pow(degree as i32))
            .sum();
        let exponent = degree as i32 + 1;
        let exact = (right.pow(exponent) - left.pow(exponent))
            / Rational::from_integer(BigInt::from(exponent));
        Some(actual - exact)
    }
}
