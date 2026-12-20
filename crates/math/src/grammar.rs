use super::*;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;
pub struct Math;
const FAMILIES: &[&str] = &[
    "arithmetic",
    "rational",
    "polynomial",
    "powers",
    "functions",
    "indices",
    "sums",
];
const CONTRASTS: &[&str] = &["glyph", "attachment", "index-power", "radical-scope"];
#[derive(Deserialize)]
struct Rule {
    id: String,
    out: String,
    children: Vec<String>,
    cost: u32,
    weight: u32,
    context: String,
    constraint: String,
    tags: Vec<String>,
}
fn rules() -> &'static [Rule] {
    static TABLE: OnceLock<Vec<Rule>> = OnceLock::new();
    TABLE.get_or_init(|| {
        serde_json::from_str(include_str!("../grammar-v1.json")).expect("built-in grammar")
    })
}
fn roots(f: &str) -> &'static [&'static str] {
    match f {
        "arithmetic" => &["add", "multiply", "negate"],
        "polynomial" => &["add", "multiply", "power"],
        "powers" => &["power"],
        "rational" => &["divide", "rational"],
        "functions" => &["log", "sin", "cos", "sqrt"],
        "indices" => &["index", "indexed-power"],
        "sums" => &["sum"],
        "horizontal" => &["add", "multiply"],
        "script" => &["power", "index"],
        "stacked" => &["divide", "sqrt"],
        "nested" => &["divide", "sqrt", "power"],
        "bounded" => &["sum"],
        _ => &[],
    }
}
fn weight(c: &Config, r: &Rule) -> u32 {
    *c.weights.get(&r.id).unwrap_or(&r.weight)
}
fn allowed(c: &Config, f: &str, rule: &Rule, bound: bool) -> bool {
    if weight(c, rule) == 0
        || rule.context == "bound" && !bound
        || c.mode == "evaluated" && rule.context != "any"
    {
        return false;
    }
    let id = rule.id.as_str();
    if c.mode == "identity" && id == "sum" {
        return false;
    }
    if matches!(id, "square" | "positive-offset") && c.exponent < 2 {
        return false;
    }
    match f {
        "arithmetic" => matches!(id, "integer" | "add" | "multiply" | "negate"),
        "polynomial" => matches!(
            id,
            "integer" | "variable" | "add" | "multiply" | "negate" | "power" | "exponent"
        ),
        "horizontal" => matches!(id, "integer" | "variable" | "add" | "multiply" | "negate"),
        "script" => matches!(
            id,
            "integer"
                | "variable"
                | "add"
                | "multiply"
                | "power"
                | "exponent"
                | "index"
                | "literal-index"
        ),
        "stacked" | "nested" => id != "sum",
        _ => true,
    }
}
struct Build<'a> {
    c: &'a Config,
    r: &'a mut Rng,
    f: &'a str,
    used: Vec<String>,
    stack: Vec<u16>,
    id: u16,
    minima: BTreeMap<(String, u32, bool), u32>,
}
const INF: u32 = 10000;
impl<'a> Build<'a> {
    fn new(c: &'a Config, r: &'a mut Rng, f: &'a str) -> Self {
        Self {
            c,
            r,
            f,
            used: vec![],
            stack: vec![],
            id: 0,
            minima: BTreeMap::new(),
        }
    }
    fn min(&mut self, out: &str, d: u32, bound: bool) -> u32 {
        if d == 0 {
            return INF;
        }
        let key = (out.to_string(), d, bound);
        if let Some(v) = self.minima.get(&key) {
            return *v;
        }
        let cost = rules()
            .iter()
            .filter(|p| p.out == out)
            .map(|p| self.cost(p, d, bound))
            .min()
            .unwrap_or(INF);
        self.minima.insert(key, cost);
        cost
    }
    fn cost(&mut self, p: &Rule, d: u32, bound: bool) -> u32 {
        if d == 0 || !allowed(self.c, self.f, p, bound) {
            return INF;
        }
        let fixed = p.cost - p.children.len() as u32;
        let layers = match p.id.as_str() {
            "positive-offset" | "indexed-power" => 2,
            _ => 1,
        };
        if d < layers {
            return INF;
        }
        (fixed
            + p.children
                .iter()
                .map(|t| self.min(t, d - layers, bound || p.id == "sum"))
                .sum::<u32>())
        .min(INF)
    }
    fn root(&self, id: &str) -> bool {
        roots(self.f).contains(&id) && !(self.c.mode == "evaluated" && id == "rational")
    }
    // Reserve the outer constructor and repeated substitutions before
    // choosing a root. Identity substitutions after the first are leaves.
    fn budget(&mut self, band: u32, square: bool) -> (u32, u32) {
        let c = self.c;
        let mut n = c.nodes.min([5, 8, 12, 16, 20][band as usize - 1]);
        let mut d = c.depth.min(band + 3);
        match c.mode.as_str() {
            "identity" => {
                if self.min("R", 1, false) > 1 {
                    return (0, 0);
                }
                let (fixed, layers) = if square { (16, 5) } else { (10, 3) };
                n = n.min(c.nodes.saturating_sub(fixed) / 3);
                d = d.min(c.depth.saturating_sub(layers));
            }
            "evaluated" | "open" => {
                d = d.min(c.depth.saturating_sub(1));
                let rhs = if c.mode == "open" {
                    self.min("R", d, false)
                } else {
                    1
                };
                n = n.min(c.nodes.saturating_sub(1 + rhs))
            }
            _ => {}
        }
        (n, d)
    }
    fn can_root(&mut self, band: u32, square: bool) -> bool {
        let (n, d) = self.budget(band, square);
        rules()
            .iter()
            .any(|p| self.root(&p.id) && self.cost(p, d, false) <= n)
    }
    fn pos(&mut self) -> i32 {
        (1 + self.r.index(10u32.pow(self.c.digits) - 1)) as i32
    }
    fn build(&mut self, out: &str, n: u32, d: u32, root: bool) -> Result<Expr> {
        let bound = !self.stack.is_empty();
        let options: Vec<_> = rules()
            .iter()
            .filter(|p| p.out == out && (!root || self.root(&p.id)) && self.cost(p, d, bound) <= n)
            .collect();
        let w: Vec<_> = options
            .iter()
            .map(|p| u64::from(weight(self.c, p)))
            .collect();
        let p = options[self.r.weighted(&w)?];
        self.used.push(p.id.clone());
        let id = p.id.as_str();
        let mut remaining = n - (p.cost - p.children.len() as u32);
        let layers = if matches!(id, "positive-offset" | "indexed-power") {
            2
        } else {
            1
        };
        if id == "sum" {
            self.id += 1;
            self.stack.push(self.id)
        }
        let mut args = vec![];
        for (i, t) in p.children.iter().enumerate() {
            let bound = !self.stack.is_empty();
            let reserve = p.children[i + 1..]
                .iter()
                .map(|k| self.min(k, d - layers, bound))
                .sum::<u32>();
            let min = self.min(t, d - layers, bound);
            let size = if reserve == 0 {
                remaining
            } else {
                min + self.r.index(remaining - reserve - min + 1)
            };
            remaining -= size;
            args.push(self.build(t, size, d - layers, false)?);
        }
        let mut args = args.into_iter();
        let mut take = || args.next().expect("checked production arity");
        let e = match id {
            "integer" => {
                let v = self.pos();
                Int(if self.r.index(2) == 0 { -v } else { v })
            }
            "positive" => Int(self.pos()),
            "nonnegative" => Int(self.r.index(10u32.pow(self.c.digits)) as i32),
            "variable" => var(self.r.choose(&["x", "y", "z"])),
            "rational" => {
                let a = self.pos();
                let d = 2 + self.r.index(10u32.pow(self.c.digits) - 2) as i32;
                let g = gcd(a, d);
                if g == d {
                    return Err("integral fraction".into());
                }
                Rat(a / g, d / g)
            }
            "negate" => {
                let x = take();
                if matches!(x, Neg(_) | Int(..=0)) {
                    return Err("trivial negation".into());
                }
                Neg(b(x))
            }
            "add" | "positive-add" => add(take(), take()),
            "multiply" => {
                let (x, y) = (take(), take());
                if matches!(x, Int(0 | 1)) || matches!(y, Int(0 | 1)) {
                    return Err("trivial factor".into());
                }
                mul(x, y)
            }
            "divide" => {
                let (x, y) = (take(), take());
                if y == Int(1) || x == y {
                    return Err("trivial quotient".into());
                }
                Div(b(x), b(y))
            }
            "exponent" => Int(if self.c.exponent == 1 {
                1
            } else {
                2 + self.r.index(self.c.exponent - 1) as i32
            }),
            "power" => Pow(b(take()), b(take())),
            "positive-offset" => add(Int(self.pos()), pow(take(), 2)),
            "square" => pow(take(), 2),
            "sqrt" | "positive-root" => Sqrt(b(take())),
            "log" => Log(b(take())),
            "sin" => Sin(b(take())),
            "cos" => Cos(b(take())),
            "literal-index" => {
                Int(1 + self.r.index(if self.c.digits == 1 { 9 } else { 99 }) as i32)
            }
            "bound-index" | "bound-number" => Bound(*self.r.choose(&self.stack)),
            "index" => Index(self.r.choose(&["a", "b"]).to_string(), b(take())),
            "indexed-power" => Pow(
                b(Var("u".into(), Space::Positive)),
                b(Index("n".into(), b(take()))),
            ),
            "sum" => Sum(
                self.stack.pop().unwrap(),
                2 + self.r.index(if self.c.digits == 1 { 8 } else { 11 }) as u8,
                b(take()),
            ),
            _ => return Err("unexpected production".into()),
        };
        Ok(e)
    }
}
fn band_name(n: u32) -> &'static str {
    ["horizontal", "script", "stacked", "nested", "bounded"][(n - 1) as usize]
}
fn goal_set() -> BTreeSet<String> {
    let mut t: BTreeSet<_> = rules()
        .iter()
        .flat_map(|p| p.tags.iter().cloned())
        .collect();
    for name in [
        "radical",
        "nested",
        "fences",
        "symbol:x",
        "symbol:y",
        "symbol:z",
        "symbol:u",
        "symbol:a",
        "symbol:b",
        "symbol:n",
        "denominator>sqrt",
        "simultaneous-scripts",
        "exponent>index",
    ] {
        t.insert(name.into());
    }
    for p in rules() {
        for child in &p.children {
            for q in rules().iter().filter(|v| v.out == *child) {
                t.insert(format!("{}>{}", p.tags[0], q.tags[0]));
            }
        }
    }
    t
}
fn contrasts(f: &str, n: i32) -> Result<(Expr, Expr)> {
    let y = var("y");
    let root = |e| Sqrt(b(e));
    let positive = Var("x".into(), Space::Positive);
    let nn = Var("x".into(), Space::NonNegative);
    Ok(match f {
        "glyph" => (var("l"), Int(1)),
        "attachment" => (mul(positive.clone(), y.clone()), Pow(b(positive), b(y))),
        "index-power" => (Index("a".into(), b(Int(n))), pow(var("a"), n)),
        "radical-scope" => (add(root(nn.clone()), Int(n)), root(add(nn, Int(n)))),
        _ => return Err("unknown visual contrast".into()),
    })
}
fn pair(c: &Config, r: &mut Rng, f: &str) -> Result<Vec<Draft>> {
    let n = if f == "index-power" {
        1 + r.index(c.exponent) as i32
    } else {
        1 + r.index(9) as i32
    };
    let (left, right) = contrasts(f, n)?;
    let k = 1 + r.index(10u32.pow(c.digits) - 1) as i32;
    let context = r.index(3);
    let wrap = |e| match context {
        0 => add(e, Int(k)),
        1 => mul(Int(k), e),
        _ => add(Int(k), e),
    };
    let info = json!({"contrast":f,"parameter":n,"context":context,"literal":k});
    let mut ds = vec![];
    for e in [left, right] {
        let mut d = draft(wrap(e), "expression", info.clone());
        d.rules.push(f.into());
        ds.push(d)
    }
    Ok(ds)
}
impl Generator for Math {
    fn spec(&self, c: &Config) -> Result<Spec> {
        if c.domain != "mathematics"
            || !matches!(
                c.mode.as_str(),
                "expression" | "open" | "identity" | "evaluated"
            )
        {
            return Err("unknown mathematical domain or mode".into());
        }
        for key in c.weights.keys() {
            if !rules()
                .iter()
                .any(|r| &r.id == key && !r.constraint.is_empty())
            {
                return Err(format!("unknown production {key}"));
            }
        }
        let mut spec = Spec {
            targets: goal_set(),
            ..Default::default()
        };
        if c.nodes < 2 || c.depth < 2 {
            return Err("at least two nodes and depth two required".into());
        }
        if c.mode == "open" && (c.nodes < 4 || c.depth < 3)
            || c.mode == "identity" && (c.nodes < 16 || c.depth < 5)
            || c.mode == "evaluated" && (c.nodes < 4 || c.depth < 3)
        {
            return Err("budget too small for the requested statement".into());
        }
        if c.notation == "inline" {
            spec.unreachable.insert("fraction".into());
        }
        if c.mode == "expression" {
            spec.unreachable
                .extend(["equals", "less", "less-equal"].map(str::to_string));
        }
        if c.strategy == Strategy::Adversarial {
            if c.mode != "expression" || !c.weights.is_empty() {
                return Err("contrasts require expression mode and fixed edit rules".into());
            }
            spec.families = CONTRASTS.iter().map(|s| s.to_string()).collect();
        } else if c.strategy == Strategy::Progressive {
            if c.mode != "expression"
                || c.notation != "stacked"
                || c.topic != "all"
                || !c.families.is_empty()
            {
                return Err(
                    "progression selects its own families, use stacked expression mode".into(),
                );
            }
            let mut rng = Rng::new(0);
            for band in c.level..=(c.level + (c.count - 1) / c.per_band).min(5) {
                if !Build::new(c, &mut rng, band_name(band)).can_root(band, false) {
                    return Err(format!("unproductive progression band {band}"));
                }
            }
            spec.families.push("progression".into());
        } else {
            let mut r = Rng::new(0);
            for &f in FAMILIES {
                if c.mode == "evaluated" && !matches!(f, "arithmetic" | "rational") {
                    continue;
                }
                if c.mode == "open" && f == "arithmetic" {
                    continue;
                }
                let mut builder = Build::new(c, &mut r, f);
                if builder.can_root(c.level, false) {
                    spec.families.push(f.into())
                }
            }
        }
        if c.topic != "all" {
            spec.families.retain(|f| *f == c.topic)
        }
        if spec.families.is_empty() {
            return Err("no productive family under these rules, topic and budgets".into());
        }
        if c.mode == "open" && !rules().iter().any(|r| r.out == "S" && weight(c, r) > 0) {
            return Err("all relation weights are zero".into());
        }
        Ok(spec)
    }
    fn draw(&self, c: &Config, r: &mut Rng, family: &str, band: u32) -> Result<Vec<Draft>> {
        if c.strategy == Strategy::Adversarial {
            return pair(c, r, family);
        }
        let f = if c.strategy == Strategy::Progressive {
            band_name(band)
        } else {
            family
        };
        let mut g = Build::new(c, r, f);
        let square =
            c.mode == "identity" && c.exponent >= 2 && g.can_root(band, true) && g.r.index(2) == 1;
        let (mut n, depth) = g.budget(band, square);
        if c.mode == "identity" {
            // The first term appears three times. Prefer small shapes
            // when operator signs and fences compete for horizontal room.
            let cap = (c.width / 10).max(3);
            if rules()
                .iter()
                .any(|p| g.root(&p.id) && g.cost(p, depth, false) <= cap)
            {
                n = n.min(cap);
            }
        }
        let e = g.build("R", n, depth, true)?;
        let mut d = match c.mode.as_str() {
            "expression" => draft(e, "expression", json!({"rule":"domain-check"})),
            "open" => {
                let s: Vec<_> = rules().iter().filter(|r| r.out == "S").collect();
                let p = s
                    [g.r.weighted(&s.iter().map(|r| weight(c, r) as u64).collect::<Vec<_>>())?];
                g.used.push(p.id.clone());
                let y = g.build("R", (c.nodes - 1 - n).min(5), depth, false)?;
                if e == y {
                    return Err("identical sides".into());
                }
                let op = match p.id.as_str() {
                    "equals" => Eq,
                    "less" => Lt,
                    _ => Le,
                };
                draft(op(b(e), b(y)), "open", json!({"rule":"condition"}))
            }
            "identity" => {
                let dist = !square;
                let rule = if dist { "distribute" } else { "square-sum" };
                let mut sub = vec![e];
                for _ in 0..if dist { 2 } else { 1 } {
                    sub.push(g.build("R", 1, 1, false)?)
                }
                g.used.push(rule.into());
                identity(rule, sub)?
            }
            "evaluated" => check::evaluate(e, 10i32.pow(c.digits))?,
            _ => return Err("unknown mode".into()),
        };
        d.rules = g.used;
        Ok(vec![d])
    }
    fn inspect(&self, d: &Draft, c: &Config) -> Result<View> {
        let e = validate(d)?;
        if !pure(&e) {
            return Err("expected pure mathematics".into());
        }
        render(&e, &c.notation)
    }
    fn contrast(&self, a: &Draft, b: &Draft, f: &str) -> Result<String> {
        if a.evidence != b.evidence || a.evidence["contrast"] != f {
            return Err("contrast mismatch".into());
        }
        let n = a.evidence["parameter"]
            .as_i64()
            .ok_or("parameter missing")?;
        if !(1..=9).contains(&n) {
            return Err("bad parameter".into());
        }
        let (l, r) = contrasts(f, n as i32)?;
        let (u, v) = (validate(a)?, validate(b)?);
        let (x, y, k, path) = match (&u, &v) {
            (Add(x, k), Add(y, j)) if k == j => (x, y, k, "/Add/0"),
            (Add(k, x), Add(j, y)) if k == j => (x, y, k, "/Add/1"),
            (Mul(k, x), Mul(j, y)) if k == j => (x, y, k, "/Mul/1"),
            _ => return Err("context mismatch".into()),
        };
        if !matches!(&**k, Int(_)) || !((**x == l && **y == r) || (**x == r && **y == l)) {
            return Err("wrong edit".into());
        }
        Ok(path.into())
    }
}

fn pure(e: &Expr) -> bool {
    match e {
        Var(_, Space::Quantity { .. }) | Transfer(_) => false,
        Add(x, y) | Mul(x, y) | Div(x, y) | Pow(x, y) | Eq(x, y) | Lt(x, y) | Le(x, y) => {
            pure(x) && pure(y)
        }
        Sum(_, _, x) | Index(_, x) | Sqrt(x) | Cos(x) | Sin(x) | Log(x) | Neg(x) => pure(x),
        Int(_) | Rat(..) | Var(..) | Bound(_) => true,
    }
}
