//! Shared transport between the two executable entry points. Domain crates
//! depend only on the portable core (science also uses the mathematical AST).
use inkcommons_gen_core::*;
use inkcommons_gen_math::Math;
use inkcommons_gen_science::Science;
use inkcommons_gen_text::Text;
use std::collections::BTreeMap;

fn domain(c: &Config) -> Result<&'static dyn Generator> {
    match c.domain.as_str() {
        "mathematics" => Ok(&Math),
        "natural-language" => Ok(&Text),
        "physics" | "engineering" | "scientific" => Ok(&Science),
        _ => Err("unknown domain".into()),
    }
}
pub fn generate(input: &str, progress: impl FnMut(u32)) -> Result<Batch> {
    if input.len() > 32768 {
        return Err("configuration exceeds 32 KiB".into());
    }
    let config: Config = serde_json::from_str(input).map_err(|e| e.to_string())?;
    run(domain(&config)?, &config, progress)
}
pub fn jsonl(records: &[Record]) -> Result<String> {
    let mut out = String::new();
    for r in records {
        out.push_str(&serde_json::to_string(r).map_err(|e| e.to_string())?);
        out.push('\n')
    }
    Ok(out)
}
/// Replay an ordered adaptive prefix from its seed, retaining a single
/// regenerated session. Compare complete records, including rendered data.
pub fn verify(input: &str) -> Result<Vec<Record>> {
    if input.len() > 64 * 1024 * 1024 {
        return Err("input exceeds 64 MiB".into());
    }
    let mut output = vec![];
    let mut index = BTreeMap::new();
    let mut cached = None;
    let mut spent = 0u64;
    for line in input.lines().filter(|s| !s.trim().is_empty()) {
        if line.len() > 128 * 1024 || output.len() >= 1000 {
            return Err("record or batch limit".into());
        }
        let r: Record = serde_json::from_str(line).map_err(|e| e.to_string())?;
        if Some(&r.config) != cached.as_ref() {
            r.config.validate()?;
            spent += u64::from(r.config.count) * u64::from(r.config.attempts);
            if spent > 256000 {
                return Err("validation work limit, split sessions".into());
            }
            let batch = generate(
                &serde_json::to_string(&r.config).map_err(|e| e.to_string())?,
                |_| {},
            )?;
            cached = Some(r.config.clone());
            index = batch
                .records
                .into_iter()
                .map(|p| (p.id.clone(), p))
                .collect();
        }
        let canonical = index.get(&r.id).ok_or("record not reproducible")?;
        if canonical != &r || domain(&r.config)?.inspect(&canonical.prompt, &r.config)? != r.view {
            return Err(format!(
                "invalid generated record at position {}",
                r.position
            ));
        }
        output.push(canonical.clone());
    }
    if output.is_empty() {
        return Err("no records".into());
    }
    let mut iter = output.iter();
    while let Some(record) = iter.next() {
        if let Some(pair) = &record.pair {
            let second = iter.next().and_then(|r| r.pair.as_ref());
            if pair.order != 0 || !second.is_some_and(|p| p.id == pair.id && p.order == 1) {
                return Err("include both members in presentation order".into());
            }
        }
    }
    Ok(output)
}

/// Export verified layouts atomically. Use a single LG file for one reference
/// or a stored ZIP for a selection. File names use replay-verified IDs only.
pub fn symlg(input: &str, archive: bool) -> Result<Vec<u8>> {
    use inkcommons_gen_math::{Expr, symlg as layout};
    use std::collections::BTreeSet;
    use std::io::{Cursor, Write};
    use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};
    let records = verify(input)?;
    if !archive && records.len() != 1 {
        return Err("expected one reference, use symlg-zip for a batch".into());
    }
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let mut ids = BTreeSet::new();
    for r in records {
        let id = r.id;
        if !ids.insert(id.clone()) {
            return Err(format!("duplicate reference {id}"));
        }
        if r.config.domain == "natural-language" {
            return Err(format!("{id}: text has no mathematical layout"));
        }
        let expr: Expr = serde_json::from_value(r.prompt.ast).map_err(|e| e.to_string())?;
        let graph = layout(&expr, &r.config.notation).map_err(|e| format!("{id}: {e}"))?;
        let contents = format!("# prompt-id {id}\n{graph}");
        if !archive {
            return Ok(contents.into_bytes());
        }
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        zip.start_file(format!("{id}.lg"), options)
            .map_err(|e| e.to_string())?;
        zip.write_all(contents.as_bytes())
            .map_err(|e| e.to_string())?;
    }
    Ok(zip.finish().map_err(|e| e.to_string())?.into_inner())
}
