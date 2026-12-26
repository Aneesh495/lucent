//! Independent exact moment replay for bounded rational quadrature rules.

use num_bigint::BigInt;
use num_traits::{One, Zero};

use crate::exact::Rational;
use crate::exact_quadrature::ExactQuadrature;

/// A detached mathematical certificate. Residual is the rule's monomial
/// value minus the exact integral of that monomial.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuadratureCertificate {
    pub nodes: Vec<Rational>,
    pub weights: Vec<Rational>,
    pub degree: usize,
    pub witness_degree: usize,
    pub witness_residual: Rational,
    pub nonnegative_weights: bool,
}

fn monomial_integral(k: usize) -> Rational {
    Rational::new(BigInt::one(), BigInt::from(k + 1))
}

impl QuadratureCertificate {
    /// Produce the first failed monomial as an exact degree witness.
    pub fn from_rule(rule: &ExactQuadrature) -> Option<Self> {
        for k in 0..=2 * rule.nodes().len() {
            let samples = rule
                .nodes()
                .iter()
                .map(|x| x.pow(k as i32))
                .collect::<Vec<_>>();
            let residual = rule.integrate_samples(&samples)? - monomial_integral(k);
            if !residual.is_zero() {
                return Some(Self {
                    nodes: rule.nodes().to_vec(),
                    weights: rule.weights().to_vec(),
                    degree: k.checked_sub(1)?,
                    witness_degree: k,
                    witness_residual: residual,
                    nonnegative_weights: rule.weights().iter().all(|w| w >= &Rational::zero()),
                });
            }
        }
        None
    }

    /// Replay the exact Vandermonde moments without Lagrange construction
    /// or the primary rule's sample evaluator. A finite n-node rule cannot
    /// integrate the square of its node polynomial (degree 2n) exactly.
    pub fn verify(&self) -> bool {
        let n = self.nodes.len();
        if !(1..=8).contains(&n)
            || self.weights.len() != n
            || self.nodes.windows(2).any(|w| w[0] >= w[1])
            || self.nodes.iter().any(|x| {
                x.numer().bits().max(x.denom().bits()) > 128
                    || x < &Rational::zero()
                    || x > &Rational::one()
            })
            || self
                .weights
                .iter()
                .any(|w| w.numer().bits().max(w.denom().bits()) > 4096)
            || !(n..=2 * n).contains(&self.witness_degree)
            || self.degree != self.witness_degree - 1
            || self.witness_residual.is_zero()
            || self.nonnegative_weights != self.weights.iter().all(|w| w >= &Rational::zero())
        {
            return false;
        }

        let mut powers = vec![Rational::one(); n];
        for k in 0..=self.witness_degree {
            let moment: Rational = self.weights.iter().zip(&powers).map(|(w, p)| w * p).sum();
            let residual = moment - monomial_integral(k);
            if k == self.witness_degree {
                return residual == self.witness_residual;
            }
            if !residual.is_zero() {
                return false;
            }
            for (power, node) in powers.iter_mut().zip(&self.nodes) {
                *power *= node;
            }
        }
        false
    }
}
