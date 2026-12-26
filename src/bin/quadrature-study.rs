//! Offline entrypoint for the standalone exact rational quadrature study.

use std::fs::File;
use std::io::Read;

use lucent::exact::Rational;
use lucent::exact_quadrature::ExactQuadrature;
use lucent::exact_quadrature_certificate::QuadratureCertificate;
use lucent::exact_quadrature_codec::{decode, encode, parse_ratio, ratio_text};
use lucent::exact_quadrature_composite::composite_rule;

fn ratios(text: &str, limit: usize) -> Option<Vec<Rational>> {
    let terms = text.split(',').collect::<Vec<_>>();
    if terms.is_empty() || terms.len() > limit {
        return None;
    }
    terms.into_iter().map(parse_ratio).collect()
}

fn read_certificate(path: &str) -> Result<QuadratureCertificate, String> {
    let file = File::open(path).map_err(|_| "cannot open certificate")?;
    if !file
        .metadata()
        .map_err(|_| "cannot stat certificate")?
        .is_file()
    {
        return Err("expected a regular certificate file".into());
    }
    let mut text = String::new();
    file.take(65_537)
        .read_to_string(&mut text)
        .map_err(|_| "cannot read certificate")?;
    decode(&text).ok_or_else(|| "invalid quadrature certificate".into())
}

fn run(args: &[String]) -> Result<String, String> {
    match args {
        [command, nodes] if command == "rule" => {
            let nodes = ratios(nodes, 8).ok_or("expected canonical rational nodes")?;
            let rule = ExactQuadrature::new(nodes).ok_or("invalid unit-interval rule")?;
            let c = QuadratureCertificate::from_rule(&rule).ok_or("no degree witness")?;
            encode(&c).ok_or_else(|| "certificate outside codec bounds".into())
        }
        [command, path] if command == "verify" => {
            let c = read_certificate(path)?;
            Ok(format!(
                "verified=true\ndegree={}\nwitness_degree={}\nresidual={}\nnonnegative={}\n",
                c.degree,
                c.witness_degree,
                ratio_text(&c.witness_residual),
                c.nonnegative_weights
            ))
        }
        [command, path, panels, degree] if command == "composite" => {
            let c = read_certificate(path)?;
            let rule = ExactQuadrature::new(c.nodes).ok_or("invalid unit-interval rule")?;
            if rule.weights() != c.weights.as_slice() {
                return Err("unit rule weights differ from certificate".into());
            }
            let boundaries = ratios(panels, 9).ok_or("invalid rational boundaries")?;
            let degree = degree.parse::<usize>().map_err(|_| "invalid degree")?;
            let composite = composite_rule(&rule, &boundaries).ok_or("invalid composite rule")?;
            let left = boundaries.first().ok_or("missing boundary")?;
            let right = boundaries.last().ok_or("missing boundary")?;
            let residual = composite
                .moment_residual(left, right, degree)
                .ok_or("moment outside study bounds")?;
            Ok(format!(
                "nodes={}\ndegree={}\nresidual={}\n",
                composite.nodes.len(),
                degree,
                ratio_text(&residual)
            ))
        }
        _ => Err(
            "usage: quadrature-study rule NODES | verify FILE | composite FILE PANELS DEGREE"
                .into(),
        ),
    }
}

fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    match run(&args) {
        Ok(report) => print!("{report}"),
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    }
}
