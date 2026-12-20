//! Symbolic SI quantities. A dimensionally valid equation alone proves no law.
#![forbid(unsafe_code)]
use inkcommons_gen_core::*;
use inkcommons_gen_math::{
    Expr::{self, *},
    Sign, Space, check, draft, render,
};
use serde_json::json;
pub struct Science;
pub fn quantity(name: &str) -> Result<Expr> {
    use Sign::*;
    let (dimensions, unit, sign) = match name {
        "x" | "x_0" => ([0, 1, 0, 0, 0, 0, 0], "m", Real),
        "v" | "v_0" => ([0, 1, -1, 0, 0, 0, 0], "m/s", Real),
        "a" => ([0, 1, -2, 0, 0, 0, 0], "m/s^2", Real),
        "t" => ([0, 0, 1, 0, 0, 0, 0], "s", NonNegative),
        "I" => ([0, 0, 0, 1, 0, 0, 0], "A", Real),
        "R" => ([1, 2, -3, -2, 0, 0, 0], "ohm", Positive),
        "V" => ([1, 2, -3, -1, 0, 0, 0], "V", Real),
        "K" => ([0; 7], "1", Real),
        "tau" => ([0, 0, 1, 0, 0, 0, 0], "s", Positive),
        "s" => ([0, 0, -1, 0, 0, 0, 0], "s^-1", NonNegative),
        _ => return Err("unknown physical quantity".into()),
    };
    Ok(Var(
        name.to_string(),
        Space::Quantity {
            dimensions,
            unit: unit.into(),
            sign,
        },
    ))
}
fn b(e: Expr) -> Box<Expr> {
    Box::new(e)
}
fn times(x: Expr, y: Expr) -> Expr {
    Mul(b(x), b(y))
}
fn plus(x: Expr, y: Expr) -> Expr {
    Add(b(x), b(y))
}
fn over(x: Expr, y: Expr) -> Expr {
    Div(b(x), b(y))
}
fn equals(x: Expr, y: Expr) -> Expr {
    Eq(b(x), b(y))
}
fn square(x: Expr) -> Expr {
    Pow(b(x), b(Int(2)))
}
fn scale(n: i32, x: Expr) -> Expr {
    if n == 1 { x } else { times(Int(n), x) }
}
fn law(topic: &str, k: i32) -> Result<(Expr, &'static str)> {
    let q = quantity;
    Ok(match topic {
        "mechanics" => {
            let t = scale(k, q("t")?);
            let change = plus(
                times(q("v_0")?, t.clone()),
                over(times(q("a")?, square(t)), Int(2)),
            );
            (
                equals(q("x")?, plus(q("x_0")?, change)),
                "One-dimensional constant acceleration. Integrate v₀ + a t from zero to the indicated time. x is position at that time.",
            )
        }
        "circuits" => (
            equals(q("V")?, times(q("R")?, scale(k, q("I")?))),
            "Ideal linear resistor, fixed positive resistance and passive sign convention. V is the voltage at the indicated current, by definition of resistance.",
        ),
        "control" => {
            let s = scale(k, q("s")?);
            let denom = plus(Int(1), times(q("tau")?, s.clone()));
            (
                equals(Transfer(b(s)), over(q("K")?, denom)),
                "First-order linear system with zero initial state and equal input and output units. Solve (1 + τs)H = K at the indicated argument. Real s ≥ 0, τ > 0, hence the denominator is positive.",
            )
        }
        _ => return Err("unknown model".into()),
    })
}
fn names(f: &str) -> Result<&'static [&'static str]> {
    match f {
        "mechanics" => Ok(&["x", "v", "t", "a"]),
        "circuits" => Ok(&["R", "V", "I"]),
        "control" => Ok(&["s", "tau", "K"]),
        _ => Err("unknown topic".into()),
    }
}
fn family_list(c: &Config) -> Result<Vec<String>> {
    let fs: &[&str] = match c.domain.as_str() {
        "physics" => &["mechanics", "circuits"],
        "engineering" => &["circuits", "control"],
        "scientific" => &["mechanics", "circuits", "control"],
        _ => return Err("unknown scientific domain".into()),
    };
    let out: Vec<_> = fs
        .iter()
        .filter(|&&f| c.topic == "all" || f == c.topic)
        .map(|&f| f.to_string())
        .collect();
    if out.is_empty() {
        return Err("incompatible domain and topic".into());
    }
    Ok(out)
}
impl Generator for Science {
    fn spec(&self, c: &Config) -> Result<Spec> {
        let families = family_list(c)?;
        if !c.weights.is_empty()
            || c.strategy == Strategy::Adversarial
            || !matches!(c.mode.as_str(), "model" | "expression")
        {
            return Err("select a scientific model or dimensional expression without mathematical weights or adversarial edits".into());
        }
        if c.strategy == Strategy::Progressive && (c.mode == "model" || c.notation == "inline") {
            return Err("progression uses stacked dimensional exercises".into());
        }
        if c.exponent < 2
            && (c.mode == "model" && families.iter().any(|f| f == "mechanics")
                || c.strategy == Strategy::Progressive
                || c.mode == "expression" && c.level >= 2)
        {
            return Err("this scientific request needs squares".into());
        }
        let mut targets: std::collections::BTreeSet<_> = [
            "multiply",
            "fraction",
            "power",
            "sum",
            "nested",
            "adjacency",
            "equals",
        ]
        .map(str::to_string)
        .into();
        for f in &families {
            targets.insert(f.clone());
            for n in names(f)? {
                targets.insert(format!("symbol:{n}"));
            }
        }
        Ok(Spec {
            families,
            targets,
            ..Default::default()
        })
    }
    fn draw(&self, c: &Config, r: &mut Rng, f: &str, level: u32) -> Result<Vec<Draft>> {
        let k = 1 + r.index(10u32.pow(c.digits) - 1) as i32;
        let mut d = if c.mode == "model" {
            draft(law(f, k)?.0, "model", json!({"law":f,"scale":k}))
        } else {
            let mut value = quantity(r.choose(names(f)?))?;
            let band = if c.strategy == Strategy::Progressive {
                level
            } else {
                1 + r.index(level)
            };
            let n = 2 + r.index(8) as i32;
            value = match band {
                1 => times(Int(k), value),
                2 => square(times(Int(k), value)),
                3 => over(times(Int(k), value), Int(n)),
                4 => over(square(times(Int(k), value)), Int(n)),
                _ => Sum(1, n as u8, b(square(times(Bound(1), scale(k, value))))),
            };
            draft(value, "dimensional", json!({"topic":f,"rule":"SI"}))
        };
        d.rules.push(f.to_string());
        Ok(vec![d])
    }
    fn inspect(&self, d: &Draft, c: &Config) -> Result<View> {
        let e: Expr = serde_json::from_value(d.ast.clone()).map_err(|_| "bad quantity tree")?;
        let ty = check(&e)?;
        let mut v = render(&e, &c.notation)?;
        let topic = match d.kind.as_str() {
            "model" if c.mode == "model" => {
                let f = d.evidence["law"].as_str().ok_or("missing law")?;
                let k = d.evidence["scale"]
                    .as_u64()
                    .filter(|x| (1..=999).contains(x))
                    .ok_or("invalid model scale")?;
                let (expected, assumption) = law(f, k as i32)?;
                if expected != e {
                    return Err("not derived from the indicated model".into());
                }
                v.assumptions.push(assumption.into());
                f
            }
            "dimensional" if c.mode == "expression" && !ty.condition => {
                let f = d.evidence["topic"].as_str().ok_or("missing topic")?;
                verify_quantities(&e, names(f)?)?;
                v.assumptions.push(format!("Dimensional exercise. SI exponents [mass, length, time, current, temperature, amount, luminosity] = {:?}.",ty.dimensions));
                f
            }
            _ => return Err("unknown scientific claim".into()),
        };
        if !family_list(c)?.iter().any(|t| t == topic) {
            return Err("topic mismatch".into());
        }
        v.features.insert(topic.into());
        Ok(v)
    }
}
fn verify_quantities(e: &Expr, allowed: &[&str]) -> Result<()> {
    match e {
        Var(n, _) if allowed.contains(&n.as_str()) && quantity(n)? == *e => Ok(()),
        Int(_) | Bound(_) => Ok(()),
        Mul(x, y) | Div(x, y) | Pow(x, y) => {
            verify_quantities(x, allowed)?;
            verify_quantities(y, allowed)
        }
        Sum(_, _, body) => verify_quantities(body, allowed),
        _ => Err("invalid quantity declaration".into()),
    }
}
