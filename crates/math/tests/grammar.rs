use inkcommons_gen_core::*;
use inkcommons_gen_math::{Expr::*, Math, Space::*, *};
use proptest::prelude::{any, prop_assert_eq, proptest};
fn b(x: Expr) -> Box<Expr> {
    Box::new(x)
}
fn x() -> Expr {
    Var("x".into(), Real)
}
#[test]
fn refuse_undefined() {
    for e in [
        Div(b(x()), b(Int(0))),
        Sqrt(b(Int(-2))),
        Log(b(Int(0))),
        Rat(2, 4),
        Index("a".into(), b(Bound(2))),
        Sum(1, 3, b(Sum(1, 4, b(Int(2))))),
        Var("<b>".into(), Real),
        Pow(b(Int(0)), b(Int(0))),
    ] {
        assert!(check(&e).is_err(), "{e:?}");
    }
    assert!(check(&Sqrt(b(Int(0)))).is_ok());
    let p = Add(b(Int(1)), b(Pow(b(x()), b(Int(2)))));
    assert!(check(&Div(b(x()), b(p))).is_ok());
}
#[test]
fn rules_and_forgery() {
    for (name, values) in [
        ("distribute", vec![x(), Int(3), Int(4)]),
        ("square-sum", vec![x(), Int(4)]),
    ] {
        let mut d = identity(name, values).unwrap();
        assert!(Math.inspect(&d, &Config::default()).is_ok());
        let original = d.ast.clone();
        d.ast = serde_json::json!({"Eq":[{"Int":1},{"Int":2}]});
        assert!(Math.inspect(&d, &Config::default()).is_err());
        d.ast = original;
        d.evidence["substitution"][0] = serde_json::json!({"Int":3});
        assert!(Math.inspect(&d, &Config::default()).is_err());
    }
}
#[test]
fn priorities() {
    let e = Mul(b(Add(b(x()), b(Int(1)))), b(Int(3)));
    let v = render(&e, "stacked").unwrap();
    assert!(v.latex.contains('(') && v.latex.contains(')'));
    roxmltree::Document::parse(&v.mathml).unwrap();
}
proptest! {
#[test]fn replay(seed in any::<u64>()){
let c=Config{seed:seed.to_string(),count:3,..Default::default()};
let b=run(&Math,&c, |_|{}).unwrap();prop_assert_eq!(b.records.len(),3);
prop_assert_eq!(b.clone(),run(&Math,&c, |_|{}).unwrap());
for r in b.records {roxmltree::Document::parse(&r.view.mathml).unwrap();}
}
}
#[test]
fn strategies() {
    let c = Config {
        strategy: Strategy::Progressive,
        count: 10,
        per_band: 2,
        ..Default::default()
    };
    let out = run(&Math, &c, |_| {}).unwrap();
    assert_eq!(
        out.records.iter().map(|r| r.view.band).collect::<Vec<_>>(),
        [1, 1, 2, 2, 3, 3, 4, 4, 5, 5]
    );
    let c = Config {
        strategy: Strategy::Adversarial,
        count: 50,
        ..Default::default()
    };
    let out = run(&Math, &c, |_| {}).unwrap();
    assert_eq!(out.records.len(), 100);
    for pair in out.records.as_chunks::<2>().0 {
        let a = &pair[0];
        let b = &pair[1];
        assert_eq!(a.pair.as_ref().unwrap().id, b.pair.as_ref().unwrap().id);
        assert_ne!(a.view.latex, b.view.latex);
        assert!(Math.contrast(&a.prompt, &b.prompt, &a.family).is_ok());
        assert!(Math.contrast(&a.prompt, &a.prompt, &a.family).is_err());
    }
}
#[test]
fn no_bad_overrides() {
    for json in [
        r#"{"nodes":0}"#,
        r#"{"weights":{"unknown":1}}"#,
        r#"{"level":6}"#,
        r#"{"topic":"rational","weights":{"divide":0,"rational":0}}"#,
    ] {
        assert!(
            run(&Math, &serde_json::from_str(json).unwrap(), |_| {}).is_err(),
            "{json}"
        );
    }
    assert!(serde_json::from_str::<Config>(r#"{"weights":{"divide":-1}}"#).is_err());
}
#[test]
fn finite_enumeration() {
    let leaves = [Int(-1), Int(0), Int(1), x()];
    for a in &leaves {
        for c in &leaves {
            for op in [Add, Mul, Div, Pow] {
                let e = op(b(a.clone()), b(c.clone()));
                let ok = matches!(e, Add(..) | Mul(..))
                    || *c == Int(1)
                    || (matches!(e, Pow(..)) && *a == Int(1) && *c == x());
                assert_eq!(check(&e).is_ok(), ok);
                if ok {
                    let raw = serde_json::to_string(&e).unwrap();
                    assert_eq!(serde_json::from_str::<Expr>(&raw).unwrap(), e);
                }
            }
        }
    }
}
#[test]
fn budgets_apply_to_the_whole_draft() {
    let c = Config {
        mode: "evaluated".into(),
        digits: 1,
        count: 20,
        ..Default::default()
    };
    let b = run(&Math, &c, |_| {}).unwrap();
    assert_eq!(b.records.len(), 20);
    for r in b.records {
        let Eq(x, y) = validate(&r.prompt).unwrap() else {
            panic!()
        };
        assert_ne!(x, y);
        assert!(match *y {
            Int(n) => n.abs() < 10,
            Rat(n, d) => n.abs() < 10 && d < 10,
            _ => false,
        });
    }
    let c = Config {
        mode: "identity".into(),
        strategy: Strategy::Balanced,
        count: 30,
        ..Default::default()
    };
    assert_eq!(run(&Math, &c, |_| {}).unwrap().report.accepted, 30);
    let c = Config {
        topic: "indices".into(),
        mode: "open".into(),
        count: 15,
        ..Default::default()
    };
    assert_eq!(run(&Math, &c, |_| {}).unwrap().report.accepted, 15);
}
#[test]
fn grammar_probabilities_and_zero_weight() {
    let c = Config {
        topic: "functions".into(),
        nodes: 2,
        count: 1,
        weights: [
            ("rational".into(), 0),
            ("sin".into(), 3),
            ("sqrt".into(), 0),
            ("log".into(), 0),
        ]
        .into(),
        ..Default::default()
    };
    let mut rng = Rng::new(700);
    let mut n = 0;
    for _ in 0..4000 {
        let draft = Math.draw(&c, &mut rng, "functions", 1).unwrap();
        let op = &draft[0].rules[0];
        assert!(op == "sin" || op == "cos");
        n += u32::from(op == "sin");
    }
    assert!((2870..=3130).contains(&n));
    let bad = Config {
        weights: [
            ("integer".into(), 0),
            ("variable".into(), 0),
            ("rational".into(), 0),
        ]
        .into(),
        topic: "polynomial".into(),
        ..Default::default()
    };
    assert!(Math.spec(&bad).is_err());
}
#[test]
fn infeasible_children_fail_before_drawing() {
    for input in [
        r#"{"topic":"powers","mode":"open","nodes":4}"#,
        r#"{"mode":"identity","depth":4}"#,
        r#"{"topic":"functions","weights":{"variable":0,"integer":0,"rational":0,"nonnegative":0,"positive":0,"index":0,"sum":0,"indexed-power":0}}"#,
    ] {
        let c: Config = serde_json::from_str(input).unwrap();
        assert!(Math.spec(&c).is_err(), "{input}");
    }
}
#[test]
fn required_features_are_hard_constraints() {
    let c = Config {
        engine: "constraint-based".into(),
        goals: [("radical".into(), 1), ("fraction".into(), 0)].into(),
        topic: "functions".into(),
        count: 4,
        ..Default::default()
    };
    let b = run(&Math, &c, |_| {}).unwrap();
    assert_eq!(b.records.len(), 4);
    assert!(
        b.records
            .iter()
            .all(|r| r.view.features.contains("radical") && !r.view.features.contains("fraction"))
    );
    let impossible = Config {
        topic: "arithmetic".into(),
        ..c
    };
    let b = run(&Math, &impossible, |_| {}).unwrap();
    assert!(b.records.is_empty() && b.report.exhaustion.is_some());
}
