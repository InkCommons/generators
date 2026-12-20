//! A small compositional grammar with number and gender agreement.
#![forbid(unsafe_code)]
use inkcommons_gen_core::*;
use serde::Deserialize;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;
use unicode_segmentation::UnicodeSegmentation;
pub struct Text;
#[derive(Deserialize)]
struct Lexicon {
    nouns: Vec<[String; 3]>,
    adjectives: Vec<[String; 2]>,
    motion: Vec<[String; 2]>,
    observation: Vec<[String; 2]>,
    places: Vec<String>,
    times: Vec<String>,
}
fn lexicon(lang: &str) -> Result<&'static Lexicon> {
    static ALL: OnceLock<BTreeMap<String, Lexicon>> = OnceLock::new();
    ALL.get_or_init(|| serde_json::from_str(include_str!("../lexicon-v1.json")).unwrap())
        .get(lang)
        .ok_or("unsupported text language".into())
}
#[derive(serde::Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Noun {
    stem: usize,
    plural: bool,
    adj: Option<usize>,
}
#[derive(serde::Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sentence {
    subject: Noun,
    verb: usize,
    object: Option<Noun>,
    place: Option<usize>,
    time: Option<usize>,
    emphatic: bool,
}
fn pick<T>(v: &[T], i: usize) -> Result<&T> {
    v.get(i).ok_or("unknown vocabulary index".into())
}
fn choose(r: &mut Rng, n: usize) -> usize {
    r.index(n as u32) as usize
}
fn noun(l: &Lexicon, n: &Noun, fr: bool) -> Result<String> {
    let forms = pick(&l.nouns, n.stem)?;
    let word = &forms[usize::from(n.plural)];
    let f = forms[2] == "f";
    let article = if !fr {
        "the "
    } else if n.plural {
        "les "
    } else if word.starts_with(['a', 'é']) {
        "l’"
    } else if f {
        "la "
    } else {
        "le "
    };
    let Some(i) = n.adj else {
        return Ok(format!("{article}{word}"));
    };
    let a = &pick(&l.adjectives, i)?[usize::from(f)];
    let ending = if n.plural && !a.ends_with(['s', 'x']) {
        "s"
    } else {
        ""
    };
    Ok(if fr {
        format!("{article}{word} {a}{ending}")
    } else {
        format!("{article}{a} {word}")
    })
}
fn features(s: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for c in s.chars() {
        out.insert(format!("character:{c}"));
        if ".,!’".contains(c) {
            out.insert(format!("punctuation:{c}"));
        }
    }
    for g in s.graphemes(true) {
        out.insert(format!("grapheme:{g}"));
    }
    for w in s.unicode_words() {
        out.insert(format!("word-length:{}", w.graphemes(true).count()));
    }
    out
}
impl Generator for Text {
    fn spec(&self, c: &Config) -> Result<Spec> {
        if c.domain != "natural-language"
            || c.strategy == Strategy::Adversarial
            || c.mode != "expression"
            || !c.weights.is_empty()
        {
            return Err("text requires expression mode without math rules or contrasts".into());
        }
        let families: Vec<_> = ["motion", "observation"]
            .into_iter()
            .filter(|&f| c.topic == "all" || c.topic == f)
            .map(String::from)
            .collect();
        if families.is_empty() {
            return Err("unknown text topic".into());
        }
        let lex = lexicon(&c.language)?;
        let mut targets = features(if c.language == "fr" {
            "le la l’ les Le La L’ Les., !"
        } else {
            "The the.,!"
        });
        for word in lex
            .nouns
            .iter()
            .flat_map(|x| &x[..2])
            .chain(lex.adjectives.iter().flatten())
            .chain(lex.motion.iter().flatten())
            .chain(lex.observation.iter().flatten())
            .chain(&lex.places)
            .chain(&lex.times)
        {
            targets.extend(features(word))
        }
        targets.extend((1..=15).map(|k| format!("word-length:{k}")));
        Ok(Spec {
            targets,
            families,
            ..Default::default()
        })
    }
    fn draw(&self, c: &Config, r: &mut Rng, f: &str, level: u32) -> Result<Vec<Draft>> {
        let l = lexicon(&c.language)?;
        let make = |r: &mut Rng, adj| Noun {
            stem: choose(r, l.nouns.len()),
            plural: r.index(2) == 1,
            adj: if adj {
                Some(choose(r, l.adjectives.len()))
            } else {
                None
            },
        };
        let sentence = Sentence {
            subject: make(r, level >= 2),
            verb: choose(
                r,
                if f == "motion" {
                    l.motion.len()
                } else {
                    l.observation.len()
                },
            ),
            object: (f == "observation").then(|| make(r, level >= 4)),
            place: (level >= 3).then(|| choose(r, l.places.len())),
            time: (level >= 4).then(|| choose(r, l.times.len())),
            emphatic: level == 5,
        };
        if sentence
            .object
            .as_ref()
            .is_some_and(|o| o.stem == sentence.subject.stem)
        {
            return Err("ambiguous repeated subject".into());
        }
        Ok(vec![Draft {
            kind: "text".into(),
            ast: serde_json::to_value(sentence).unwrap(),
            evidence: json!({"language":c.language,"agreement":"v1"}),
            rules: vec![f.into(), format!("sentence-{level}")],
        }])
    }
    fn inspect(&self, d: &Draft, c: &Config) -> Result<View> {
        let l = lexicon(&c.language)?;
        let fr = c.language == "fr";
        let s: Sentence =
            serde_json::from_value(d.ast.clone()).map_err(|_| "invalid sentence tree")?;
        let forms = if s.object.is_some() {
            &l.observation
        } else {
            &l.motion
        };
        let verb = &pick(forms, s.verb)?[usize::from(s.subject.plural)];
        let mut plain = format!("{} {verb}", noun(l, &s.subject, fr)?);
        if let Some(o) = &s.object {
            plain.push(' ');
            plain.push_str(&noun(l, o, fr)?)
        }
        if let Some(i) = s.place {
            plain.push(' ');
            plain.push_str(pick(&l.places, i)?)
        }
        if let Some(i) = s.time {
            plain = format!("{}, {plain}", pick(&l.times, i)?)
        } else {
            plain.replace_range(..1, &plain[..1].to_uppercase())
        }
        plain.push_str(if !s.emphatic {
            "."
        } else if fr {
            " !"
        } else {
            "!"
        });
        let band = 1
            + u32::from(s.subject.adj.is_some())
            + u32::from(s.place.is_some())
            + u32::from(s.time.is_some())
            + u32::from(s.emphatic);
        let nodes = plain.unicode_words().count() as u32;
        let key = format!(
            "{}:{band}:{}:{}",
            c.language,
            s.object.is_some(),
            s.subject.plural
        );
        Ok(View {
            features: features(&plain),
            pattern_key: key.clone(),
            structural_key: key,
            width: plain.graphemes(true).count() as u32,
            plain,
            nodes,
            depth: 3,
            band,
            score: nodes + 10000 * (band - 1),
            ..Default::default()
        })
    }
}
