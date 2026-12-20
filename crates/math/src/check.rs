//! Validation is independent of the production sampler.
use super::*;
use Sign::*;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
const ONE: Dimensions = [0; 7];
#[derive(Clone, Copy, Debug)]
pub struct Type {
    pub dimensions: Dimensions,
    pub sign: Sign,
    pub condition: bool,
}
fn scalar(d: Dimensions, sign: Sign) -> Type {
    Type {
        dimensions: d,
        sign,
        condition: false,
    }
}
fn combine(d: Dimensions, e: Dimensions, k: i32) -> Result<Dimensions> {
    let mut out = ONE;
    for i in 0..7 {
        out[i] = (i32::from(d[i]) + i32::from(e[i]) * k)
            .try_into()
            .map_err(|_| "dimension overflow")?;
    }
    Ok(out)
}
#[derive(Default)]
struct Env {
    symbols: BTreeMap<String, Space>,
    ids: BTreeSet<u16>,
    stack: Vec<u16>,
    count: u32,
}
fn need(ok: bool, reason: &str) -> Result<()> {
    if ok { Ok(()) } else { Err(reason.into()) }
}
impl Env {
    fn infer(&mut self, e: &Expr, depth: u32) -> Result<Type> {
        self.count += 1;
        need(self.count <= 255 && depth <= 24, "tree size limit")?;
        let mut child = |x: &Expr| {
            let a = self.infer(x, depth + 1)?;
            need(!a.condition, "expected scalar")?;
            Ok::<_, String>(a)
        };
        Ok(match e {
            Int(i) => {
                need(i.unsigned_abs() <= 9999, "integer bound")?;
                scalar(
                    ONE,
                    if *i > 0 {
                        Positive
                    } else if *i == 0 {
                        NonNegative
                    } else {
                        Real
                    },
                )
            }
            Rat(n, d) => {
                need(
                    n.unsigned_abs() <= 9999 && (2..=9999).contains(d) && gcd(*n, *d) == 1,
                    "expected reduced nonintegral rational",
                )?;
                scalar(ONE, if *n > 0 { Positive } else { Real })
            }
            Var(n, s) => {
                need(
                    matches!(
                        n.as_str(),
                        "x" | "y"
                            | "z"
                            | "a"
                            | "b"
                            | "c"
                            | "l"
                            | "u"
                            | "v"
                            | "R"
                            | "V"
                            | "I"
                            | "t"
                            | "x_0"
                            | "v_0"
                            | "K"
                            | "s"
                            | "tau"
                            | "H"
                            | "F"
                            | "m"
                            | "P"
                    ),
                    "unsupported identifier",
                )?;
                need(
                    self.symbols.entry(n.clone()).or_insert_with(|| s.clone()) == s,
                    "inconsistent declarations",
                )?;
                match s {
                    Space::Real => scalar(ONE, Real),
                    Space::Positive => scalar(ONE, Positive),
                    Space::NonNegative => scalar(ONE, NonNegative),
                    Space::Quantity {
                        dimensions,
                        unit,
                        sign,
                    } => {
                        need(
                            unit.len() <= 16
                                && unit
                                    .chars()
                                    .all(|c| c.is_ascii_alphanumeric() || "/^- ".contains(c)),
                            "invalid unit",
                        )?;
                        scalar(*dimensions, *sign)
                    }
                }
            }
            Bound(id) => {
                need(self.stack.contains(id), "unbound index")?;
                scalar(ONE, Positive)
            }
            Index(name, index) => {
                need(
                    matches!(name.as_str(), "a" | "b" | "n")
                        && matches!(index.as_ref(), Int(1..=99) | Bound(_)),
                    "invalid family or index",
                )?;
                child(index)?;
                scalar(ONE, if name == "n" { Positive } else { Real })
            }
            Sum(id, limit, body) => {
                need(
                    (2..=12).contains(limit) && self.ids.insert(*id),
                    "invalid upper limit or captured binder",
                )?;
                self.stack.push(*id);
                let typ = self.infer(body, depth + 1)?;
                self.stack.pop();
                need(!typ.condition, "cannot sum a condition")?;
                typ
            }
            Neg(x) => scalar(child(x)?.dimensions, Real),
            Add(x, y) | Eq(x, y) | Lt(x, y) | Le(x, y) => {
                let (a, b) = (child(x)?, child(y)?);
                need(a.dimensions == b.dimensions, "incompatible dimensions")?;
                let sign = match (a.sign, b.sign) {
                    (Real, _) | (_, Real) => Real,
                    (Positive, _) | (_, Positive) => Positive,
                    _ => NonNegative,
                };
                Type {
                    dimensions: a.dimensions,
                    sign,
                    condition: !matches!(e, Add(..)),
                }
            }
            Mul(x, y) | Div(x, y) => {
                let (a, b) = (child(x)?, child(y)?);
                let div = matches!(e, Div(..));
                need(
                    !div || b.sign == Positive,
                    "denominator not proved positive",
                )?;
                let sign = match (a.sign, b.sign) {
                    (Positive, Positive) => Positive,
                    (Real, _) | (_, Real) => Real,
                    _ => NonNegative,
                };
                scalar(
                    combine(a.dimensions, b.dimensions, if div { -1 } else { 1 })?,
                    sign,
                )
            }
            Pow(x, y) => {
                let (a, k) = (child(x)?, child(y)?);
                need(k.dimensions == ONE, "exponent must be dimensionless")?;
                if let Int(n) = **y {
                    need((1..=9).contains(&n), "expected exponent 1..9")?;
                    scalar(
                        combine(ONE, a.dimensions, n)?,
                        if a.sign == Positive {
                            Positive
                        } else if n % 2 == 0 {
                            NonNegative
                        } else {
                            a.sign
                        },
                    )
                } else {
                    need(
                        a.sign == Positive && a.dimensions == ONE,
                        "variable power requires positive dimensionless base",
                    )?;
                    scalar(ONE, Positive)
                }
            }
            Sqrt(x) => {
                let a = child(x)?;
                need(
                    a.sign != Real && a.dimensions.iter().all(|k| k % 2 == 0),
                    "root requires a nonnegative argument and even dimension exponents",
                )?;
                scalar(a.dimensions.map(|k| k / 2), a.sign)
            }
            Sin(x) | Cos(x) | Log(x) => {
                let a = child(x)?;
                need(a.dimensions == ONE, "dimensioned function argument")?;
                need(
                    !matches!(e, Log(_)) || a.sign == Positive,
                    "log requires a positive argument",
                )?;
                scalar(ONE, Real)
            }
            Transfer(s) => {
                let a = child(s)?;
                need(
                    a.sign != Real && a.dimensions == [0, 0, -1, 0, 0, 0, 0],
                    "expected nonnegative inverse time",
                )?;
                scalar(ONE, Real)
            }
        })
    }
}
/// Infer scalar type or fail closed on an unsupported obligation.
pub fn check(e: &Expr) -> Result<Type> {
    Env::default().infer(e, 1)
}
// A bounded exact arithmetic fragment. i32 inputs and i64 intermediates
// make overflow impossible in a single step, larger results are refused.
fn exact(e: &Expr) -> Result<(i64, i64)> {
    let (n, d) = match e {
        Neg(x) => {
            let (n, d) = exact(x)?;
            (-n, d)
        }
        Int(n) => (i64::from(*n), 1),
        Rat(n, d) => (i64::from(*n), i64::from(*d)),
        Add(a, b) | Mul(a, b) | Div(a, b) => {
            let ((x, y), (u, v)) = (exact(a)?, exact(b)?);
            match e {
                Add(..) => (x * v + u * y, y * v),
                Mul(..) => (x * u, y * v),
                _ => (x * v, y * u),
            }
        }
        _ => return Err("outside closed arithmetic fragment".into()),
    };
    need(
        n.unsigned_abs() <= 1_000_000_000 && (1..=1_000_000_000).contains(&d),
        "arithmetic bound",
    )?;
    Ok((n, d))
}
pub(super) fn evaluate(e: Expr, limit: i32) -> Result<Draft> {
    let (n, d) = exact(&e)?;
    let k = gcd(n as i32, d as i32);
    let (n, d) = (n as i32 / k, d as i32 / k);
    if n.abs() >= limit || d >= limit {
        return Err("result exceeds digit budget".into());
    }
    let result = if d == 1 { Int(n) } else { Rat(n, d) };
    if render(&e, "stacked")?.latex == render(&result, "stacked")?.latex {
        return Err("already reduced".into());
    }
    Ok(draft(
        Eq(b(e), b(result)),
        "evaluated",
        json!({"rule":"exact"}),
    ))
}
pub fn identity(rule: &str, values: Vec<Expr>) -> Result<Draft> {
    let [x, y, ..] = values.as_slice() else {
        return Err("missing substitutions".into());
    };
    let conclusion = match (rule, values.len()) {
        ("distribute", 3) => {
            let z = values[2].clone();
            Eq(
                b(mul(x.clone(), add(y.clone(), z.clone()))),
                b(add(mul(x.clone(), y.clone()), mul(x.clone(), z))),
            )
        }
        ("square-sum", 2) => Eq(
            b(pow(add(x.clone(), y.clone()), 2)),
            b(add(
                add(pow(x.clone(), 2), mul(Int(2), mul(x.clone(), y.clone()))),
                pow(y.clone(), 2),
            )),
        ),
        _ => return Err("unknown identity or arity".into()),
    };
    Ok(draft(
        conclusion,
        "identity",
        json!({"rule":rule,"substitution":values}),
    ))
}
// Destructure the conclusion independently of the constructor.
fn certificate(d: &Draft, e: &Expr) -> Result<()> {
    let sub: Vec<Expr> = serde_json::from_value(d.evidence["substitution"].clone())
        .map_err(|_| "bad substitution")?;
    let Eq(left, right) = e else {
        return Err("expected equality".into());
    };
    let valid = match (
        d.evidence["rule"].as_str(),
        sub.as_slice(),
        left.as_ref(),
        right.as_ref(),
    ) {
        (Some("distribute"), [x, y, z], Mul(a, s), Add(p, q)) => {
            **a == *x
                && matches!(&**s,Add(c,d) if **c==*y&&**d==*z)
                && matches!(&**p,Mul(c,d) if **c==*x&&**d==*y)
                && matches!(&**q,Mul(c,d) if **c==*x&&**d==*z)
        }
        (Some("square-sum"), [x, y], Pow(sum, n), Add(p, q)) => {
            **n == Int(2)
                && matches!(&**sum,Add(a,b) if **a==*x&&**b==*y)
                && matches!(&**p,Add(a,m) if **a==pow(x.clone(),2)&&matches!(&**m,Mul(k,t) if **k==Int(2)&&matches!(&**t,Mul(c,d) if **c==*x&&**d==*y)))
                && **q == pow(y.clone(), 2)
        }
        _ => false,
    };
    need(valid, "invalid identity certificate")
}
pub fn validate(d: &Draft) -> Result<Expr> {
    let e: Expr = serde_json::from_value(d.ast.clone()).map_err(|_| "invalid mathematical AST")?;
    let typ = check(&e)?;
    match d.kind.as_str() {
        "expression" => need(!typ.condition, "expected an expression")?,
        "open" => {
            need(typ.condition, "expected a relation")?;
            let features = render(&e, "stacked")?.features;
            need(
                features.contains("variable") || features.contains("index"),
                "expected a free variable",
            )?
        }
        "identity" => certificate(d, &e)?,
        "evaluated" => {
            let Eq(x, y) = &e else {
                return Err("expected closed equality".into());
            };
            let ((a, b), (c, d)) = (exact(x)?, exact(y)?);
            need(a * d == b * c, "false statement")?;
        }
        _ => return Err("unknown mathematics kind".into()),
    }
    Ok(e)
}
