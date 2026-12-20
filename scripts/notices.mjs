// Use the locked Wasm build graph, including build scripts and proc macros.
// Cargo metadata supplies source paths but also contains unrelated packages.
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";

const run = (bin, ...args) =>
  execFileSync(bin, args, {
    encoding: "utf8",
    maxBuffer: 16 * 1024 * 1024,
  }).trim();
const target = "wasm32-unknown-unknown";
const revision =
  process.env.GENERATORS_COMMIT ?? run("git", "rev-parse", "HEAD");
if (!/^[a-f0-9]{40}$/.test(revision))
  throw Error("Expected full generators Git SHA");
const graph = run(
  "cargo",
  "tree",
  "--locked",
  "-p",
  "inkcommons-gen-wasm",
  "--target",
  target,
  "-e",
  "normal,build",
  "--prefix",
  "none",
  "--format",
  "{p}",
);
const keys = new Set(
  graph.split(/\r?\n/).map((line) => {
    const match = /^([\w-]+) v(\S+)/.exec(line);
    if (!match) throw Error("Unexpected cargo tree line: " + line);
    return match[1] + " " + match[2];
  }),
);
const { packages, workspace_members } = JSON.parse(
  run(
    "cargo",
    "metadata",
    "--locked",
    "--format-version",
    "1",
    "--filter-platform",
    target,
  ),
);
const text = (path) =>
  readFileSync(path, "utf8").replaceAll("\r\n", "\n").trimEnd();
const project = text("LICENSE");
const output = [
  "InkCommons Generators · Wasm distribution",
  "Source: https://github.com/InkCommons/generators/commit/" + revision,
  "Target: " +
    target +
    " (normal and build dependencies, including procedural macros)",
  "Workspace crates",
];
const third = [];
for (const key of [...keys].sort()) {
  const matches = packages.filter((p) => p.name + " " + p.version === key);
  if (matches.length !== 1) throw Error("Missing or ambiguous package: " + key);
  const [p] = matches;
  if (workspace_members.includes(p.id)) {
    if (p.license !== "MIT") throw Error("Check workspace license: " + key);
    output.push(key + " (MIT)");
    continue;
  }
  const root = dirname(p.manifest_path);
  const dualUnicode =
    p.name === "unicode-ident" &&
    p.license === "(MIT OR Apache-2.0) AND Unicode-3.0";
  const licenses = [
    "MIT",
    "MIT OR Apache-2.0",
    "Apache-2.0 OR MIT",
    "MIT/Apache-2.0",
    "Unlicense OR MIT",
  ];
  if (!licenses.includes(p.license) && !dualUnicode)
    throw Error("Review license: " + key + " " + p.license);
  const file = ["generic-array", "slab", "zip"].includes(p.name)
    ? "LICENSE"
    : "LICENSE-MIT";
  const mit = text(join(root, file));
  if (!/permission is hereby granted/i.test(mit.replace(/\s+/g, " ")))
    throw Error("Missing MIT text: " + key);
  third.push(
    "",
    key,
    "https://crates.io/crates/" + p.name + "/" + p.version,
    "Declared: " + p.license,
    "Distributed under: " + (dualUnicode ? "MIT AND Unicode-3.0" : "MIT"),
    "",
    mit,
  );
  if (dualUnicode) third.push("", text(join(root, "LICENSE-UNICODE")));
}
output.push(
  "",
  project,
  "",
  "Third-party crates",
  ...third,
  "",
  "STIX Two Math",
  text("playground/vendor/VERSION"),
  "",
  text("playground/vendor/OFL.txt"),
  "",
);
mkdirSync("dist", { recursive: true });
writeFileSync("dist/LICENSE", project + "\n");
writeFileSync("dist/THIRD_PARTY_NOTICES.txt", output.join("\n"));
console.log("Recorded " + keys.size + " crates for " + revision);
