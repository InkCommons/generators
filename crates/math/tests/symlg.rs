use inkcommons_gen_math::{Expr::*, Space, symlg};
fn v(n: &str) -> inkcommons_gen_math::Expr {
    Var(n.into(), Space::Real)
}
fn b(e: inkcommons_gen_math::Expr) -> Box<inkcommons_gen_math::Expr> {
    Box::new(e)
}
fn graph(e: inkcommons_gen_math::Expr) -> String {
    symlg(&e, "stacked").unwrap()
}
fn objects(lg: &str) -> Vec<&str> {
    lg.lines()
        .filter(|l| l.starts_with("O, "))
        .map(|l| {
            let fields = l.split(", ").collect::<Vec<_>>();
            assert_eq!(fields.len(), 4);
            assert_eq!(fields[3], "1.0");
            fields[2]
        })
        .collect()
}
#[test]
fn baseline_skips_scripts_and_preserves_every_digit() {
    let g = graph(Add(
        b(Pow(b(Index("a".into(), b(Int(12)))), b(Int(3)))),
        b(Int(4)),
    ));
    assert_eq!(objects(&g), ["a", "1", "2", "3", "+", "4"]);
    for edge in [
        "s0, s1, Sub",
        "s1, s2, Right",
        "s0, s3, Sup",
        "s0, s4, Right",
        "s4, s5, Right",
    ] {
        assert!(g.contains(edge), "{g}")
    }
}
#[test]
fn fractions_and_roots_depend_on_presentation() {
    let e = Div(b(Sqrt(b(Int(25)))), b(Int(7)));
    let g = graph(e.clone());
    assert_eq!(objects(&g), ["-", "\\sqrt", "2", "5", "7"]);
    for edge in ["s0, s1, Above", "s1, s2, Inside", "s0, s4, Below"] {
        assert!(g.contains(edge), "{g}")
    }
    let inline = symlg(&e, "inline").unwrap();
    assert_eq!(
        objects(&inline),
        ["(", "\\sqrt", "2", "5", ")", "/", "(", "7", ")"]
    );
    assert!(!inline.contains("Above"));
    assert_eq!(objects(&graph(Rat(-1, 2))), ["-", "-", "1", "2"]);
    assert!(symlg(&e, "unsupported").is_err());
}
#[test]
fn limits_and_implicit_multiplication() {
    let g = graph(Sum(91, 12, b(Index("a".into(), b(Bound(91))))));
    assert_eq!(
        objects(&g),
        ["\\sum", "i", "1", "=", "1", "1", "2", "a", "i", "1"]
    );
    for edge in [
        "s0, s1, Below",
        "s0, s5, Above",
        "s0, s7, Right",
        "s7, s8, Sub",
        "s8, s9, Sub",
    ] {
        assert!(g.contains(edge), "{g}")
    }
    assert_eq!(objects(&graph(Mul(b(v("x")), b(v("y"))))), ["x", "y"]);
    assert_eq!(
        objects(&graph(Le(b(Sin(b(v("x")))), b(Int(2))))),
        ["\\sin", "(", "x", ")", "\\leq", "2"]
    );
    assert!(symlg(&Bound(7), "stacked").is_err());
}
