//! Layout-only symbol graphs for InkCommons. Traverse exactly the Presentation
//! MathML produced here, including display fences and notation-specific signs.
use super::{Expr, render};
use inkcommons_gen_core::Result;
use roxmltree::{Document, Node};
use std::fmt::Write;

#[derive(Clone, Copy)]
struct Row {
    first: usize,
    last: usize,
}

#[derive(Default)]
struct Graph {
    labels: Vec<String>,
    edges: Vec<(usize, usize, &'static str)>,
}
impl Graph {
    fn symbol(&mut self, label: &str) -> Row {
        let id = self.labels.len();
        self.labels.push(label.to_owned());
        Row {
            first: id,
            last: id,
        }
    }
    fn append(&mut self, row: &mut Option<Row>, part: Row) {
        if let Some(previous) = row {
            self.edges.push((previous.last, part.first, "Right"));
            previous.last = part.last;
        } else {
            *row = Some(part)
        }
    }
    // Each recursive call allocates a fresh subtree. Its first baseline
    // symbol is the only one with no incoming edge until it is attached.
    fn attach(&mut self, base: Row, child: Node<'_, '_>, relation: &'static str) -> Result<()> {
        let target = self.visit(child)?;
        self.edges.push((base.last, target.first, relation));
        Ok(())
    }
    fn visit(&mut self, node: Node<'_, '_>) -> Result<Row> {
        let children = node
            .children()
            .filter(|n| n.is_element())
            .collect::<Vec<_>>();
        let text = node.text().unwrap_or_default();
        match (node.tag_name().name(), children.as_slice()) {
            ("math" | "mrow", _) => {
                let mut row = None;
                for child in children {
                    // U+2062 separates adjacent factors without a visible mark.
                    if child.has_tag_name("mo") && child.text() == Some("\u{2062}") {
                        continue;
                    }
                    let item = self.visit(child)?;
                    self.append(&mut row, item);
                }
                row.ok_or_else(|| "empty baseline".into())
            }
            ("mn", []) if text.bytes().all(|c| c.is_ascii_digit()) => {
                let mut row = None;
                for digit in text.chars() {
                    let item = self.symbol(&digit.to_string());
                    self.append(&mut row, item);
                }
                row.ok_or_else(|| "empty number".into())
            }
            ("mi" | "mo", []) => {
                let label = match text {
                    "ln" => r"\ln",
                    "sin" => r"\sin",
                    "cos" => r"\cos",
                    "τ" => r"\tau",
                    "∑" => r"\sum",
                    "≤" => r"\leq",
                    "·" => r"\cdot",
                    "−" => "-",
                    "," => "COMMA",
                    "+" | "/" | "=" | "<" | "(" | ")" => text,
                    s if s.len() == 1 && s.as_bytes()[0].is_ascii_alphabetic() => s,
                    _ => return Err(format!("unsupported SymLG symbol {text:?}")),
                };
                Ok(self.symbol(label))
            }
            ("mfrac", [num, den]) => {
                let bar = self.symbol("-");
                self.attach(bar, *num, "Above")?;
                self.attach(bar, *den, "Below")?;
                Ok(bar)
            }
            ("msqrt", [body]) => {
                let root = self.symbol(r"\sqrt");
                self.attach(root, *body, "Inside")?;
                Ok(root)
            }
            (tag @ ("msub" | "msup"), [base, script]) => {
                let head = self.visit(*base)?;
                self.attach(head, *script, if tag == "msub" { "Sub" } else { "Sup" })?;
                Ok(head)
            }
            ("munderover", [base, lo, hi])
                if base.has_tag_name("mo") && base.text() == Some("∑") =>
            {
                let head = self.visit(*base)?;
                self.attach(head, *lo, "Below")?;
                self.attach(head, *hi, "Above")?;
                Ok(head)
            }
            (tag, _) => Err(format!("unsupported SymLG presentation {tag}")),
        }
    }
    fn encode(self) -> String {
        let mut out = String::from("# InkCommons layout only, inkcommons-math/2\n");
        for (i, label) in self.labels.iter().enumerate() {
            writeln!(out, "O, s{i}, {label}, 1.0").unwrap()
        }
        for (parent, child, relation) in self.edges {
            writeln!(out, "R, s{parent}, s{child}, {relation}, 1.0").unwrap()
        }
        out
    }
}

/// Export the intended visible symbols and spatial relations before writing.
/// Symbol IDs are local to the graph. No stroke IDs or sample IDs are assigned.
pub fn symlg(expr: &Expr, notation: &str) -> Result<String> {
    let view = render(expr, notation)?;
    let xml = Document::parse(&view.mathml).map_err(|e| e.to_string())?;
    let mut graph = Graph::default();
    graph.visit(xml.root_element())?;
    Ok(graph.encode())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unknown_presentation_fails_closed() {
        for input in [
            "<mrow/>",
            "<mo>?</mo>",
            "<mfrac><mn>3</mn></mfrac>",
            "<mspace/>",
        ] {
            let doc = Document::parse(input).unwrap();
            assert!(Graph::default().visit(doc.root_element()).is_err());
        }
    }
}
