import Ajv from "ajv";
import { readFileSync } from "node:fs";
const schema = new Ajv().compile(
  JSON.parse(readFileSync("schema/icg-v1.schema.json", "utf8")),
);
import { execFileSync } from "node:child_process";
import assert from "node:assert/strict";
import { writeFileSync } from "node:fs";
const cli = "target/release/inkcommons-gen-cli";
const invoke = (op, input) =>
  execFileSync(cli, [op], {
    input,
    encoding: "utf8",
    maxBuffer: 24 * 1024 * 1024,
  });
const batch = (c) => JSON.parse(invoke("batch", JSON.stringify(c)));
function verify(b) {
  for (const r of b.records)
    assert.ok(schema(r), JSON.stringify(schema.errors?.slice(-2)));
  const lines = b.records.map((r) => JSON.stringify(r) + "\n").join("");
  if (!lines) return;
  assert.equal(invoke("replay", lines), lines);
  assert.equal(
    new Set(b.records.map((r) => r.presentation_key)).size,
    b.records.length,
  );
  for (const r of b.records)
    assert.equal(r.view.mathml.startsWith("<math "), true);
}
for (const language of ["fr", "en"]) {
  const b = batch({
    domain: "natural-language",
    count: 50,
    language,
    level: 5,
  });
  for (const r of b.records)
    assert.ok(schema(r), JSON.stringify(schema.errors?.slice(-2)));
}
const modes = ["expression", "identity", "open", "evaluated"];
const strategies = [
  "random",
  "balanced",
  "coverage",
  "progressive",
  "adversarial",
];
const reasons = {};
const stats = {
  requests: 0,
  accepted: 0,
  records: 0,
  exhausted: 0,
  attempts: 0,
  rejected: 0,
  duplicates: 0,
};
for (let i = 0; i < 200; i++) {
  const c = {
    count: 50,
    seed: String(10000 + i),
    strategy: strategies[i % 5],
    level: 1 + (Math.floor(i / 5) % 5),
    digits: 2,
    depth: 9 + (i % 4),
    nodes: i % 2 ? 40 : 63,
    width: i % 3 === 0 ? 36 : 100,
  };
  if (i % 5 < 3) c.mode = modes[Math.floor(i / 5) % 4];
  if (i % 10 < 4)
    Object.assign(c, {
      domain: i % 2 ? "physics" : "engineering",
      mode: i % 3 === 0 && i % 5 !== 3 ? "model" : "expression",
    });
  const b = batch(c);
  verify(b);
  const r = b.report;
  stats.requests += r.requested;
  if (r.accepted !== r.requested) {
    const k = [
      c.domain || "mathematics",
      c.mode || "expression",
      c.strategy,
      r.exhaustion.split("(").pop(),
    ].join(" ");
    reasons[k] = (reasons[k] || 0) + r.requested - r.accepted;
  }
  stats.accepted += r.accepted;
  stats.records += r.records;
  stats.exhausted += r.requested - r.accepted;
  stats.rejected += Object.values(r.rejected).reduce((a, b) => a + b, 0);
  stats.attempts += r.attempts;
  stats.duplicates += r.rejected["presentation duplicate"] || 0;
}
console.log(stats, reasons);
assert.equal(stats.requests, 10000);
const large = batch({ count: 500, level: 4 });
verify(large);
assert.equal(large.records.length, 500);
console.log("500 unique", large.report.distinct_patterns, "patterns");
const quotas = batch({
  count: 103,
  strategy: "balanced",
  families: {
    arithmetic: 1,
    polynomial: 1,
    rational: 1,
    functions: 1,
    powers: 1,
  },
});
assert.deepEqual(
  Object.values(quotas.report.observed).sort(),
  [20, 20, 21, 21, 21],
);
const records = [],
  configs = [];
let html =
  '<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>InkCommons · Sample sheet</title><style>body{margin:2rem auto;max-width:60rem;font:18px system-ui;color:#243233;background:#fffdf7}section{display:flex;flex-wrap:wrap;gap:12px}article{padding:1rem;background:white;border:1px solid #ccc;flex:auto;overflow:auto}math{font-size:1.55rem}p{font-size:14px}h2{color:#993516}</style><h1>InkCommons · Sample sheet</h1>';
for (const [i, strategy] of strategies.entries()) {
  const b = batch({
    seed: String(5000 + i),
    strategy,
    count: i === 4 ? 50 : 100,
    per_band: 20,
    level: i === 3 ? 1 : 3,
    digits: 3,
  });
  verify(b);
  const { coverage, distinct_patterns, rejected } = b.report;
  console.log(
    strategy,
    b.records.length,
    distinct_patterns,
    Object.values(coverage).map((g) => g.length),
    rejected["presentation duplicate"] || 0,
    b.report.exhaustion,
  );
  assert.equal(b.records.length, 100);
  records.push(...b.records);
  configs.push(b.records[0].config);
  html += "<h2>" + strategy + "</h2><section>";
  for (const r of b.records.filter((_, idx) =>
    strategy === "progressive" ? idx % 20 === 0 : idx < 8,
  )) {
    html +=
      "<article>" +
      r.view.mathml +
      "<p>" +
      r.family +
      " · " +
      r.view.assumptions.join(", ") +
      "</p></article>";
  }
  html += "</section>";
}
writeFileSync("examples/replay.json", JSON.stringify(configs, null, 2) + "\n");
writeFileSync(
  "examples/references.jsonl",
  records.map((r) => JSON.stringify(r) + "\n").join(""),
);
writeFileSync("examples/gallery.html", html + "</html>\n");
