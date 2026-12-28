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
    pub target_met: bool,
    pub precision: u32,
    pub iterations: usize,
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
    let count = samples.len();
    let denominator = 8 * count + 2;
    let mut points = Vec::<ProbabilityPoint>::with_capacity(count);
    // Blom plotting positions are exact complementary rationals:
    // p_i + p_(n-1-i) = 1. normal_quantile evaluates the same positive
    // survival tail for both, so reflect its certified enclosure rather
    // than repeating directed multiprecision comparisons.
    for (i, observed) in samples.into_iter().enumerate() {
        let point = if i < count.div_ceil(2) {
            let numerator = 8 * (i + 1) - 3;
            let p = Rational::new(numerator.into(), denominator.into());
            let result = normal_quantile(&p, bits, max_bits, tolerance, 160)?;
            ProbabilityPoint {
                expected: result.enclosure.ok_or(Issue::Range)?,
                observed,
                target_met: result.target_met,
                precision: result.precision,
                iterations: result.iterations,
            }
        } else {
            let reflected = &points[count - 1 - i];
            ProbabilityPoint {
                expected: [-reflected.expected[1], -reflected.expected[0]],
                observed,
                target_met: reflected.target_met,
                precision: reflected.precision,
                // Report the source enclosure's directed work on both
                // points, not an independently executed second search.
                iterations: reflected.iterations,
            }
        };
        points.push(point);
    }
    Ok(points)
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

/// Exact moments of occupied-label and singleton-label counts in finite
/// artificial allocations. No observed data or independence approximation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OccupancyMoments {
    pub occupied_mean: Rational,
    pub singleton_mean: Rational,
    pub occupied_variance: Rational,
    pub singleton_variance: Rational,
    pub covariance: Rational,
}

pub fn occupancy_moments(positions: u32, labels: u32) -> Result<OccupancyMoments> {
    if positions > 30 || !(1..=12).contains(&labels) {
        return Err(Issue::Range);
    }
    let m = u128::from(labels);
    let n = u128::from(positions);
    let total = m.pow(positions);
    let absent = (m - 1).pow(positions);
    let occupied = m * (total - absent);
    let singleton = if positions == 0 {
        0
    } else {
        m * n * (m - 1).pow(positions - 1)
    };
    // Distinct-label indicator products count ordered pairs. Compute the
    // two-empty inclusion-exclusion difference without unsigned underflow.
    let occupied_pairs = if labels > 1 {
        m * (m - 1) * ((total - absent) - (absent - (m - 2).pow(positions)))
    } else {
        0
    };
    let singleton_pairs = if labels > 1 && positions > 1 {
        m * (m - 1) * n * (n - 1) * (m - 2).pow(positions - 2)
    } else {
        0
    };
    let mixed_pairs = if labels > 1 && positions > 0 {
        m * (m - 1) * n * ((m - 1).pow(positions - 1) - (m - 2).pow(positions - 1))
    } else {
        0
    };
    // Each unnormalized sum fits u128 under the declared caps. Rational
    // multiplication uses arbitrary integers for the squared population.
    let normalized = |mass: u128| Rational::new(mass.into(), total.into());
    let occupied_mean = normalized(occupied);
    let singleton_mean = normalized(singleton);
    Ok(OccupancyMoments {
        occupied_variance: normalized(occupied + occupied_pairs) - &occupied_mean * &occupied_mean,
        singleton_variance: normalized(singleton + singleton_pairs)
            - &singleton_mean * &singleton_mean,
        covariance: normalized(singleton + mixed_pairs) - &occupied_mean * &singleton_mean,
        occupied_mean,
        singleton_mean,
    })
}

#[cfg(test)]
mod occupancy_moment_tests {
    use super::*;

    #[test]
    fn exact_indicator_moments_match_123044_literal_allocations() {
        let mut words = 0;
        for m in 1u32..=5 {
            for n in 0u32..=7 {
                let total = u128::from(m.pow(n));
                let (mut k, mut s, mut kk, mut ss, mut ks) = (0, 0, 0, 0, 0);
                for mut code in 0..m.pow(n) {
                    let mut counts = vec![0; m as usize];
                    for _ in 0..n {
                        counts[(code % m) as usize] += 1;
                        code /= m;
                    }
                    let occupied = counts.iter().filter(|&&x| x != 0).count() as u128;
                    let singleton = counts.iter().filter(|&&x| x == 1).count() as u128;
                    k += occupied;
                    s += singleton;
                    kk += occupied * occupied;
                    ss += singleton * singleton;
                    ks += occupied * singleton;
                    words += 1;
                }
                let ratio = |x: u128| Rational::new(x.into(), total.into());
                let a = ratio(k);
                let b = ratio(s);
                assert_eq!(
                    occupancy_moments(n, m).unwrap(),
                    OccupancyMoments {
                        occupied_variance: ratio(kk) - &a * &a,
                        singleton_variance: ratio(ss) - &b * &b,
                        covariance: ratio(ks) - &a * &b,
                        occupied_mean: a,
                        singleton_mean: b,
                    }
                );
            }
        }
        assert_eq!(words, 123044);
        let hard = occupancy_moments(30, 12).unwrap();
        assert_eq!(
            hard.covariance.to_string(),
            "29603268087871308269435341591027079381381097757590040282703455/65217030501350446053023511337940394156411069213318034577424384"
        );
        assert!(occupancy_moments(31, 12).is_err());
        assert!(occupancy_moments(0, 0).is_err());
        assert!(occupancy_moments(0, 13).is_err());
    }
}

/// Exact population, mean area and population variance for artificial
/// rectangular partitions conditioned on the side of their largest square.
/// The two remaining rectangles correspond to uniform fixed-size subsets;
/// the subset-sum variance is d*(n-d)*(n+1)/12. No histogram or real data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DurfeeAreaMoments {
    pub population: u128,
    pub mean: Rational,
    pub variance: Rational,
}

pub fn durfee_area_moments(rows: u32, columns: u32, side: u32) -> Result<DurfeeAreaMoments> {
    if rows > 20 || columns > 20 || side > rows.min(columns) {
        return Err(Issue::Range);
    }
    fn choose(n: u32, k: u32) -> u128 {
        (1..=k.min(n - k)).fold(1, |a, i| a * u128::from(n + 1 - i) / u128::from(i))
    }
    let variance_numerator =
        side * (rows - side) * (rows + 1) + side * (columns - side) * (columns + 1);
    Ok(DurfeeAreaMoments {
        population: choose(rows, side) * choose(columns, side),
        mean: Rational::new((side * (rows + columns)).into(), 2.into()),
        variance: Rational::new(variance_numerator.into(), 12.into()),
    })
}

#[cfg(test)]
mod durfee_area_moment_tests {
    use super::*;

    fn literal(
        remaining: u32,
        maximum: u32,
        index: u32,
        area: u32,
        side: usize,
        totals: &mut [(u128, u128, u128)],
    ) {
        if remaining == 0 {
            let x = u128::from(area);
            totals[side].0 += 1;
            totals[side].1 += x;
            totals[side].2 += x * x;
        } else {
            for part in 0..=maximum {
                literal(
                    remaining - 1,
                    part,
                    index + 1,
                    area + part,
                    side + usize::from(part >= index),
                    totals,
                );
            }
        }
    }

    #[test]
    fn exact_durfee_moments_match_3431_literal_partitions() {
        let mut total_partitions = 0;
        let mut controls = 0;
        for rows in 0u32..=6 {
            for columns in 0u32..=6 {
                let mut totals = vec![(0, 0, 0); rows.min(columns) as usize + 1];
                literal(rows, columns, 1, 0, 0, &mut totals);
                for (side, &(mass, sum, sum_sq)) in totals.iter().enumerate() {
                    let mean = Rational::new(sum.into(), mass.into());
                    let second = Rational::new(sum_sq.into(), mass.into());
                    assert_eq!(
                        durfee_area_moments(rows, columns, side as u32).unwrap(),
                        DurfeeAreaMoments {
                            population: mass,
                            variance: second - &mean * &mean,
                            mean,
                        }
                    );
                    controls += 1;
                    total_partitions += mass;
                }
            }
        }
        assert_eq!((controls, total_partitions), (140, 3431));
        let hard = durfee_area_moments(20, 20, 10).unwrap();
        assert_eq!(hard.population, 34_134_779_536);
        assert_eq!(hard.mean, Rational::from_integer(200.into()));
        assert_eq!(hard.variance, Rational::from_integer(350.into()));
        assert!(durfee_area_moments(2, 3, 3).is_err());
        assert!(durfee_area_moments(21, 0, 0).is_err());
    }
}
