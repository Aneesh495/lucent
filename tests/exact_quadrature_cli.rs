use std::process::Command;

const FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/examples/quadrature-simpson.cert"
);

fn invoke(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_quadrature-study"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn actual_offline_entrypoint_roundtrips_and_evaluates_signed_panels() {
    let generated = invoke(&["rule", "0/1,1/2,1/1"]);
    assert!(generated.status.success());
    assert_eq!(generated.stdout, std::fs::read(FIXTURE).unwrap());

    let verified = invoke(&["verify", FIXTURE]);
    assert!(verified.status.success());
    assert_eq!(
        String::from_utf8(verified.stdout).unwrap(),
        "verified=true\ndegree=3\nwitness_degree=4\nresidual=1/120\nnonnegative=true\n"
    );

    let composite = invoke(&["composite", FIXTURE, "-1/1,0/1,1/1", "4"]);
    assert!(composite.status.success());
    assert_eq!(
        String::from_utf8(composite.stdout).unwrap(),
        "nodes=5\ndegree=4\nresidual=1/60\n"
    );
}

#[test]
fn actual_offline_entrypoint_distinguishes_invalid_study_inputs() {
    for args in [
        vec!["rule", "0/1,2/4,1/1"],
        vec!["rule", "0/1,0/1"],
        vec!["verify", "no-such-quadrature-certificate.cert"],
        vec!["composite", FIXTURE, "1/1,0/1", "4"],
        vec!["composite", FIXTURE, "0/1,1/1", "17"],
    ] {
        let result = invoke(&args);
        assert_eq!(result.status.code(), Some(2));
        assert!(result.stdout.is_empty());
        assert!(!result.stderr.is_empty());
    }
}
