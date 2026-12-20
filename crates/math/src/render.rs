use super::*;
use inkcommons_gen_core::escape;
use std::collections::{BTreeMap, BTreeSet};
#[derive(Default)]
struct Writer {
    v: View,
    names: BTreeMap<String, usize>,
    binders: BTreeMap<u16, usize>,
    assumptions: BTreeSet<String>,
    symbols: BTreeSet<String>,
    inline: bool,
}
fn tag(e: &Expr) -> &'static str {
    match e {
        Int(_) => "integer",
        Rat(..) => "rational",
        Var(..) => "variable",
        Bound(_) => "bound",
        Index(..) => "index",
        Sum(..) => "sum",
        Add(..) => "add",
        Neg(_) => "negate",
        Mul(..) => "multiply",
        Div(..) => "divide",
        Pow(..) => "power",
        Sqrt(_) => "sqrt",
        Log(_) => "log",
        Sin(_) => "sin",
        Cos(_) => "cos",
        Eq(..) => "equals",
        Lt(..) => "less",
        Le(..) => "less-equal",
        Transfer(_) => "transfer",
    }
}
fn role(n: i32) -> &'static str {
    match n {
        0 => "zero",
        1 => "one",
        ..0 => "negative",
        _ => "positive",
    }
}
fn script(n: &str, index: &str) -> (String, String) {
    (
        format!("{n}_{{{index}}}"),
        format!("<msub><mi>{n}</mi><mn>{index}</mn></msub>"),
    )
}
fn number(n: i32) -> (String, String) {
    if n < 0 {
        (
            format!("-{}", -n),
            format!("<mrow><mo>−</mo><mn>{}</mn></mrow>", -n),
        )
    } else {
        (n.to_string(), format!("<mn>{n}</mn>"))
    }
}
fn fraction((a, m): (String, String), (b, n): (String, String), inline: bool) -> (String, String) {
    if inline {
        (
            format!("({a})/({b})"),
            format!("<mrow><mo>(</mo>{m}<mo>)</mo><mo>/</mo><mo>(</mo>{n}<mo>)</mo></mrow>"),
        )
    } else {
        (
            format!("\\frac{{{a}}}{{{b}}}"),
            format!("<mfrac>{m}{n}</mfrac>"),
        )
    }
}
impl Writer {
    fn feature(&mut self, s: &str) {
        self.v.features.insert(s.to_string());
    }
    fn name(&mut self, n: &str) -> usize {
        let i = self.names.len();
        *self.names.entry(n.into()).or_insert(i)
    }
    fn key(&mut self, a: &str, b: &str) {
        self.v.structural_key.push_str(a);
        self.v.pattern_key.push_str(b);
    }
    fn draw(&mut self, e: &Expr, ctx: (u32, u32, u32), prec: u8, parent: &str) -> (String, String) {
        let (depth, space, frac) = ctx;
        let op = tag(e);
        self.v.nodes += 1;
        self.v.depth = self.v.depth.max(depth);
        self.v.width += 1;
        self.feature(op);
        if !parent.is_empty() {
            self.feature(&format!("{parent}>{op}"))
        }
        self.key(op, op);
        self.key("(", "(");
        let stacked = matches!(e, Div(..) | Rat(..)) && !self.inline;
        let layer = matches!(e, Pow(..) | Index(..) | Sqrt(_) | Sum(..)) || stacked;
        let s = space + u32::from(layer);
        let f = frac + u32::from(stacked);
        self.v.spatial = self.v.spatial.max(s);
        self.v.fractions = self.v.fractions.max(f);
        if stacked {
            self.feature("fraction")
        }
        if s > 1 {
            self.feature("nested")
        }
        if matches!(e, Div(..) | Rat(..)) && self.inline {
            self.feature("fences");
            self.v.width += 4
        }
        let next = (depth + 1, s, f);
        let priority = match e {
            Eq(..) | Le(..) | Lt(..) => 1,
            Add(..) => 2,
            Mul(..) | Div(..) | Rat(..) => 3,
            Neg(_) | Int(..=-1) => 4,
            Pow(..) => 5,
            _ => 6,
        };
        let (tex, xml) = match e {
            Int(n) => {
                self.key(&n.to_string(), role(*n));
                self.v.width += n.unsigned_abs().to_string().len() as u32 - 1;
                number(*n)
            }
            Rat(a, b) => {
                self.key(&format!("{a}/{b}"), &format!("{}/{}", role(*a), role(*b)));
                self.v.width += (a.to_string().len() + b.to_string().len()) as u32;
                fraction(number(*a), number(*b), self.inline)
            }
            Var(n, d) => {
                let i = self.name(n);
                let k = format!("{i}:{d:?}");
                self.key(&k, &k);
                self.feature(&format!("symbol:{n}"));
                self.symbols.insert(n.clone());
                let meaning = match d {
                    Space::Real => "real".into(),
                    Space::NonNegative => "nonnegative real".into(),
                    Space::Positive => "positive real".into(),
                    Space::Quantity { unit, sign, .. } => format!("{sign:?} [{unit}]"),
                };
                self.assumptions.insert(format!("{n}: {meaning}"));
                match n.as_str() {
                    "tau" => ("\\tau{}".to_string(), "<mi>τ</mi>".to_string()),
                    "x_0" | "v_0" => {
                        self.feature("subscript");
                        self.v.scripts += 1;
                        script(&n[..1], "0")
                    }
                    _ => (n.clone(), format!("<mi>{n}</mi>")),
                }
            }
            Bound(id) => {
                let i = self.binders[id].to_string();
                self.key(&i, &i);
                script("i", &i)
            }
            Sum(id, max, body) => {
                let i = (self.binders.len() + 1).to_string();
                self.binders.insert(*id, self.binders.len() + 1);
                self.key(&format!("{i}:{max},"), &format!("{i}:limit,"));
                self.v.bounds += 1;
                self.v.width += 4;
                self.feature("upper");
                self.feature("lower");
                let (n, m) = script("i", &i);
                let (a, t) = self.draw(body, next, 4, op);
                (
                    format!("\\sum_{{{n}=1}}^{{{max}}} {a}"),
                    format!(
                        "<mrow><munderover><mo>∑</mo><mrow>{m}<mo>=</mo><mn>1</mn></mrow><mn>{max}</mn></munderover>{t}</mrow>"
                    ),
                )
            }
            Index(n, k) => {
                let i = self.name(&format!("{n}[]"));
                let kind = if n == "n" { "integer 1..9" } else { "real" };
                self.assumptions.insert(format!("{n}: {kind} sequence"));
                let kname = format!("{i}:{kind},");
                self.key(&kname, &kname);
                self.symbols.insert(n.clone());
                self.feature(&format!("symbol:{n}"));
                self.feature("subscript");
                self.v.scripts += 1;
                let (a, m) = self.draw(k, next, 0, op);
                (
                    format!("{n}_{{{a}}}"),
                    format!("<msub><mi>{n}</mi>{m}</msub>"),
                )
            }
            Pow(x, y) => {
                self.feature("superscript");
                self.v.scripts += 1;
                if matches!(**x, Index(..)) {
                    self.feature("simultaneous-scripts")
                }
                if matches!(**y, Index(..)) {
                    self.feature("exponent>index")
                }
                let (a, m) = self.draw(x, next, 6, op);
                let (b, n) = self.draw(y, next, 0, op);
                (format!("{{{a}}}^{{{b}}}"), format!("<msup>{m}{n}</msup>"))
            }
            Div(x, y) => {
                if matches!(**y, Sqrt(_)) {
                    self.feature("denominator>sqrt")
                }
                let a = self.draw(x, next, 0, op);
                let b = self.draw(y, next, 0, op);
                fraction(a, b, self.inline)
            }
            Neg(x) => {
                let (a, m) = self.draw(x, next, 5, op);
                (format!("-{a}"), format!("<mrow><mo>−</mo>{m}</mrow>"))
            }
            Sqrt(x) => {
                self.feature("radical");
                let (a, m) = self.draw(x, next, 0, op);
                (format!("\\sqrt{{{a}}}"), format!("<msqrt>{m}</msqrt>"))
            }
            Log(x) | Sin(x) | Cos(x) | Transfer(x) => {
                self.feature("fences");
                self.v.width += 4;
                let (a, m) = self.draw(x, next, 0, op);
                let (fntex, name) = match e {
                    Log(_) => ("\\ln", "ln"),
                    Sin(_) => ("\\sin", "sin"),
                    Cos(_) => ("\\cos", "cos"),
                    _ => ("H", "H"),
                };
                (
                    format!("{fntex}({a})"),
                    format!(
                        "<mrow><mi mathvariant=\"normal\">{name}</mi><mo>(</mo>{m}<mo>)</mo></mrow>"
                    ),
                )
            }
            Add(x, y) | Mul(x, y) | Eq(x, y) | Lt(x, y) | Le(x, y) => {
                self.feature("adjacency");
                let (sep, glyph) = match e {
                    Add(..) => ("+", "+"),
                    Mul(..) if matches!((&**x, &**y), (Var(..), Var(..))) => ("", "⁢"),
                    Mul(..) => ("\\cdot ", "·"),
                    Eq(..) => ("=", "="),
                    Lt(..) => ("<", "<"),
                    _ => ("\\le ", "≤"),
                };
                let (a, m) = self.draw(x, next, priority, op);
                let (b, n) = self.draw(y, next, priority + 1, op);
                (
                    format!("{a}{sep}{b}"),
                    format!("<mrow>{m}<mo>{}</mo>{n}</mrow>", escape(glyph)),
                )
            }
        };
        self.key(")", ")");
        if priority < prec
            || matches!(e, Sum(..)) && prec > 2
            || matches!(e, Neg(_) | Int(..=-1)) && matches!(parent, "add" | "multiply")
        {
            self.feature("fences");
            self.v.width += 2;
            (
                format!("({tex})"),
                format!("<mrow><mo>(</mo>{xml}<mo>)</mo></mrow>"),
            )
        } else {
            (tex, xml)
        }
    }
}
/// Render only a checked tree with allowlisted identifiers.
pub fn render(e: &Expr, notation: &str) -> Result<View> {
    check(e)?;
    if !matches!(notation, "stacked" | "inline") {
        return Err("unknown notation".into());
    }
    let mut w = Writer {
        inline: notation == "inline",
        ..Default::default()
    };
    let (tex, xml) = w.draw(e, (1, 0, 0), 0, "");
    let mut v = w.v;
    v.latex = tex;
    v.mathml = format!(
        "<math xmlns=\"http://www.w3.org/1998/Math/MathML\" display=\"block\">{xml}</math>"
    );
    v.assumptions = w.assumptions.into_iter().collect();
    v.score = v.nodes
        + v.depth
        + 2 * v.spatial
        + 2 * v.scripts
        + 3 * v.fractions
        + 5 * v.bounds
        + w.symbols.len() as u32
        + 3 * u32::from(v.features.contains("simultaneous-scripts"));
    v.band = if v.bounds > 0 {
        5
    } else if v.spatial >= 2 {
        4
    } else if v.fractions > 0 || v.features.contains("radical") {
        3
    } else if v.scripts > 0 {
        2
    } else {
        1
    };
    v.score += 10000 * (v.band - 1);
    Ok(v)
}
