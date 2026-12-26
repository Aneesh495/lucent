//! Standalone exact rational integration of polynomials on the unit interval.
//!
//! This finite mathematical study is independent of the adaptive floating
//! quadrature implementation. It does not evaluate production expressions.

use num_bigint::BigInt;
use num_traits::{One, Zero};

use crate::exact::Rational;

const NODE_LIMIT: usize = 8;
const NODE_BITS: u64 = 128;

/// Canonical nodes and their exact interpolatory quadrature weights.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExactQuadrature {
    nodes: Vec<Rational>,
    weights: Vec<Rational>,
}

fn bounded_node(x: &Rational) -> bool {
    x.numer().bits().max(x.denom().bits()) <= NODE_BITS
        && x >= &Rational::zero()
        && x <= &Rational::one()
}

fn linear_product(polynomial: &[Rational], root: &Rational) -> Vec<Rational> {
    let mut result = vec![Rational::zero(); polynomial.len() + 1];
    for (k, coefficient) in polynomial.iter().enumerate() {
        result[k] -= root * coefficient;
        result[k + 1] += coefficient;
    }
    result
}

fn integrate_unit(coefficients: &[Rational]) -> Rational {
    coefficients
        .iter()
        .enumerate()
        .map(|(k, a)| a / Rational::from_integer(BigInt::from(k + 1)))
        .sum()
}

impl ExactQuadrature {
    /// Integrate each Lagrange basis polynomial exactly. Node order is
    /// canonical; duplicated or out-of-domain nodes are not valid rules.
    pub fn new(nodes: Vec<Rational>) -> Option<Self> {
        if nodes.is_empty()
            || nodes.len() > NODE_LIMIT
            || !nodes.iter().all(bounded_node)
            || nodes.windows(2).any(|w| w[0] >= w[1])
        {
            return None;
        }

        let mut weights = Vec::with_capacity(nodes.len());
        for (i, node) in nodes.iter().enumerate() {
            let mut basis = vec![Rational::one()];
            let mut denominator = Rational::one();
            for (j, other) in nodes.iter().enumerate() {
                if i != j {
                    basis = linear_product(&basis, other);
                    denominator *= node - other;
                }
            }
            weights.push(integrate_unit(&basis) / denominator);
        }

        Some(Self { nodes, weights })
    }

    pub fn nodes(&self) -> &[Rational] {
        &self.nodes
    }

    pub fn weights(&self) -> &[Rational] {
        &self.weights
    }

    /// Apply the rule to exact sample values, in the same order as its nodes.
    pub fn integrate_samples(&self, samples: &[Rational]) -> Option<Rational> {
        if samples.len() != self.nodes.len()
            || samples
                .iter()
                .any(|x| x.numer().bits().max(x.denom().bits()) > 4096)
        {
            return None;
        }
        Some(self.weights.iter().zip(samples).map(|(w, y)| w * y).sum())
    }
}
