use inkcommons_gen_math::{Expr::*, check};
use inkcommons_gen_science::*;
#[test]
fn dimensions() {
    let b = Box::new;
    assert!(check(&Add(b(quantity("x_0").unwrap()), b(quantity("v").unwrap()))).is_err());
    assert!(check(&Log(b(quantity("t").unwrap()))).is_err());
    assert!(
        check(&Add(
            b(quantity("x_0").unwrap()),
            b(Mul(b(quantity("t").unwrap()), b(quantity("v").unwrap())))
        ))
        .is_ok()
    );
}
#[test]
fn laws() {
    use inkcommons_gen_core::*;
    for topic in ["control", "circuits", "mechanics"] {
        let c = Config {
            domain: "scientific".into(),
            topic: topic.into(),
            mode: "model".into(),
            count: 3,
            ..Default::default()
        };
        let mut out = run(&Science, &c, |_| {}).unwrap();
        assert_eq!(out.records.len(), 3);
        let d = &mut out.records[0].prompt;
        d.evidence["scale"] = serde_json::json!(0);
        assert!(Science.inspect(d, &c).is_err());
    }
}
#[test]
fn greek_names_do_not_absorb_the_next_factor() {
    let v = inkcommons_gen_math::render(
        &Mul(
            Box::new(quantity("tau").unwrap()),
            Box::new(quantity("s").unwrap()),
        ),
        "stacked",
    )
    .unwrap();
    assert!(!v.latex.contains("\\taus"));
}
