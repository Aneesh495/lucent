use num_traits::{One, Zero};
use serde::Serialize;

use crate::{
    exact::Rational,
    interval::{Interval, Issue, Result},
    mp::Unary,
};

#[derive(Debug, Serialize)]
pub struct Quantile {
    pub enclosure: Option<[f64; 2]>,
    pub limit: Option<&'static str>,
    pub precision: u32,
    pub target_met: bool,
    pub iterations: usize,
}

pub fn normal_quantile(
    probability: &Rational,
    mut bits: u32,
    max_bits: u32,
    tolerance: f64,
    budget: usize,
) -> Result<Quantile> {
    let one = Rational::one();
    let half = Rational::new(1.into(), 2.into());
    if probability < &Rational::zero()
        || probability > &one
        || !tolerance.is_finite()
        || tolerance <= 0.0
        || !(53..=512).contains(&bits)
        || !(bits..=512).contains(&max_bits)
    {
        return Err(Issue::Unsupported(
            "Invalid probability, precision or tolerance",
        ));
    }
    if probability.is_zero() || probability.is_one() {
        return Ok(Quantile {
            enclosure: None,
            limit: Some(if probability.is_zero() {
                "-infinity"
            } else {
                "+infinity"
            }),
            precision: bits,
            target_met: true,
            iterations: 0,
        });
    }
    if probability == &half {
        return Ok(Quantile {
            enclosure: Some([0.0, 0.0]),
            limit: None,
            precision: bits,
            target_met: true,
            iterations: 0,
        });
    }
    let negative = probability < &half;
    let tail = if negative {
        probability.clone()
    } else {
        one - probability
    };
    let text = tail.to_string();
    let compare = |x, bits| -> Result<Option<std::cmp::Ordering>> {
        let two = Interval::point(2.0, bits)?;
        let scale = two.unary(Unary::Sqrt)?;
        let survival = Interval::point(x, bits)?
            .div(&scale)?
            .unary(Unary::Erfc)?
            .div(&two)?;
        Ok(survival.sub(&Interval::ratio(&text, bits)?)?.sign())
    };
    let mut lo = 0.0;
    let mut hi = 1.0;
    let mut iterations = 0;
    use std::cmp::Ordering::{Equal, Greater, Less};
    // A bracket comparison is a real directed numerical evaluation, even
    // when the initial endpoint already encloses the quantile.  Share one
    // work limit across bracketing, precision retries and refinement.
    let limit = budget.min(256);
    loop {
        if iterations >= limit || hi > 256.0 {
            return Err(Issue::Split(
                "A finite quantile bracket could not be established",
            ));
        }
        iterations += 1;
        match compare(hi, bits)? {
            Some(Less) | Some(Equal) => break,
            None if bits < max_bits => bits = (2 * bits).min(max_bits),
            _ => hi *= 2.0,
        }
    }
    while hi - lo > tolerance * hi.max(1.0) && iterations < limit {
        let middle = lo.midpoint(hi);
        if middle == lo || middle == hi {
            break;
        }
        iterations += 1;
        match compare(middle, bits)? {
            Some(Less) => hi = middle,
            Some(Greater) => lo = middle,
            Some(Equal) => {
                lo = middle;
                hi = middle;
                break;
            }
            None if bits < max_bits => bits = (2 * bits).min(max_bits),
            None => break,
        }
    }
    Ok(Quantile {
        enclosure: Some(if negative { [-hi, -lo] } else { [lo, hi] }),
        limit: None,
        precision: bits,
        target_met: hi - lo <= tolerance * hi.max(1.0),
        iterations,
    })
}

#[derive(Serialize, Debug)]
pub struct ProbabilityPoint {
    pub expected: [f64; 2],
    pub observed: f64,
}

pub fn normal_plot(
    mut samples: Vec<f64>,
    bits: u32,
    max_bits: u32,
    tolerance: f64,
) -> Result<Vec<ProbabilityPoint>> {
    if !(3..=512).contains(&samples.len()) || samples.iter().any(|x| !x.is_finite()) {
        return Err(Issue::Unsupported(
            "Probability plot requires 3 through 512 finite samples",
        ));
    }
    samples.sort_by(f64::total_cmp);
    let denominator = 8 * samples.len() + 2;
    samples
        .into_iter()
        .enumerate()
        .map(|(i, observed)| {
            let numerator = 8 * (i + 1) - 3;
            let p = Rational::new(numerator.into(), denominator.into());
            let result = normal_quantile(&p, bits, max_bits, tolerance, 160)?;
            Ok(ProbabilityPoint {
                expected: result.enclosure.ok_or(Issue::Range)?,
                observed,
            })
        })
        .collect()
}

/// An exact finite witness of whether two proposed equality periods
/// force their greatest common divisor period. This is a mathematical
/// study of abstract symbols, not a prediction of an unseen series.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeriodImplication {
    pub gcd: usize,
    pub counterexample: Option<Vec<u8>>,
}

pub fn finite_period_implication(length: usize, p: usize, q: usize) -> Result<PeriodImplication> {
    if length == 0 || length > 4096 || p == 0 || q == 0 || p > length || q > length {
        return Err(Issue::Range);
    }
    let (mut a, mut b) = (p, q);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    let mut parent: Vec<_> = (0..length).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            let next = parent[i];
            parent[i] = parent[next];
            i = next;
        }
        i
    }
    for step in [p, q] {
        for i in 0..length - step {
            let a = root(&mut parent, i);
            let b = root(&mut parent, i + step);
            if a != b {
                parent[a.max(b)] = a.min(b);
            }
        }
    }
    for i in 0..length - a {
        let left = root(&mut parent, i);
        let right = root(&mut parent, i + a);
        if left != right {
            let symbols = (0..length)
                .map(|j| u8::from(root(&mut parent, j) == right))
                .collect();
            return Ok(PeriodImplication {
                gcd: a,
                counterexample: Some(symbols),
            });
        }
    }
    Ok(PeriodImplication {
        gcd: a,
        counterexample: None,
    })
}

/// Exact coordinate marginals of abstract bounded integer tuples whose
/// sum is fixed. Each row counts completions at one possible digit value.
/// This is a finite mathematical study, not a distribution fitted to data.
pub fn bounded_digit_marginals(caps: &[u8], total: usize) -> Result<Vec<Vec<u64>>> {
    if caps.len() > 12
        || caps.iter().any(|&c| c > 8)
        || total > caps.iter().map(|&c| usize::from(c)).sum()
    {
        return Err(Issue::Range);
    }
    let mut rows = Vec::with_capacity(caps.len());
    for (skip, &omitted) in caps.iter().enumerate() {
        let mut old = vec![1_u64];
        for (i, &cap) in caps.iter().enumerate() {
            if i == skip {
                continue;
            }
            let cap = usize::from(cap);
            let mut next = vec![0; old.len() + cap];
            let mut window = 0_u64;
            for (j, cell) in next.iter_mut().enumerate() {
                window += old.get(j).copied().unwrap_or(0);
                if j > cap {
                    window -= old[j - cap - 1];
                }
                *cell = window;
            }
            old = next;
        }
        rows.push(
            (0..=usize::from(omitted))
                .map(|digit| {
                    total
                        .checked_sub(digit)
                        .and_then(|s| old.get(s))
                        .copied()
                        .unwrap_or(0)
                })
                .collect(),
        );
    }
    Ok(rows)
}

#[cfg(test)]
mod bounded_marginal_tests {
    use super::*;

    fn words(caps: &[u8]) -> Vec<Vec<u8>> {
        if let Some((&first, rest)) = caps.split_first() {
            let tails = words(rest);
            let mut out = Vec::new();
            for digit in 0..=first {
                for tail in &tails {
                    let mut word = vec![digit];
                    word.extend(tail);
                    out.push(word);
                }
            }
            out
        } else {
            vec![vec![]]
        }
    }

    #[test]
    fn bounded_digit_marginals_match_literal_conditioned_coordinates() {
        for n in 0..=4 {
            for caps in words(&vec![3; n]) {
                let literal = words(&caps);
                let limit = caps.iter().map(|&c| usize::from(c)).sum();
                for total in 0..=limit {
                    let mut expected: Vec<Vec<u64>> =
                        caps.iter().map(|&c| vec![0; usize::from(c) + 1]).collect();
                    for word in &literal {
                        if word.iter().map(|&d| usize::from(d)).sum::<usize>() == total {
                            for (row, &digit) in expected.iter_mut().zip(word) {
                                row[usize::from(digit)] += 1;
                            }
                        }
                    }
                    assert_eq!(bounded_digit_marginals(&caps, total).unwrap(), expected);
                }
            }
        }
        let hard = bounded_digit_marginals(&[8; 12], 48).unwrap();
        for row in &hard {
            assert_eq!(
                row,
                &vec![
                    1299917322, 1360080117, 1404686547, 1432123407, 1441383219, 1432123407,
                    1404686547, 1360080117, 1299917322,
                ]
            );
            assert_eq!(row.iter().sum::<u64>(), 12434998005);
        }
        assert!(bounded_digit_marginals(&[9], 1).is_err());
        assert!(bounded_digit_marginals(&[1], 2).is_err());
    }
}
