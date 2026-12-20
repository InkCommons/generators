use std::io::Write;
use std::process::{Command, Stdio};
fn call(mode: &str, input: &str) -> std::process::Output {
    let mut p = Command::new(env!("CARGO_BIN_EXE_inkcommons-gen-cli"))
        .arg(mode)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    p.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    p.wait_with_output().unwrap()
}
#[test]
fn contract() {
    let raw = call("generate", r#"{"count":3,"strategy":"coverage"}"#);
    assert!(raw.status.success());
    let lines = String::from_utf8(raw.stdout).unwrap();
    assert_eq!(lines.lines().count(), 3);
    assert!(call("validate", &lines).status.success());
    let last = lines.lines().last().unwrap();
    assert_eq!(
        String::from_utf8(call("replay", last).stdout)
            .unwrap()
            .trim(),
        last
    );
    let bad = last.replace("\"id\":\"", "\"id\":\"!");
    assert!(!call("validate", &bad).status.success());
    assert!(!call("generate", r#"{"seed":2}"#).status.success());
}
#[test]
fn pair_exports_are_atomic() {
    let raw = call("generate", r#"{"strategy":"adversarial"}"#);
    let s = String::from_utf8(raw.stdout).unwrap();
    assert!(!call("validate", s.lines().next().unwrap()).status.success());
    assert!(call("validate", &s).status.success());
}
#[test]
fn layout_requires_verified_math_and_keeps_pairs() {
    let run = |cfg: &str| String::from_utf8(call("generate", cfg).stdout).unwrap();
    let one = run(r#"{"topic":"sums"}"#);
    let graph = call("symlg", &one);
    assert!(graph.status.success());
    assert!(
        String::from_utf8(graph.stdout)
            .unwrap()
            .contains("O, s0, \\sum, 1.0")
    );
    for bad in [
        one.replace("latex\":\"", "latex\":\"x"),
        run(r#"{"domain":"natural-language"}"#),
        one.repeat(2),
    ] {
        let failed = call("symlg-zip", &bad);
        assert!(!failed.status.success());
        assert!(failed.stdout.is_empty());
    }
    let pair = run(r#"{"strategy":"adversarial"}"#);
    assert!(!call("symlg", &pair).status.success());
    let result = call("symlg-zip", &pair);
    assert!(result.status.success());
    assert!(result.stdout.starts_with(b"PK"));
}
#[test]
fn graph_archive_matches_reference_order_and_layout() {
    use std::io::{Cursor, Read};
    let generated = call(
        "generate",
        r#"{"count":3,"strategy":"adversarial","topic":"index-power"}"#,
    );
    let raw = String::from_utf8(generated.stdout).unwrap();
    let exported = call("symlg-zip", &raw);
    assert!(exported.status.success());
    let mut zip = zip::ZipArchive::new(Cursor::new(exported.stdout)).unwrap();
    assert_eq!(zip.len(), 6);
    for (i, line) in raw.lines().enumerate() {
        let r: serde_json::Value = serde_json::from_str(line).unwrap();
        let mut file = zip.by_index(i).unwrap();
        assert_eq!(file.name(), format!("{}.lg", r["id"].as_str().unwrap()));
        let mut text = String::new();
        file.read_to_string(&mut text).unwrap();
        assert!(
            text.contains(if r["view"]["latex"].as_str().unwrap().contains('_') {
                ", Sub,"
            } else {
                ", Sup,"
            })
        );
    }
}
