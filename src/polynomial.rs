use std::cmp::Ordering;

use num_traits::{One, Signed, ToPrimitive, Zero};
use serde::{Deserialize, Serialize};

use crate::{
    exact::{Rational, checked, decimal, ratio},
    interval::{Issue, Result},
    lang::{Expr, Kind, Op},
};

const MAX_DEGREE: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Polynomial(Vec<Rational>);

impl Polynomial {
    fn new(mut coefficients: Vec<Rational>) -> Self {
        while coefficients.last().is_some_and(Zero::is_zero) {
            coefficients.pop();
        }
        Self(coefficients)
    }

    fn constant(value: Rational) -> Self {
        Self::new(vec![value])
    }
    fn one() -> Self {
        Self::constant(Rational::one())
    }
    fn zero(&self) -> bool {
        self.0.is_empty()
    }
    fn unit(&self) -> bool {
        self.0.len() == 1 && self.0[0].is_one()
    }

    fn at(&self, x: &Rational) -> Result<Rational> {
        self.0
            .iter()
            .rev()
            .try_fold(Rational::zero(), |a, b| checked(checked(a * x)? + b))
    }

    fn derivative(&self) -> Result<Self> {
        let coefficients = self
            .0
            .iter()
            .enumerate()
            .skip(1)
            .map(|(power, q)| checked(q * Rational::from_integer(power.into())))
            .collect::<Result<_>>()?;
        Ok(Self::new(coefficients))
    }

    fn sum(&self, rhs: &Self, subtract: bool) -> Result<Self> {
        let mut result = self.0.clone();
        result.resize(self.0.len().max(rhs.0.len()), Rational::zero());
        for (a, b) in result.iter_mut().zip(&rhs.0) {
            *a = checked(if subtract { &*a - b } else { &*a + b })?;
        }
        Ok(Self::new(result))
    }

    fn scale(&self, scale: &Rational) -> Result<Self> {
        Ok(Self::new(
            self.0
                .iter()
                .map(|q| checked(q * scale))
                .collect::<Result<_>>()?,
        ))
    }

    fn product(&self, rhs: &Self) -> Result<Self> {
        self.product_counted(rhs).map(|(polynomial, _)| polynomial)
    }

    // Preserve the order of nonzero additions and all exact arithmetic
    // budget checks. Zero terms cannot change a checked accumulator.
    fn product_counted(&self, rhs: &Self) -> Result<(Self, usize)> {
        if self.zero() || rhs.zero() {
            return Ok((Self(Vec::new()), 0));
        }
        let terms = self.0.len() + rhs.0.len() - 1;
        if terms > MAX_DEGREE + 1 {
            return Err(Issue::Budget);
        }
        let mut result = vec![Rational::zero(); terms];
        let mut products = 0;
        let active: Vec<_> = rhs
            .0
            .iter()
            .enumerate()
            .filter(|(_, b)| !b.is_zero())
            .collect();
        for (i, a) in self.0.iter().enumerate().filter(|(_, a)| !a.is_zero()) {
            for &(j, b) in &active {
                result[i + j] = checked(&result[i + j] + checked(a * b)?)?;
                products += 1;
            }
        }
        Ok((Self::new(result), products))
    }

    fn divide(&self, divisor: &Self) -> Result<(Self, Self)> {
        let lead = divisor
            .0
            .last()
            .ok_or(Issue::Excluded("Zero polynomial denominator"))?;
        let mut rem = self.0.clone();
        let mut quot = vec![Rational::zero(); (rem.len() + 1).saturating_sub(divisor.0.len())];
        while rem.len() >= divisor.0.len() {
            let shift = rem.len() - divisor.0.len();
            let factor = checked(rem.last().unwrap() / lead)?;
            quot[shift] = factor.clone();
            for (i, term) in divisor.0.iter().enumerate() {
                rem[shift + i] = checked(&rem[shift + i] - checked(&factor * term)?)?;
            }
            while rem.last().is_some_and(Zero::is_zero) {
                rem.pop();
            }
        }
        Ok((Self::new(quot), Self::new(rem)))
    }

    fn quotient(&self, divisor: &Self) -> Result<Self> {
        let (q, rem) = self.divide(divisor)?;
        if !rem.zero() {
            return Err(Issue::Unsupported("Nonzero exact-division remainder"));
        }
        Ok(q)
    }

    fn monic(&self) -> Result<Self> {
        if let Some(leading) = self.0.last() {
            self.scale(&leading.recip())
        } else {
            Ok(self.clone())
        }
    }
}

fn from_expr(expr: &Expr, axis: &str) -> Result<Polynomial> {
    match &expr.kind {
        Kind::Literal(s) => Ok(Polynomial::constant(decimal(s)?)),
        Kind::Name(name) if name == axis => Ok(Polynomial(vec![Rational::zero(), Rational::one()])),
        Kind::Negative(a) => from_expr(a, axis)?.scale(&(-Rational::one())),
        Kind::Binary(op, a, b) => {
            let a = from_expr(a, axis)?;
            let b = from_expr(b, axis)?;
            match op {
                Op::Add | Op::Sub => a.sum(&b, *op == Op::Sub),
                Op::Mul => a.product(&b),
                Op::Div if b.0.len() == 1 => a.scale(&b.0[0].recip()),
                Op::Pow => {
                    let exponent = if b.zero() {
                        0
                    } else {
                        b.0.first()
                            .filter(|q| b.0.len() == 1 && q.is_integer())
                            .and_then(|q| q.to_integer().to_u32())
                            .ok_or(Issue::Unsupported(
                                "Polynomial exponent must be a nonnegative integer",
                            ))?
                    };
                    if exponent as usize > MAX_DEGREE {
                        return Err(Issue::Budget);
                    }
                    let mut out = Polynomial::one();
                    for _ in 0..exponent {
                        out = out.product(&a)?;
                    }
                    Ok(out)
                }
                _ => Err(Issue::Unsupported(
                    "Expression is outside the rational polynomial subset",
                )),
            }
        }
        _ => Err(Issue::Unsupported(
            "Expression is outside the rational polynomial subset",
        )),
    }
}

fn gcd(mut a: Polynomial, mut b: Polynomial) -> Result<Polynomial> {
    while !b.zero() {
        let (_, remainder) = a.divide(&b)?;
        a = b;
        b = remainder;
    }
    a.monic()
}

fn sturm(polynomial: &Polynomial) -> Result<Vec<Polynomial>> {
    let mut sequence = vec![polynomial.clone()];
    let mut previous = polynomial.clone();
    let mut current = polynomial.derivative()?;
    while !current.zero() {
        let (_, remainder) = previous.divide(&current)?;
        sequence.push(current.clone());
        previous = current;
        current = if let Some(lead) = remainder.0.last() {
            remainder.scale(&(-lead.abs().recip()))?
        } else {
            remainder
        };
    }
    Ok(sequence)
}

#[derive(Clone)]
struct SturmEndpoint {
    x: Rational,
    variations: usize,
    root: bool,
}

fn sturm_endpoint(sequence: &[Polynomial], x: Rational) -> Result<SturmEndpoint> {
    let mut previous = Ordering::Equal;
    let mut count = 0;
    let mut root = false;
    for (i, p) in sequence.iter().enumerate() {
        let sign = p.at(&x)?.cmp(&Rational::zero());
        if i == 0 {
            root = sign == Ordering::Equal;
        }
        if sign == Ordering::Equal {
            continue;
        }
        if previous != Ordering::Equal && previous != sign {
            count += 1;
        }
        previous = sign;
    }
    Ok(SturmEndpoint {
        x,
        variations: count,
        root,
    })
}

fn cached_open_count(a: &SturmEndpoint, b: &SturmEndpoint) -> Result<usize> {
    a.variations
        .checked_sub(b.variations + usize::from(b.root))
        .ok_or(Issue::Range)
}

fn open_count(sequence: &[Polynomial], a: &Rational, b: &Rational) -> Result<usize> {
    let left = sturm_endpoint(sequence, a.clone())?;
    let right = sturm_endpoint(sequence, b.clone())?;
    cached_open_count(&left, &right)
}

type Factor = (usize, Vec<Polynomial>);

fn square_free(poly: &Polynomial) -> Result<(Polynomial, Vec<Factor>)> {
    let p = poly.monic()?;
    let mut c = gcd(p.clone(), p.derivative()?)?;
    let distinct = p.quotient(&c)?;
    let mut w = distinct.clone();
    let mut multiplicity = 1;
    let mut factors = Vec::new();
    while !w.unit() {
        let y = gcd(w.clone(), c.clone())?;
        let f = w.quotient(&y)?;
        if !f.unit() {
            factors.push((multiplicity, sturm(&f)?));
        }
        c = c.quotient(&y)?;
        w = y;
        multiplicity += 1;
    }
    Ok((distinct, factors))
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExactRoot {
    pub low: String,
    pub high: String,
    pub multiplicity: usize,
}

#[derive(Debug, Serialize)]
pub struct Isolation {
    pub distinct_count: usize,
    pub multiplicity_count: usize,
    pub roots: Vec<ExactRoot>,
    pub unresolved: Vec<[String; 2]>,
    pub degree: usize,
    pub processed: usize,
}

type Factors = [Factor];

fn multiplicity(factors: &Factors, a: &Rational, b: &Rational) -> Result<usize> {
    for (m, sequence) in factors {
        let count = if a == b {
            usize::from(sequence[0].at(a)?.is_zero())
        } else {
            open_count(sequence, a, b)?
        };
        if count == 1 {
            return Ok(*m);
        }
    }
    Err(Issue::Range)
}

fn certificate(factors: &Factors, a: &Rational, b: &Rational) -> Result<ExactRoot> {
    Ok(ExactRoot {
        low: a.to_string(),
        high: b.to_string(),
        multiplicity: multiplicity(factors, a, b)?,
    })
}

pub fn isolate(
    expr: &Expr,
    domain: [&str; 2],
    tolerance: &str,
    budget: usize,
) -> Result<Isolation> {
    isolate_counted(expr, domain, tolerance, budget).map(|result| result.0)
}

// Count actual evaluations of the closed distinct-root Sturm sequence
// separately from the per-factor certificate work.
fn isolate_counted(
    expr: &Expr,
    domain: [&str; 2],
    tolerance: &str,
    budget: usize,
) -> Result<(Isolation, usize, usize)> {
    let a = ratio(domain[0])?;
    let b = ratio(domain[1])?;
    let tolerance = ratio(tolerance)?;
    if a >= b || tolerance <= Rational::zero() || budget == 0 || budget > 32_768 {
        return Err(Issue::Unsupported("Invalid exact isolation limits"));
    }
    let poly = from_expr(expr, "x")?;
    if poly.zero() {
        return Err(Issue::Unsupported(
            "Identically zero polynomial has infinitely many roots",
        ));
    }
    let (distinct, factors) = square_free(&poly)?;
    let sequence = sturm(&distinct)?;
    let left = sturm_endpoint(&sequence, a.clone())?;
    let right = sturm_endpoint(&sequence, b.clone())?;
    let mut evaluations = 2;
    let mut popped = 0;
    let count =
        cached_open_count(&left, &right)? + usize::from(left.root) + usize::from(right.root);
    let mut weighted = 0;
    for (m, sequence) in &factors {
        weighted += m
            * (open_count(sequence, &a, &b)?
                + usize::from(sequence[0].at(&a)?.is_zero())
                + usize::from(sequence[0].at(&b)?.is_zero()));
    }
    let mut out = Isolation {
        distinct_count: count,
        multiplicity_count: weighted,
        degree: poly.0.len() - 1,
        roots: Vec::new(),
        unresolved: Vec::new(),
        processed: 0,
    };
    for point in [&left, &right] {
        if point.root {
            out.roots.push(certificate(&factors, &point.x, &point.x)?);
        }
    }
    let mut pending = vec![(left, right, 0)];
    while let Some((a, b, depth)) = pending.pop() {
        popped += 1;
        let count = cached_open_count(&a, &b)?;
        if count == 0 {
            continue;
        }
        if out.processed == budget || depth > 128 {
            out.unresolved.push([a.x.to_string(), b.x.to_string()]);
            continue;
        }
        out.processed += 1;
        if count == 1 && &b.x - &a.x <= tolerance {
            out.roots.push(certificate(&factors, &a.x, &b.x)?);
            continue;
        }
        let mid = sturm_endpoint(
            &sequence,
            checked((&a.x + &b.x) / Rational::from_integer(2.into()))?,
        )?;
        evaluations += 1;
        if mid.root {
            out.roots.push(certificate(&factors, &mid.x, &mid.x)?);
        }
        pending.push((mid.clone(), b, depth + 1));
        pending.push((a, mid, depth + 1));
    }
    out.roots
        .sort_by_cached_key(|root| (ratio(&root.low).unwrap(), ratio(&root.high).unwrap()));
    Ok((out, evaluations, popped))
}

#[cfg(test)]
mod cached_sturm_isolation_tests {
    use super::*;
    use crate::lang::parse;

    #[test]
    fn exact_isolation_reuses_shared_sturm_endpoints_without_changing_certificates() {
        let expr = parse("(3*x-1)^2*(3*x-2)*(5*x+2)*(5*x-7)")
            .unwrap()
            .expression()
            .unwrap();
        let (isolation, actual, popped) =
            isolate_counted(&expr, ["-1", "2"], "1/1048576", 8192).unwrap();
        assert_eq!(isolation.distinct_count, 4);
        assert_eq!(isolation.multiplicity_count, 5);
        assert!(isolation.unresolved.is_empty());
        let expected = [("-2/5", 1), ("1/3", 2), ("2/3", 1), ("7/5", 1)];
        assert_eq!(isolation.roots.len(), expected.len());
        for (root, (value, multiplicity)) in isolation.roots.iter().zip(expected) {
            let lo = ratio(&root.low).unwrap();
            let hi = ratio(&root.high).unwrap();
            let exact = ratio(value).unwrap();
            assert!(lo <= exact && exact <= hi);
            assert!(&hi - &lo <= ratio("1/1048576").unwrap());
            assert_eq!(root.multiplicity, multiplicity);
        }
        // The old traversal evaluated both endpoints of every popped tile
        // and both endpoints of its initial count. Count real calls to the
        // distinct-root sequence separately from certificate factor work.
        let previous = 2 * (popped + 1);
        assert_eq!(actual, 2 + (popped - 1) / 2);
        assert!(actual * 3 < previous);
        println!("sturm distinct endpoint evaluations: old={previous}, cached={actual}");
    }

    #[test]
    fn cached_isolation_keeps_closed_domain_roots_and_partial_budget_behavior() {
        let expr = parse("(x-1)*(x+1)*(2*x-1)^2")
            .unwrap()
            .expression()
            .unwrap();
        let (full, actual, popped) = isolate_counted(&expr, ["-1", "1"], "1/1024", 1024).unwrap();
        assert_eq!(full.distinct_count, 3);
        assert_eq!(full.multiplicity_count, 4);
        assert_eq!(
            full.roots,
            vec![
                ExactRoot {
                    low: "-1".into(),
                    high: "-1".into(),
                    multiplicity: 1,
                },
                ExactRoot {
                    low: "1/2".into(),
                    high: "1/2".into(),
                    multiplicity: 2,
                },
                ExactRoot {
                    low: "1".into(),
                    high: "1".into(),
                    multiplicity: 1,
                },
            ]
        );
        assert_eq!(actual, 2 + (popped - 1) / 2);
        let (partial, _, _) = isolate_counted(&expr, ["-1", "1"], "1/1024", 1).unwrap();
        assert_eq!(partial.processed, 1);
        assert_eq!(partial.distinct_count, 3);
        assert_eq!(partial.multiplicity_count, 4);
        assert_eq!(partial.roots.len(), 2);
        assert_eq!(partial.unresolved, [["0".to_string(), "1".to_string()]]);
    }
}

/// Exact unit-interval enclosure and its interval-Horner comparator.
/// Coefficients are ascending rational strings. Every rational operation
/// obeys the existing arithmetic budget; this is not an extrema solver.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct UnitRangeWitness {
    pub bernstein: Vec<String>,
    pub bounds: [String; 2],
    pub horner_bounds: [String; 2],
}

pub fn unit_range_witness(coefficients: &[&str]) -> Result<UnitRangeWitness> {
    if coefficients.len() > MAX_DEGREE + 1 {
        return Err(Issue::Budget);
    }
    let p = Polynomial::new(
        coefficients
            .iter()
            .map(|c| ratio(c))
            .collect::<Result<_>>()?,
    );
    let cs = if p.zero() {
        vec![Rational::zero()]
    } else {
        p.0
    };
    let n = cs.len() - 1;
    let mut bs = Vec::with_capacity(cs.len());
    for k in 0..=n {
        let mut weight = Rational::one();
        let mut value = Rational::zero();
        for (i, c) in cs.iter().take(k + 1).enumerate() {
            value = checked(value + checked(c * &weight)?)?;
            if i < k {
                weight = checked(weight * Rational::new((k - i).into(), (n - i).into()))?;
            }
        }
        bs.push(value);
    }
    // On [0,1], interval Horner's endpoints equal the extrema of
    // the coefficient prefix sums. Bernstein weights decrease with i.
    let mut prefixes = Vec::with_capacity(cs.len());
    let mut sum = Rational::zero();
    for c in cs {
        sum = checked(sum + c)?;
        prefixes.push(sum.clone());
    }
    let bounds = [
        bs.iter().min().unwrap().to_string(),
        bs.iter().max().unwrap().to_string(),
    ];
    let horner_bounds = [
        prefixes.iter().min().unwrap().to_string(),
        prefixes.iter().max().unwrap().to_string(),
    ];
    Ok(UnitRangeWitness {
        bernstein: bs.iter().map(ToString::to_string).collect(),
        bounds,
        horner_bounds,
    })
}

#[cfg(test)]
mod unit_range_tests {
    use super::*;

    #[test]
    fn exact_range_witness_improves_cancellation_and_respects_budget() {
        let w = unit_range_witness(&["0", "1", "-1"]).unwrap();
        assert_eq!(w.bernstein, ["0", "1/2", "0"]);
        assert_eq!(w.bounds, ["0", "1/2"]);
        assert_eq!(w.horner_bounds, ["0", "1"]);
        assert_eq!(unit_range_witness(&[]).unwrap().bounds, ["0", "0"]);
        assert_eq!(unit_range_witness(&["1/3"]).unwrap().bounds, ["1/3", "1/3"]);
        assert_eq!(unit_range_witness(&["1"; 34]), Err(Issue::Budget));
        assert!(unit_range_witness(&["1/0"]).is_err());
    }
}

/// Detached mathematical comparison: cheap coefficient sign variation versus
/// exact Sturm multiplicity count on an open rational interval. Neither the
/// ordinary isolation path nor any operational datasets are changed.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct OpenIntervalCountComparison {
    pub transformed: Vec<String>,
    pub variation_bound: usize,
    pub exact_multiplicity: usize,
    pub slack: usize,
}

pub fn open_interval_count_comparison(
    coefficients: &[&str],
    a: &str,
    b: &str,
) -> Result<OpenIntervalCountComparison> {
    if coefficients.len() > MAX_DEGREE + 1 {
        return Err(Issue::Budget);
    }
    let a = ratio(a)?;
    let b = ratio(b)?;
    let p = Polynomial::new(
        coefficients
            .iter()
            .map(|c| ratio(c))
            .collect::<Result<_>>()?,
    );
    if a >= b || p.zero() {
        return Err(Issue::Unsupported(
            "Expected nonzero polynomial and open interval",
        ));
    }
    let numerator = Polynomial::new(vec![a.clone(), b.clone()]);
    let denominator = Polynomial::new(vec![Rational::one(), Rational::one()]);
    let mut transformed = Polynomial::constant(p.0.last().unwrap().clone());
    let mut power = Polynomial::one();
    for c in p.0[..p.0.len() - 1].iter().rev() {
        power = power.product(&denominator)?;
        transformed = transformed
            .product(&numerator)?
            .sum(&power.scale(c)?, false)?;
    }
    let mut previous = Ordering::Equal;
    let mut bound = 0usize;
    for c in &transformed.0 {
        let sign = c.cmp(&Rational::zero());
        if sign == Ordering::Equal {
            continue;
        }
        if previous != Ordering::Equal && previous != sign {
            bound += 1;
        }
        previous = sign;
    }
    // Separate Sturm factorization and open interval counting. This is an
    // exact bounded computation, not a claim that a positive variation bound
    // alone proves existence.
    let (_, factors) = square_free(&p)?;
    let mut exact = 0usize;
    for (m, sequence) in factors {
        exact += m * open_count(&sequence, &a, &b)?;
    }
    let slack = bound.checked_sub(exact).ok_or(Issue::Range)?;
    if slack % 2 != 0 {
        return Err(Issue::Range);
    }
    Ok(OpenIntervalCountComparison {
        transformed: transformed.0.iter().map(ToString::to_string).collect(),
        variation_bound: bound,
        exact_multiplicity: exact,
        slack,
    })
}

#[cfg(test)]
mod interval_count_comparison_tests {
    use super::*;

    fn product(a: &[i64], b: &[i64]) -> Vec<i64> {
        let mut out = vec![0; a.len() + b.len() - 1];
        for (i, x) in a.iter().enumerate() {
            for (j, y) in b.iter().enumerate() {
                out[i + j] += x * y;
            }
        }
        out
    }

    #[test]
    fn exact_open_interval_sturm_comparison_has_even_slack_and_excludes_endpoints() {
        let example = open_interval_count_comparison(&["5", "4", "1"], "-4", "-1").unwrap();
        assert_eq!(example.transformed, ["5", "-2", "2"]);
        assert_eq!(
            (
                example.variation_bound,
                example.exact_multiplicity,
                example.slack
            ),
            (2, 0, 2)
        );
        let endpoint = open_interval_count_comparison(&["0", "-1", "1"], "0", "1").unwrap();
        assert_eq!(
            (endpoint.variation_bound, endpoint.exact_multiplicity),
            (0, 0)
        );
        for r in -2..=2 {
            for s in r..=2 {
                let base = product(&[-r, 1], &[-s, 1]);
                for q in [None, Some(-1), Some(0), Some(1)] {
                    let coeffs = if let Some(x) = q {
                        product(&base, &[x * x + 1, -2 * x, 1])
                    } else {
                        base.clone()
                    };
                    let text: Vec<_> = coeffs.iter().map(ToString::to_string).collect();
                    let refs: Vec<_> = text.iter().map(String::as_str).collect();
                    for a in -3..=3 {
                        for b in a + 1..=3 {
                            let exact = [r, s].into_iter().filter(|&x| a < x && x < b).count();
                            let result = open_interval_count_comparison(
                                &refs,
                                &a.to_string(),
                                &b.to_string(),
                            )
                            .unwrap();
                            assert_eq!(result.exact_multiplicity, exact);
                            assert!(result.variation_bound >= exact);
                            assert_eq!(result.slack % 2, 0);
                            if q.is_none() {
                                assert_eq!(result.slack, 0);
                            }
                        }
                    }
                }
            }
        }
        assert!(open_interval_count_comparison(&["0"], "-1", "1").is_err());
        assert!(open_interval_count_comparison(&["1"], "1", "1").is_err());
    }
}

/// Signed fixed-point enumerator: even permutations minus odd ones, grouped
/// by the number of fixed labels. This is the determinant of the matrix with
/// z on its diagonal and ones elsewhere: (z+n-1)(z-1)^(n-1).
/// Coefficients are in ascending powers; n=0 has the empty determinant 1.
pub fn signed_fixed_point_polynomial(n: usize) -> Option<Vec<i64>> {
    if n > MAX_DEGREE {
        return None;
    }
    let mut binomial = 1i64;
    let mut coefficients = Vec::with_capacity(n + 1);
    for k in 0..=n {
        let remaining = n - k;
        let signed = match remaining {
            0 => 1,
            r if r % 2 == 0 => 1 - r as i64,
            r => r as i64 - 1,
        };
        coefficients.push(binomial * signed);
        if k < n {
            binomial = binomial * (n - k) as i64 / (k + 1) as i64;
        }
    }
    Some(coefficients)
}

#[cfg(test)]
mod fixed_point_parity_tests {
    use super::*;

    fn visit(n: usize, prefix: &mut Vec<usize>, counts: &mut [i64], total: &mut usize) {
        if prefix.len() == n {
            let fixed = prefix.iter().enumerate().filter(|&(i, x)| i == *x).count();
            let inversions = prefix
                .iter()
                .enumerate()
                .map(|(i, x)| prefix[i + 1..].iter().filter(|&y| x > y).count())
                .sum::<usize>();
            counts[fixed] += if inversions % 2 == 0 { 1 } else { -1 };
            *total += 1;
            return;
        }
        for label in 0..n {
            if !prefix.contains(&label) {
                prefix.push(label);
                visit(n, prefix, counts, total);
                prefix.pop();
            }
        }
    }

    #[test]
    fn signed_fixed_point_polynomial_matches_46234_literal_permutations() {
        let mut total = 0;
        for n in 0..=8 {
            let mut literal = vec![0; n + 1];
            visit(n, &mut Vec::new(), &mut literal, &mut total);
            assert_eq!(signed_fixed_point_polynomial(n), Some(literal));
        }
        assert_eq!(total, 46_234);
        let hard = signed_fixed_point_polynomial(20).unwrap();
        assert_eq!(hard[4], -72_675);
        assert_eq!(hard[19], 0);
        assert_eq!(hard[20], 1);
        assert_eq!(hard.iter().sum::<i64>(), 0);
        assert_eq!(signed_fixed_point_polynomial(33), None);
    }
}

/// Exact parity split of the number of peaks in nonnegative balanced words.
/// Evaluating the Narayana polynomial at -1 gives 0 at positive even size,
/// or (-1)^((n+1)/2) times Catalan((n-1)/2) at odd size.
pub fn dyck_peak_parity_counts(size: usize) -> Option<(u64, u64)> {
    if size > MAX_DEGREE {
        return None;
    }
    fn catalan(n: usize) -> i128 {
        (0..n).fold(1, |c, k| c * 2 * (2 * k as i128 + 1) / (k as i128 + 2))
    }
    let total = catalan(size);
    let signed = if size == 0 {
        1
    } else if size % 2 == 0 {
        0
    } else {
        let half = (size - 1) / 2;
        if half % 2 == 0 {
            -catalan(half)
        } else {
            catalan(half)
        }
    };
    Some((((total + signed) / 2) as u64, ((total - signed) / 2) as u64))
}

#[cfg(test)]
mod dyck_peak_parity_tests {
    use super::*;

    fn visit(n: usize, up: usize, down: usize, word: &mut Vec<i8>, counts: &mut [u64; 2]) {
        if up == n && down == n {
            let peaks = word.windows(2).filter(|w| w[0] == 1 && w[1] == -1).count();
            counts[peaks % 2] += 1;
            return;
        }
        if up < n {
            word.push(1);
            visit(n, up + 1, down, word, counts);
            word.pop();
        }
        if down < up {
            word.push(-1);
            visit(n, up, down + 1, word, counts);
            word.pop();
        }
    }

    #[test]
    fn dyck_peak_parity_matches_2056_literal_balanced_words() {
        let mut total = 0;
        for n in 0..=8 {
            let mut literal = [0; 2];
            visit(n, 0, 0, &mut Vec::new(), &mut literal);
            assert_eq!(dyck_peak_parity_counts(n), Some((literal[0], literal[1])));
            total += literal[0] + literal[1];
        }
        assert_eq!(total, 2_056);
        assert_eq!(
            dyck_peak_parity_counts(20),
            Some((3_282_060_210, 3_282_060_210))
        );
        assert_eq!(
            dyck_peak_parity_counts(21),
            Some((12_233_125_112, 12_233_141_908))
        );
        assert_eq!(dyck_peak_parity_counts(33), None);
    }
}

#[cfg(test)]
mod sparse_product_tests {
    use super::*;

    fn literal(a: &Polynomial, b: &Polynomial) -> Polynomial {
        if a.zero() || b.zero() {
            return Polynomial::new(vec![]);
        }
        let mut out = vec![Rational::zero(); a.0.len() + b.0.len() - 1];
        for (i, x) in a.0.iter().enumerate() {
            for (j, y) in b.0.iter().enumerate() {
                out[i + j] += x * y;
            }
        }
        Polynomial::new(out)
    }

    #[test]
    fn sparse_products_preserve_exact_coefficients_and_degree_budget() {
        let mut state = 2512_u32;
        let mut next = |bound: u32| {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            (state >> 8) % bound
        };
        let mut old_products = 0;
        let mut new_products = 0;
        for _ in 0..512 {
            let n = (1 + next(17)) as usize;
            let m = (1 + next(17)) as usize;
            let mut coeffs = |size| {
                (0..size)
                    .map(|_| {
                        if next(3) != 0 {
                            Rational::zero()
                        } else {
                            Rational::from_integer((i64::from(next(21)) - 10).into())
                        }
                    })
                    .collect::<Vec<_>>()
            };
            let mut a = coeffs(n);
            let mut b = coeffs(m);
            a[n - 1] = Rational::one();
            b[m - 1] = -Rational::one();
            let a = Polynomial::new(a);
            let b = Polynomial::new(b);
            let (actual, count) = a.product_counted(&b).unwrap();
            let expected = literal(&a, &b);
            assert_eq!(actual, expected);
            assert_eq!(a.product(&b).unwrap(), expected);
            old_products += n * m;
            new_products += count;
        }
        assert_eq!((old_products, new_products), (41_027, 6_075));

        let mut a = vec![Rational::zero(); 17];
        a[0] = ratio("1/3").unwrap();
        a[16] = ratio("2/5").unwrap();
        let a = Polynomial::new(a);
        let (square, count) = a.product_counted(&a).unwrap();
        assert_eq!(count, 4);
        assert_eq!(square.0[0], ratio("1/9").unwrap());
        assert_eq!(square.0[16], ratio("4/15").unwrap());
        assert_eq!(square.0[32], ratio("4/25").unwrap());
        assert_eq!(square, literal(&a, &a));
        assert!(square.product(&a).is_err());
        assert_eq!(a.product_counted(&Polynomial::new(vec![])).unwrap().1, 0);
        println!("sparse exact products: literal={old_products}, retained={new_products}");
    }
}
