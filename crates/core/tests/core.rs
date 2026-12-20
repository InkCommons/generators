use inkcommons_gen_core::*;
#[test]
fn weights() {
    let mut r = Rng::new(179);
    let mut n = 0;
    for _ in 0..100000 {
        let v = r.weighted(&[1, 0, 3]).unwrap();
        assert_ne!(v, 1);
        n += usize::from(v == 0);
    }
    assert!((24300..=25700).contains(&n));
    assert!(r.weighted(&[0, 0]).is_err());
    assert!(r.weighted(&[u64::MAX, 1]).is_err());
}
#[test]
fn balanced() {
    let q = quotas(&[1; 5], 103).unwrap();
    assert_eq!(q, [21, 21, 21, 20, 20]);
    assert_eq!(quotas(&[1, 2], 6).unwrap(), [2, 4]);
}
struct Tiny;
impl Generator for Tiny {
    fn spec(&self, _: &Config) -> Result<Spec> {
        Ok(Spec {
            families: vec!["letters".into()],
            targets: ["a", "b", "c"].map(String::from).into(),
            unreachable: ["c".to_owned()].into(),
        })
    }
    fn draw(&self, _: &Config, r: &mut Rng, _: &str, _: u32) -> Result<Vec<Draft>> {
        Ok(vec![Draft {
            ast: serde_json::json!(r.choose(&["a", "b"])),
            kind: "expression".into(),
            evidence: serde_json::Value::Null,
            rules: vec![],
        }])
    }
    fn inspect(&self, d: &Draft, _: &Config) -> Result<View> {
        let plain = d.ast.as_str().unwrap().to_string();
        Ok(View {
            features: [plain.clone()].into(),
            plain,
            ..Default::default()
        })
    }
}
#[test]
fn finite_targets_and_exhaustion() {
    let c = Config {
        strategy: Strategy::Coverage,
        count: 3,
        ..Default::default()
    };
    let b = run(&Tiny, &c, |_| {}).unwrap();
    assert_eq!(b.records.len(), 2);
    assert!(b.report.exhaustion.is_some());
    assert_eq!(b.report.coverage.covered, ["a", "b"]);
    assert_eq!(b.report.coverage.unreachable, ["c"]);
    assert!(b.records.iter().all(|r| r.gained.len() == 1));
    assert_eq!(run(&Tiny, &c, |_| {}).unwrap(), b);
}
