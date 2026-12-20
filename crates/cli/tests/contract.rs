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
