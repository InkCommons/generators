import { createHash } from "node:crypto";
import { readFile, writeFile } from "node:fs/promises";
const files = [
  "index.html",
  "style.css",
  "worker.js",
  "bindings.js",
  "bindings_bg.wasm",
  "api.js",
  "display.js",
  "app.js",
  "STIXTwoMath-Regular.woff2",
  "LICENSE",
  "OFL.txt",
  "THIRD_PARTY_NOTICES.txt",
];
const hash = createHash("sha256");
for (const f of files) hash.update(f).update(await readFile("dist/" + f));
const src = await readFile("playground/sw.js", "utf8");
await writeFile(
  "dist/sw.js",
  src
    .replace("ASSETS", JSON.stringify(["./", ...files]))
    .replace("VERSION", hash.update(src).digest("hex")),
);
