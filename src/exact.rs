use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Zero};

use crate::interval::{Issue, Result};

pub type Rational = BigRational;
pub const MAX_BITS: u64 = 16_384;

pub fn decimal(source: &str) -> Result<Rational> {
    let (significand, exponent) = match source.split_once(['e', 'E']) {
        Some((m, e)) => (m, e.parse::<i32>().map_err(|_| Issue::Range)?),
        None => (source, 0),
    };
    let (left, right) = significand.split_once('.').unwrap_or((significand, ""));
    if left.len() + right.len() > 512 || exponent.unsigned_abs() > 4096 {
        return Err(Issue::Budget);
    }
    let digits = format!("{left}{right}");
    let mantissa = BigInt::parse_bytes(digits.as_bytes(), 10).ok_or(Issue::Range)?;
    let scale = exponent - right.len() as i32;
    let power = BigInt::from(10).pow(scale.unsigned_abs());
    let ratio = if scale >= 0 {
        Rational::from_integer(mantissa * power)
    } else {
        Rational::new(mantissa, power)
    };
    checked(ratio)
}

pub fn checked(number: Rational) -> Result<Rational> {
    if number.numer().bits().max(number.denom().bits()) > MAX_BITS {
        Err(Issue::Budget)
    } else {
        Ok(number)
    }
}

pub fn power(base: &Rational, exponent: i32) -> Result<Rational> {
    if exponent == 0 {
        return Ok(Rational::one());
    }
    if base.is_zero() && exponent < 0 {
        return Err(Issue::Excluded("Negative power of zero"));
    }
    if exponent.unsigned_abs() > 4096
        || base.numer().bits().max(base.denom().bits()) * u64::from(exponent.unsigned_abs())
            > MAX_BITS
    {
        return Err(Issue::Budget);
    }
    checked(base.pow(exponent))
}

pub fn power_parts(exponent: &Rational) -> Result<(i32, u32)> {
    use num_traits::ToPrimitive;
    let numerator = exponent.numer().to_i32().ok_or(Issue::Budget)?;
    let denominator = exponent.denom().to_u32().ok_or(Issue::Budget)?;
    if numerator.unsigned_abs() > 4096 || !(1..=256).contains(&denominator) {
        return Err(Issue::Budget);
    }
    Ok((numerator, denominator))
}

pub fn exact_root(base: &Rational, degree: u32) -> Result<Option<Rational>> {
    use num_traits::Signed;
    if !(1..=256).contains(&degree) {
        return Err(Issue::Budget);
    }
    if degree % 2 == 0 && base.is_negative() {
        return Err(Issue::Excluded("Even root needs a nonnegative base"));
    }
    let n = base.numer().nth_root(degree);
    let d = base.denom().nth_root(degree);
    if &n.pow(degree) == base.numer() && &d.pow(degree) == base.denom() {
        Ok(Some(Rational::new(n, d)))
    } else {
        Ok(None)
    }
}

pub fn ratio(text: &str) -> Result<Rational> {
    if text.len() > 10_000 {
        return Err(Issue::Budget);
    }
    if let Some((n, d)) = text.split_once('/') {
        let n = n.parse::<BigInt>().map_err(|_| Issue::Range)?;
        let d = d.parse::<BigInt>().map_err(|_| Issue::Range)?;
        if d.is_zero() {
            return Err(Issue::Excluded("Denominator is zero"));
        }
        checked(Rational::new(n, d))
    } else {
        decimal(text)
    }
}

/// Exact amplification of uniformly bounded sample perturbations in the
/// interpolating polynomial at one rational evaluation point.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SampleErrorEnvelope {
    pub weights: Vec<Rational>,
    pub all_samples: Rational,
    pub one_sample: Rational,
    pub extremizer: Vec<Rational>,
}

/// Returns sharp worst-case bounds for independent perturbations in
/// [-radius, radius] at distinct sample nodes. This is a property of
/// the interpolant, not a guarantee about any unseen function.
pub fn sample_error_envelope(
    nodes: &[Rational],
    point: &Rational,
    radius: &Rational,
) -> Result<SampleErrorEnvelope> {
    use num_traits::Signed;
    if nodes.is_empty() || nodes.len() > 16 || radius.is_negative() {
        return Err(Issue::Range);
    }
    for value in nodes.iter().chain([point, radius]) {
        if value.numer().bits().max(value.denom().bits()) > 256 {
            return Err(Issue::Budget);
        }
    }
    let mut weights = Vec::with_capacity(nodes.len());
    let mut all_samples = Rational::zero();
    let mut one_sample = Rational::zero();
    let mut extremizer = Vec::with_capacity(nodes.len());
    for (i, node) in nodes.iter().enumerate() {
        let mut weight = Rational::one();
        for (j, other) in nodes.iter().enumerate() {
            if i == j {
                continue;
            }
            if node == other {
                return Err(Issue::Excluded("Repeated sample node"));
            }
            weight = checked(weight * ((point - other) / (node - other)))?;
        }
        let effect = checked(weight.abs() * radius)?;
        all_samples = checked(all_samples + &effect)?;
        one_sample = one_sample.max(effect);
        extremizer.push(if weight.is_negative() {
            -radius
        } else if weight.is_zero() {
            Rational::zero()
        } else {
            radius.clone()
        });
        weights.push(weight);
    }
    Ok(SampleErrorEnvelope {
        weights,
        all_samples,
        one_sample,
        extremizer,
    })
}

/// Exact convolution of two radial rational functions on finite abstract
/// subsets, grouped by cardinality. The output at shell x sums over all
/// subsets Y, evaluating the second input at the symmetric-difference size.
/// The overlap multiplicity is C(x,t) C(n-x,u), avoiding 2^n enumeration.
pub fn radial_subset_convolution(a: &[Rational], b: &[Rational]) -> Result<Vec<Rational>> {
    if a.is_empty() || a.len() != b.len() || a.len() > 33 {
        return Err(Issue::Range);
    }
    for value in a.iter().chain(b) {
        if value.numer().bits().max(value.denom().bits()) > 256 {
            return Err(Issue::Budget);
        }
    }
    let n = a.len() - 1;
    let mut choose = vec![vec![BigInt::one()]];
    for k in 1..=n {
        let mut row = vec![BigInt::one(); k + 1];
        for (j, value) in row.iter_mut().enumerate().take(k).skip(1) {
            *value = &choose[k - 1][j - 1] + &choose[k - 1][j];
        }
        choose.push(row);
    }
    let mut output = Vec::with_capacity(n + 1);
    for x in 0..=n {
        let mut total = Rational::zero();
        for t in 0..=x {
            for u in 0..=(n - x) {
                let multiplicity = &choose[x][t] * &choose[n - x][u];
                let term = &a[t + u] * &b[x - t + u] * Rational::from_integer(multiplicity);
                total = checked(total + term)?;
            }
        }
        output.push(total);
    }
    Ok(output)
}
