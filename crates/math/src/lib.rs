//! Typed real expressions, checked rewrite certificates and generative productions.
#![forbid(unsafe_code)]
use inkcommons_gen_core::*;
use serde::{Deserialize, Serialize};
mod check;
mod grammar;
mod layout;
mod render;
pub use check::{check, identity, validate};
pub use grammar::Math;
pub use layout::symlg;
pub use render::render;
/// SI order kg, m, s, A, K, mol, cd.
pub type Dimensions = [i8; 7];
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Space {
    Real,
    Positive,
    NonNegative,
    Quantity {
        dimensions: Dimensions,
        unit: String,
        sign: Sign,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sign {
    Real,
    NonNegative,
    Positive,
}
type Child = Box<Expr>;
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Expr {
    Int(i32),
    Rat(i32, i32),
    Var(String, Space),
    Bound(u16),
    Neg(Child),
    Add(Child, Child),
    Mul(Child, Child),
    Div(Child, Child),
    Pow(Child, Child),
    Log(Child),
    Sqrt(Child),
    Sin(Child),
    Cos(Child),
    Index(String, Child),
    Sum(u16, u8, Child),
    Eq(Child, Child),
    Lt(Child, Child),
    Le(Child, Child),
    Transfer(Child),
}
use Expr::*;
fn b(x: Expr) -> Child {
    Box::new(x)
}
fn add(a: Expr, c: Expr) -> Expr {
    Add(b(a), b(c))
}
fn mul(a: Expr, c: Expr) -> Expr {
    Mul(b(a), b(c))
}
fn pow(a: Expr, n: i32) -> Expr {
    Pow(b(a), b(Int(n)))
}
fn var(n: &str) -> Expr {
    Var(n.into(), Space::Real)
}
fn gcd(mut a: i32, mut b: i32) -> i32 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a.abs()
}
pub fn draft(e: Expr, kind: &str, evidence: serde_json::Value) -> Draft {
    Draft {
        ast: serde_json::to_value(e).expect("serializable tree"),
        kind: kind.into(),
        evidence,
        rules: vec![],
    }
}
