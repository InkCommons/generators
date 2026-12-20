use super::*;
struct Choice {
    family: String,
    values: Vec<(Draft, View)>,
    path: Option<String>,
    priority: (u64, std::cmp::Reverse<u64>),
}
fn validate_choice(
    g: &dyn Generator,
    c: &Config,
    band: u32,
    family: &str,
    mut drafts: Vec<Draft>,
    seen: &Set<String>,
    patterns: &Map<String, u32>,
) -> Result<Choice> {
    let path = match drafts.as_slice() {
        [a, b] if c.strategy == Strategy::Adversarial => Some(g.contrast(a, b, family)?),
        [_] if c.strategy != Strategy::Adversarial => None,
        _ => return Err("unexpected group size".into()),
    };
    let mut values: Vec<(Draft, View)> = vec![];
    for d in drafts.drain(..) {
        let v = g.inspect(&d, c)?;
        if c.engine == "constraint-based"
            && c.goals
                .iter()
                .any(|(t, w)| v.features.contains(t) != (*w == 1))
        {
            return Err("feature constraint".into());
        }
        if v.width > c.width || v.nodes > c.nodes || v.depth > c.depth {
            return Err("structure or estimated width exceeds budget".into());
        }
        if c.strategy == Strategy::Progressive && v.band != band {
            return Err("outside target band".into());
        }
        if seen.contains(v.presentation())
            || values
                .iter()
                .any(|(_, p)| p.presentation() == v.presentation())
        {
            return Err("presentation duplicate".into());
        }
        let copies = patterns.get(&v.pattern_key).copied().unwrap_or(0)
            + values
                .iter()
                .filter(|(_, p)| p.pattern_key == v.pattern_key)
                .count() as u32;
        if copies >= c.pattern_cap {
            return Err("pattern cap".into());
        }
        values.push((d, v));
    }
    Ok(Choice {
        family: family.to_owned(),
        values,
        path,
        priority: (0, std::cmp::Reverse(0)),
    })
}
/// Generate sequentially. Every invocation starts with empty coverage and a fresh PRNG.
pub fn run(g: &dyn Generator, c: &Config, mut progress: impl FnMut(u32)) -> Result<Batch> {
    c.validate()?;
    let spec = g.spec(c)?;
    if c.families.keys().any(|k| !spec.families.contains(k)) {
        return Err(format!(
            "invalid family, expected one of {:?}",
            spec.families
        ));
    }
    let weights: Vec<_> = spec
        .families
        .iter()
        .map(|name| {
            u64::from(
                c.families
                    .get(name)
                    .copied()
                    .unwrap_or(u32::from(c.families.is_empty())),
            )
        })
        .collect();
    let q = quotas(&weights, c.count)?;
    let mut allocated = vec![0u32; q.len()];
    if c.goals.keys().any(|k| !spec.targets.contains(k)) {
        return Err("unknown coverage target".into());
    }
    let targets = if c.goals.is_empty() || c.engine == "constraint-based" {
        spec.targets.clone()
    } else {
        c.goals
            .iter()
            .filter(|(_, w)| **w > 0)
            .map(|(k, _)| k.clone())
            .collect()
    };
    if c.strategy == Strategy::Coverage && targets.is_empty() {
        return Err("coverage requires positive target weights".into());
    }
    let mut hits = Map::<String, u32>::new();
    let mut visited = Set::new();
    let mut seen = Set::new();
    let mut patterns = Map::new();
    let mut rng = Rng::new(c.seed.parse().map_err(|_| "bad seed")?);
    let hash = digest(&serde_json::to_string(c).map_err(|_| "bad configuration")?);
    let mut batch = Batch::default();
    let report = &mut batch.report;
    report.requested = c.count;
    if c.strategy == Strategy::Balanced {
        report.allocations = spec
            .families
            .iter()
            .cloned()
            .zip(q.iter().copied())
            .collect()
    }
    for pos in 0..c.count {
        let band = if c.strategy == Strategy::Progressive {
            (c.level + pos / c.per_band).min(5)
        } else {
            c.level
        };
        let primary = if c.strategy == Strategy::Balanced {
            let i = (0..q.len())
                .filter(|&i| allocated[i] < q[i])
                .max_by_key(|&i| {
                    (
                        i64::from((pos + 1) * q[i]) - i64::from(allocated[i] * c.count),
                        std::cmp::Reverse(i),
                    )
                })
                .ok_or("quota mismatch")?;
            allocated[i] += 1;
            Some(i)
        } else {
            None
        };
        let mut winner: Option<Choice> = None;
        let mut valid = 0;
        let mut last_error = String::new();
        for _ in 0..c.attempts {
            report.attempts += 1;
            let i = if let Some(j) = primary {
                j
            } else {
                rng.weighted(&weights)?
            };
            let family = &spec.families[i];
            let draw = g
                .draw(c, &mut rng, family, band)
                .and_then(|d| validate_choice(g, c, band, family, d, &seen, &patterns));
            let mut choice = match draw {
                Ok(ch) => ch,
                Err(msg) => {
                    *report.rejected.entry(msg.clone()).or_default() += 1;
                    last_error = msg;
                    continue;
                }
            };
            valid += 1;
            let mut gain = 0;
            let mut repeat = 0;
            for tag in choice
                .values
                .iter()
                .flat_map(|(_, v)| v.features.iter())
                .collect::<Set<_>>()
            {
                if targets.contains(tag) {
                    visited.insert(tag.clone());
                    if let Some(n) = hits.get(tag) {
                        repeat += u64::from(*n)
                    } else {
                        gain += u64::from(*c.goals.get(tag).unwrap_or(&1));
                    }
                }
            }
            choice.priority = (gain, std::cmp::Reverse(repeat));
            if winner.as_ref().is_none_or(|x| choice.priority > x.priority) {
                winner = Some(choice)
            }
            if c.strategy != Strategy::Coverage || valid >= c.pool {
                break;
            }
        }
        let Some(mut choice) = winner else {
            report.exhaustion = Some(format!(
                "position {pos}: {} attempts exhausted ({last_error})",
                c.attempts
            ));
            report.reason_by_family.insert(
                primary.map_or_else(|| "session".to_string(), |j| spec.families[j].clone()),
                last_error,
            );
            if primary.is_some() {
                progress(pos + 1);
                continue;
            }
            break;
        };
        let family = choice.family;
        let explanation = match c.strategy {
            Strategy::Random => format!("Weighted family draw: {family}"),
            Strategy::Coverage => format!(
                "{} missing-target points among {valid} candidates. Repeat cost {}.",
                choice.priority.0, choice.priority.1.0
            ),
            Strategy::Progressive => format!("Target band {band}, {} prompts per band", c.per_band),
            Strategy::Adversarial => format!("Single visual contrast: {family}"),
            Strategy::Balanced => format!(
                "Interleaved quota for {family}: {}",
                report.allocations[&family]
            ),
        };
        let id = format!("{hash}-{pos}");
        if choice.path.is_some() && rng.index(2) == 1 {
            choice.values.reverse()
        }
        for (ordinal, (prompt, view)) in choice.values.into_iter().enumerate() {
            let mut gained = vec![];
            for t in view.features.intersection(&targets) {
                let count = hits.entry(t.clone()).or_default();
                if *count == 0 {
                    gained.push(t.clone())
                }
                *count += 1;
            }
            let presentation_key = view.presentation().to_string();
            seen.insert(presentation_key.clone());
            *patterns.entry(view.pattern_key.clone()).or_default() += 1;
            let pair = choice.path.as_ref().map(|path| Pair {
                id: id.clone(),
                class: family.clone(),
                path: path.clone(),
                order: ordinal as u32,
            });
            batch.records.push(Record {
                id: format!("{id}-{ordinal}"),
                position: pos,
                config: c.clone(),
                family: family.clone(),
                target_band: band,
                explanation: explanation.clone(),
                pair,
                prompt,
                view,
                presentation_key,
                gained,
            });
        }
        *report.observed.entry(family).or_default() += 1;
        report.accepted += 1;
        progress(pos + 1);
    }
    for t in targets {
        let cov = &mut report.coverage;
        if hits.contains_key(&t) {
            cov.covered.push(t)
        } else if visited.contains(&t) {
            cov.pending.push(t)
        } else if spec.unreachable.contains(&t) {
            cov.unreachable.push(t)
        } else {
            cov.unresolved.push(t)
        }
    }
    report.records = batch.records.len() as u32;
    report.distinct_patterns = patterns.len();
    Ok(batch)
}
