use lucent::{exact::ratio, floating, statistics};

#[test]
fn pivoted_qr_and_jacobi_svd_match_simple_linear_models() {
    let a = [vec![1.0, 1.0], vec![0.0, 1.0], vec![1.0, 0.0]];
    let qr = floating::qr(&a, Some(&[5.0, 3.0, 2.0])).unwrap();
    let x = qr.solution.unwrap();
    assert!((x[0] - 2.0).abs() < 1e-12 && (x[1] - 3.0).abs() < 1e-12);
    assert!(qr.residual_norm.unwrap() < 1e-12);
    let svd = floating::svd(&a).unwrap();
    assert_eq!(svd.rank, 2);
    assert!(svd.converged);
    assert!(svd.relative_residual < 1e-12);
    assert!((svd.singular_values[0] - 3.0_f64.sqrt()).abs() < 1e-12);
    assert!((svd.singular_values[1] - 1.0).abs() < 1e-12);
    let deficient = floating::svd(&[vec![2.0, 4.0], vec![1.0, 2.0]]).unwrap();
    assert_eq!(deficient.rank, 1);
    assert!(deficient.condition.is_none());
}

#[test]
fn regression_keeps_residuals_and_uncertainty_visible() {
    let points = [[0.0, 0.9], [1.0, 3.2], [2.0, 4.8], [3.0, 7.2], [4.0, 8.9]];
    let fit = floating::regress(&points, 1).unwrap();
    let weights = fit.coefficients.unwrap();
    assert!((weights[0] - 5.0).abs() < 1e-12 && (weights[1] - 4.0).abs() < 1e-12);
    assert_eq!(fit.degrees_of_freedom, 3);
    assert!(fit.residual_norm.unwrap() > 0.0);
    assert!(fit.coefficient_std_error.unwrap().iter().all(|s| *s > 0.0));
    assert!((fit.points.iter().map(|p| p.residual).sum::<f64>()).abs() < 1e-12);
}

#[test]
fn quantile_uses_the_small_tail_and_reports_endpoint_limits() {
    let p = ratio("1/1000000000000").unwrap();
    let q = statistics::normal_quantile(&p, 96, 384, 1e-13, 1024).unwrap();
    let [a, b] = q.enclosure.unwrap();
    assert!(a <= -7.034483825301131 && -7.034483825301131 <= b);
    assert!(q.target_met);
    let near_one =
        statistics::normal_quantile(&(ratio("1").unwrap() - p), 96, 384, 1e-13, 1024).unwrap();
    assert_eq!(near_one.enclosure.unwrap(), [-b, -a]);
    let endpoint = statistics::normal_quantile(&ratio("1").unwrap(), 96, 384, 1e-13, 1024).unwrap();
    assert_eq!(endpoint.limit, Some("+infinity"));
}

#[test]
fn regression_keeps_distinct_subnormal_abscissas() {
    let tiny = f64::from_bits(1);
    let fit = floating::regress(&[[0.0, 1.0], [tiny, 3.0], [0.0, 1.0]], 1).unwrap();
    assert_eq!(fit.rank, 2);
    assert_eq!(fit.scale, tiny);
    assert!(fit.residual_norm.unwrap() < 1e-12);
}

#[test]
fn finite_period_implication_witness_matches_literal_words() {
    let has_period = |xs: &[u8], p| (0..xs.len() - p).all(|i| xs[i] == xs[i + p]);
    let mut failures = 0;
    for n in 1..=12 {
        for p in 1..=n {
            for q in p..=n {
                let report = statistics::finite_period_implication(n, p, q).unwrap();
                let literal_counterexample = (0..1usize << n).any(|mask| {
                    let xs: Vec<_> = (0..n).map(|i| ((mask >> i) & 1) as u8).collect();
                    has_period(&xs, p) && has_period(&xs, q) && !has_period(&xs, report.gcd)
                });
                assert_eq!(report.counterexample.is_some(), literal_counterexample);
                if let Some(xs) = report.counterexample {
                    failures += 1;
                    assert!(has_period(&xs, p) && has_period(&xs, q));
                    assert!(!has_period(&xs, report.gcd));
                    assert!(n < p + q - report.gcd);
                }
            }
        }
    }
    assert_eq!(failures, 103);
    assert!(
        statistics::finite_period_implication(5, 3, 4)
            .unwrap()
            .counterexample
            .is_some()
    );
    assert!(
        statistics::finite_period_implication(6, 3, 4)
            .unwrap()
            .counterexample
            .is_none()
    );
    assert!(statistics::finite_period_implication(0, 1, 2).is_err());
}

#[test]
fn regression_constant_responses_have_no_r_squared() {
    for y in [0.1, -0.1, 1e90, -1e90, f64::from_bits(1)] {
        for n in [3, 5, 7, 11] {
            let points: Vec<_> = (0..n).map(|i| [i as f64, y]).collect();
            for degree in [0, 1] {
                let fit = floating::regress(&points, degree).unwrap();
                assert_eq!(fit.r_squared, None, "constant {y}, n={n}, degree={degree}");
            }
        }
    }
    let fit = floating::regress(&[[0.0, 0.0], [1.0, 1.0], [2.0, 2.0]], 1).unwrap();
    assert!((fit.r_squared.unwrap() - 1.0).abs() < 1e-12);
}

#[test]
fn quantile_budget_counts_bracket_and_rejects_invalid_precision_even_at_limits() {
    let p = ratio("1/4").unwrap();
    assert!(statistics::normal_quantile(&p, 96, 384, 1.0, 0).is_err());
    let bounded = statistics::normal_quantile(&p, 96, 384, 1.0, 1).unwrap();
    assert_eq!(bounded.iterations, 1);
    assert_eq!(bounded.enclosure, Some([-1.0, -0.0]));
    assert!(bounded.target_met);
    let narrow = statistics::normal_quantile(&p, 96, 384, 1e-12, 1).unwrap();
    assert_eq!(narrow.iterations, 1);
    assert!(!narrow.target_met);
    assert!(statistics::normal_quantile(&ratio("1/1000").unwrap(), 96, 384, 1.0, 1).is_err());
    for p in ["0", "1/2", "1"] {
        let exact = ratio(p).unwrap();
        assert!(statistics::normal_quantile(&exact, 52, 384, 1.0, 0).is_err());
        assert!(statistics::normal_quantile(&exact, 96, 53, 1.0, 0).is_err());
        assert!(statistics::normal_quantile(&exact, 96, 513, 1.0, 0).is_err());
        let result = statistics::normal_quantile(&exact, 96, 384, 1.0, 0).unwrap();
        assert_eq!(result.iterations, 0);
        assert!(result.target_met);
    }
}

#[test]
fn probability_plot_exposes_each_quantile_target_status() {
    let data = statistics::normal_plot(vec![1.0, 2.0, 3.0], 96, 384, f64::from_bits(1)).unwrap();
    let json = serde_json::to_value(&data).unwrap();
    let points = json.as_array().unwrap();
    assert_eq!(points[0]["target_met"], false);
    assert_eq!(points[1]["target_met"], true);
    assert_eq!(points[2]["target_met"], false);
    assert_eq!(points[1]["iterations"], 0);
    assert_eq!(points[1]["precision"], 96);
    let ordinary =
        serde_json::to_value(statistics::normal_plot(vec![1.0, 2.0, 3.0], 96, 384, 1e-8).unwrap())
            .unwrap();
    assert!(
        ordinary
            .as_array()
            .unwrap()
            .iter()
            .all(|p| p["target_met"].as_bool() == Some(true))
    );
}

#[test]
fn normal_plot_reflects_exact_complementary_enclosures() {
    use std::io::Write;
    use std::time::Instant;
    for n in [3usize, 4, 9, 16, 64, 127] {
        let mut observed: Vec<_> = (0..n).map(|i| ((i * 37) % n) as f64 / 3.0).collect();
        observed.sort_by(f64::total_cmp);
        let mut direct_times = Vec::new();
        let mut reflected_times = Vec::new();
        for rep in 0..3 {
            let direct = || {
                (0..n)
                    .map(|i| {
                        let p = lucent::exact::Rational::new(
                            (8 * (i + 1) - 3).into(),
                            (8 * n + 2).into(),
                        );
                        statistics::normal_quantile(&p, 96, 384, 1e-10, 160).unwrap()
                    })
                    .collect::<Vec<_>>()
            };
            let reflected = || statistics::normal_plot(observed.clone(), 96, 384, 1e-10).unwrap();
            let (literal, plot, base_elapsed, optimized_elapsed) = if rep % 2 == 0 {
                let start = Instant::now();
                let literal = direct();
                let d = start.elapsed();
                let start = Instant::now();
                let plot = reflected();
                let p = start.elapsed();
                (literal, plot, d, p)
            } else {
                let start = Instant::now();
                let plot = reflected();
                let p = start.elapsed();
                let start = Instant::now();
                let literal = direct();
                let d = start.elapsed();
                (literal, plot, d, p)
            };
            for ((actual, reference), &sample) in plot.iter().zip(&literal).zip(&observed) {
                assert_eq!(
                    actual.expected.map(f64::to_bits),
                    reference.enclosure.unwrap().map(f64::to_bits)
                );
                assert_eq!(actual.observed.to_bits(), sample.to_bits());
                assert_eq!(
                    (actual.target_met, actual.precision, actual.iterations),
                    (
                        reference.target_met,
                        reference.precision,
                        reference.iterations
                    )
                );
            }
            direct_times.push(base_elapsed.as_secs_f64() * 1000.0);
            reflected_times.push(optimized_elapsed.as_secs_f64() * 1000.0);
        }
        direct_times.sort_by(f64::total_cmp);
        reflected_times.sort_by(f64::total_cmp);
        if n >= 64 {
            writeln!(&mut std::io::stderr(), "normal plot {n} points: independent median {:.3} ms, reflected median {:.3} ms; bit-identical", direct_times[1], reflected_times[1]).unwrap();
        }
    }
}

#[test]
fn qr_preserves_subnormal_rhs_during_householder_transformation() {
    let tiny = f64::from_bits(1);
    for n in [2, 3, 7] {
        for factor in [1.0, 2.0, -3.0] {
            let matrix = vec![vec![tiny]; n];
            let rhs = vec![factor * tiny; n];
            let fit = floating::qr(&matrix, Some(&rhs)).unwrap();
            assert_eq!(fit.rank, 1);
            assert!(
                (fit.solution.unwrap()[0] - factor).abs() < 1e-12,
                "n={n} factor={factor}"
            );
            assert_eq!(fit.residual_norm, Some(0.0));
        }
    }
    let normal = floating::qr(&[vec![2.0], vec![2.0]], Some(&[6.0, 6.0])).unwrap();
    assert!((normal.solution.unwrap()[0] - 3.0).abs() < 1e-12);
}
