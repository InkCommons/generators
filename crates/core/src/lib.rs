//! Portable session scheduler. No host capabilities or global mutable state.
#![forbid(unsafe_code)]
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap as Map, BTreeSet as Set};
pub type Result<T> = std::result::Result<T, String>;
pub const VERSION: &str = "icg/1";
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Default, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Strategy {
    #[default]
    Random,
    Balanced,
    Coverage,
    Progressive,
    Adversarial,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub version: String,
    pub seed: String,
    pub domain: String,
    pub strategy: Strategy,
    pub engine: String,
    pub mode: String,
    pub language: String,
    pub topic: String,
    pub notation: String,
    pub count: u32,
    pub level: u32,
    pub per_band: u32,
    pub nodes: u32,
    pub depth: u32,
    pub digits: u32,
    pub exponent: u32,
    pub width: u32,
    pub attempts: u32,
    pub pool: u32,
    pub pattern_cap: u32,
    pub families: Map<String, u32>,
    pub weights: Map<String, u32>,
    pub goals: Map<String, u32>,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            version: VERSION.into(),
            seed: "1".into(),
            domain: "mathematics".into(),
            strategy: Strategy::Random,
            engine: "probabilistic-grammar".into(),
            mode: "expression".into(),
            language: "fr".into(),
            topic: "all".into(),
            notation: "stacked".into(),
            count: 1,
            level: 1,
            per_band: 3,
            nodes: 63,
            depth: 12,
            digits: 2,
            exponent: 4,
            width: 100,
            attempts: 48,
            pool: 8,
            pattern_cap: 500,
            families: Map::new(),
            weights: Map::new(),
            goals: Map::new(),
        }
    }
}
impl Config {
    pub fn validate(&self) -> Result<()> {
        if self.version != VERSION
            || !matches!(
                self.engine.as_str(),
                "probabilistic-grammar" | "constraint-based"
            )
        {
            return Err("unsupported grammar version or engine".into());
        }
        if self.seed.len() > 20
            || self.seed.is_empty()
            || !self.seed.bytes().all(|n| n.is_ascii_digit())
            || self.seed.parse::<u64>().is_err()
        {
            return Err("seed must be a decimal u64 string".into());
        }
        for (name, n, max) in [
            ("count", self.count, 500),
            ("nodes", self.nodes, 255),
            ("depth", self.depth, 24),
            ("level", self.level, 5),
            ("digits", self.digits, 3),
            ("exponent", self.exponent, 9),
            ("width", self.width, 512),
            ("attempts", self.attempts, 128),
            ("pool", self.pool, 32),
            ("pattern_cap", self.pattern_cap, 500),
            ("per_band", self.per_band, 500),
        ] {
            if !(1..=max).contains(&n) {
                return Err(format!("{name} must be 1..{max}"));
            }
        }
        if !matches!(self.notation.as_str(), "stacked" | "inline")
            || !matches!(self.language.as_str(), "fr" | "en")
        {
            return Err("unsupported notation or language".into());
        }
        if self.engine == "constraint-based" {
            if self.goals.is_empty() || self.goals.values().any(|w| *w > 1) {
                return Err(
                    "provide a goal map with 1 for required and 0 for forbidden features".into(),
                );
            }
        } else if self.strategy != Strategy::Coverage && !self.goals.is_empty() {
            return Err("goals require coverage".into());
        }
        if self.families.len() > 32
            || self.weights.len() > 128
            || self.goals.len() > 512
            || self
                .families
                .values()
                .chain(self.weights.values())
                .chain(self.goals.values())
                .any(|&w| w > 1000000)
        {
            return Err("too many overrides or weight above 1000000".into());
        }
        Ok(())
    }
}
/// SplitMix64. Rejection above a multiple of the requested range avoids modulo bias.
pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> u64 {
        let limit = u64::MAX - u64::MAX % n;
        loop {
            let x = self.next();
            if x < limit {
                return x % n;
            }
        }
    }
    pub fn index(&mut self, n: u32) -> u32 {
        assert!(n > 0);
        self.below(n.into()) as u32
    }
    pub fn choose<'a, T>(&mut self, values: &'a [T]) -> &'a T {
        &values[self.index(values.len() as u32) as usize]
    }
    pub fn weighted(&mut self, w: &[u64]) -> Result<usize> {
        let sum = total(w)?;
        let mut pick = self.below(sum);
        for (i, &k) in w.iter().enumerate() {
            if pick < k {
                return Ok(i);
            }
            pick -= k
        }
        unreachable!()
    }
}
fn total(w: &[u64]) -> Result<u64> {
    w.iter()
        .try_fold(0u64, |sum, &v| sum.checked_add(v))
        .filter(|&n| n != 0)
        .ok_or("no feasible positive weights or weight overflow".into())
}
/// Largest remainder allocation with stable input order ties.
pub fn quotas(w: &[u64], n: u32) -> Result<Vec<u32>> {
    let sum = u128::from(total(w)?);
    let mut q = Vec::new();
    let mut order = Vec::new();
    for (i, &v) in w.iter().enumerate() {
        let scaled = u128::from(n) * u128::from(v);
        q.push((scaled / sum) as u32);
        order.push((std::cmp::Reverse(scaled % sum), i));
    }
    order.sort();
    for (_, i) in order.into_iter().take((n - q.iter().sum::<u32>()) as usize) {
        q[i] += 1
    }
    Ok(q)
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Draft {
    pub ast: Value,
    pub kind: String,
    pub evidence: Value,
    pub rules: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct View {
    pub latex: String,
    pub mathml: String,
    pub plain: String,
    pub assumptions: Vec<String>,
    pub features: Set<String>,
    pub structural_key: String,
    pub pattern_key: String,
    pub nodes: u32,
    pub depth: u32,
    pub spatial: u32,
    pub fractions: u32,
    pub scripts: u32,
    pub bounds: u32,
    pub width: u32,
    pub score: u32,
    pub band: u32,
}
impl View {
    pub fn presentation(&self) -> &str {
        if self.latex.is_empty() {
            &self.plain
        } else {
            &self.latex
        }
    }
}
#[derive(Debug, Clone, Default)]
pub struct Spec {
    pub families: Vec<String>,
    pub targets: Set<String>,
    pub unreachable: Set<String>,
}
pub trait Generator {
    fn spec(&self, c: &Config) -> Result<Spec>;
    fn draw(&self, c: &Config, r: &mut Rng, family: &str, band: u32) -> Result<Vec<Draft>>;
    fn inspect(&self, d: &Draft, c: &Config) -> Result<View>;
    fn contrast(&self, _a: &Draft, _b: &Draft, _family: &str) -> Result<String> {
        Err("unsupported contrast".into())
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pair {
    pub id: String,
    pub class: String,
    pub path: String,
    pub order: u32,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub id: String,
    pub position: u32,
    pub config: Config,
    pub family: String,
    pub target_band: u32,
    pub explanation: String,
    pub pair: Option<Pair>,
    pub prompt: Draft,
    pub view: View,
    pub presentation_key: String,
    pub gained: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Coverage {
    pub covered: Vec<String>,
    pub pending: Vec<String>,
    pub unreachable: Vec<String>,
    pub unresolved: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Report {
    pub requested: u32,
    pub accepted: u32,
    pub records: u32,
    pub attempts: u32,
    pub rejected: Map<String, u32>,
    pub distinct_patterns: usize,
    pub allocations: Map<String, u32>,
    pub observed: Map<String, u32>,
    pub coverage: Coverage,
    pub exhaustion: Option<String>,
    pub reason_by_family: Map<String, String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Batch {
    pub records: Vec<Record>,
    pub report: Report,
}
pub fn digest(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}
pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
mod session;
pub use session::run;
