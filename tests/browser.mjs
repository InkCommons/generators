import { serve } from "../scripts/serve.mjs";
import { chromium } from "playwright";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdir, readFile, readdir } from "node:fs/promises";
import { gzipSync } from "node:zlib";
import { cpus } from "node:os";
const { server, url } = await serve();
const browser = await chromium.launch();
const errors = [];
try {
  const ctx = await browser.newContext({
    viewport: { width: 1280, height: 850 },
    permissions: ["clipboard-read", "clipboard-write"],
  });
  const page = await ctx.newPage();
  ctx.on("request", (req) => {
    if (!req.url().startsWith(url)) errors.push(req.url());
  });
  page.on("pageerror", (err) => errors.push(err.message));
  page.setDefaultTimeout(10000);
  const start = performance.now();
  await page.goto(url);
  await page.waitForSelector("math");
  const cold = performance.now() - start;
  await page.evaluate(async () => {
    const { Generators, attachReference } = await import("./api.js");
    window.host = new Generators();
    const first = (await host.generate({})).records[0];
    const xml = attachReference('<ink xmlns="http://www.w3.org/2003/InkML"/>', {
      ...first,
      view: { ...first.view, latex: "x<y & z" },
    });
    if (!xml.includes("x&lt;y &amp; z") || !xml.includes(first.id))
      throw Error("escaping");
  });
  const times = [];
  const strategies = [
    "random",
    "balanced",
    "coverage",
    "progressive",
    "adversarial",
  ];
  for (let i = 0; i < 100; i++) {
    const c = {
      strategy: strategies[i % 5],
      count: 6,
      seed: String(1000 + i),
      level: 1 + (i % 3),
    };
    if (i % 5 !== 4 && i % 4 === 0) c.domain = "scientific";
    if (i % 5 !== 4 && i % 4 === 1)
      Object.assign(c, {
        domain: "natural-language",
        language: i % 8 === 1 ? "fr" : "en",
      });
    const native = execFileSync(
      "target/release/inkcommons-gen-cli",
      ["batch"],
      { input: JSON.stringify(c), encoding: "utf8" },
    );
    const [wasm, t] = await page.evaluate(async (cfg) => {
      const begin = performance.now(),
        b = await host.generate(cfg);
      return [JSON.stringify(b), performance.now() - begin];
    }, c);
    assert.ok(native === wasm, "parity " + i);
    assert.equal(JSON.parse(wasm).report.accepted, c.count);
    times.push(t);
  }
  console.log("100 byte-equal batches");
  await page.evaluate(async () => {
    const { chooseTextLocally } = await import("./api.js");
    let calls = 0;
    const engine = {
      availability: async () => "available",
      create: async () => ({
        prompt: async () => {
          calls++;
          return "1";
        },
        destroy() {},
      }),
    };
    const refs = await host.generate({ domain: "natural-language", count: 3 });
    if (
      calls !== 0 ||
      (await chooseTextLocally(refs.records, engine)).id !==
        refs.records[1].id ||
      calls !== 1
    )
      throw Error("lazy selector");
    const math = await host.generate({
      engine: "constraint-based",
      topic: "functions",
      goals: { radical: 1 },
      count: 3,
    });
    if (
      math.records.length !== 3 ||
      math.records.some((r) => !r.view.features.includes("radical"))
    )
      throw Error("constraints");
    if (
      (await chooseTextLocally(math.records, engine).then(
        () => true,
        () => false,
      )) ||
      calls !== 1
    )
      throw Error("domain boundary");
    const active = host.generate(
      { strategy: "coverage", count: 500, pool: 32 },
      (n) => {
        if (n === 1) host.cancel();
      },
    );
    if (
      await active.then(
        () => true,
        (e) => e.name !== "AbortError",
      )
    )
      throw Error("mid-flight cancellation");
    if (!(await host.generate({})).records.length) throw Error("restart");
  });
  await page.evaluate(async () => {
    const b = await host.generate({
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
    if (
      Object.values(b.report.observed).some((n) => n < 20 || n > 21) ||
      b.report.accepted !== 103
    )
      throw Error("quota");
    for (const mode of ["open", "evaluated", "identity"])
      if (!(await host.generate({ mode })).records.length) throw Error(mode);
    for (const topic of ["mechanics", "circuits", "control"]) {
      const model = await host.generate({
        domain: "scientific",
        mode: "model",
        topic,
      });
      const lines = host.export(model.records);
      await host.validate(lines);
      let bad = JSON.parse(lines);
      const corrupt = (v) => {
        if (v?.Quantity) v.Quantity.dimensions.fill(7);
        else if (v && typeof v === "object") Object.values(v).forEach(corrupt);
      };
      corrupt(bad.prompt.ast);
      if (
        await host.validate(JSON.stringify(bad)).then(
          () => true,
          () => false,
        )
      )
        throw Error("accepted bad model");
    }
    const pairs = await host.generate({ count: 50, strategy: "adversarial" });
    if (new Set(pairs.records.map((v) => v.pair.class)).size !== 4)
      throw Error("missing pair");
    if (
      host.export(await host.replay(host.export(pairs.records))) !==
      host.export(pairs.records)
    )
      throw Error("pair replay");
    const progressive = await host.generate({
      count: 10,
      per_band: 2,
      strategy: "progressive",
    });
    if (
      progressive.records.some((r, i) => r.view.band !== 1 + Math.floor(i / 2))
    )
      throw Error("trajectory");
    const cover = async () =>
      JSON.stringify(await host.generate({ count: 5, strategy: "coverage" }));
    if ((await cover()) !== (await cover())) throw Error("reset");
    window.large = (await host.generate({ count: 500, level: 4 })).records;
    if (large.length !== 500) throw Error("short batch");
  });
  for (const width of [360, 1280]) {
    await page.setViewportSize({ width, height: 850 });
    await page.evaluate(async () => {
      const { renderInto, fit } = await import("./display.js");
      const box = document.querySelector(".formula");
      await document.fonts.ready;
      for (const r of large) {
        renderInto(box, r);
        fit(box);
        if (
          !box.querySelector("math") ||
          box.querySelector("merror,parsererror") ||
          box.scrollWidth > box.clientWidth + 1 ||
          box.scrollHeight > box.clientHeight + 1
        )
          throw Error(
            "render " +
              r.view.latex +
              JSON.stringify([
                box.scrollWidth,
                box.clientWidth,
                box.scrollHeight,
                box.clientHeight,
                box.firstChild.getBoundingClientRect(),
              ]),
          );
      }
      if (document.body.scrollWidth > innerWidth) throw Error("viewport");
    });
  }
  await page.click("#replay");
  await page.waitForSelector("#go:enabled");
  const text = await page.textContent("#stage");
  await page.selectOption("#strategy", "coverage");
  await page.fill("#count", "500");
  await page.evaluate(() => {
    document.querySelector("#go").click();
    document.querySelector("#cancel").click();
  });
  assert.equal(text, await page.textContent("#stage"));
  await page.fill("#count", "15");
  await mkdir("examples/screens", { recursive: true });
  for (const s of strategies) {
    await page.selectOption("#strategy", s);
    await page.click("#go");
    await page.waitForSelector("#go:enabled");
    assert.equal(await page.textContent("#error"), "");
    await page.screenshot({ path: "examples/screens/" + s + ".png" });
  }
  await page.click("#select");
  const download = page.waitForEvent("download");
  await page.click("#download");
  assert.equal(
    (await readFile(await (await download).path(), "utf8")).trim().split("\n")
      .length,
    2,
  );
  const graphDownload = page.waitForEvent("download");
  await page.click("#symlg");
  const zipped = await graphDownload;
  assert.ok(zipped.suggestedFilename().endsWith(".zip"));
  const nativeZip = execFileSync(
    "target/release/inkcommons-gen-cli",
    ["symlg-zip"],
    { input: await readFile(await (await download).path()) },
  );
  assert.deepEqual(await readFile(await zipped.path()), nativeZip);
  await page.selectOption("#domain", "natural-language");
  await page.click("#go");
  await page.waitForSelector("#go:enabled");
  assert.ok(await page.isHidden("#symlg"));
  await page.evaluate(async () => {
    await navigator.serviceWorker.ready;
  });
  await ctx.setOffline(true);
  await page.reload();
  const notices = await page.evaluate(async () => {
    const link = document.querySelector("footer a");
    const response = await fetch(link.href);
    if (!response.ok) throw new Error("Offline notices missing");
    return response.text();
  });
  assert.match(notices, /generators\/commit\/[a-f0-9]{40}/);
  assert.match(notices, /inkcommons-gen-wasm \d/);
  assert.match(notices, /serde \d/);
  assert.match(notices, /\nzip \d/);
  assert.match(notices, /\nroxmltree \d/);
  assert.match(notices, /UNICODE LICENSE V3/i);
  assert.match(notices, /SIL OPEN FONT LICENSE/i);
  await page.waitForSelector("math");
  await page.click("#go");
  await page.waitForSelector("#go:enabled");
  await page.click("#select");
  const lgDownload = page.waitForEvent("download");
  await page.click("#symlg");
  const single = await lgDownload;
  assert.match(single.suggestedFilename(), /^[a-f0-9]{64}-0-0[.]lg$/);
  const graph = await readFile(await single.path(), "utf8");
  assert.ok(graph.includes("O, s0, "));
  assert.ok(
    graph
      .split("\n")
      .filter((l) => l.startsWith("O,"))
      .every((l) => l.split(",").length === 4),
  );
  assert.deepEqual(errors, []);
  const sizes = await Promise.all(
    (await readdir("dist"))
      .filter((s) => !s.endsWith(".ts"))
      .map(async (f) => gzipSync(await readFile("dist/" + f)).length),
  );
  times.sort((a, b) => a - b);
  console.log({
    browser: browser.version(),
    cpu: cpus()[0].model,
    cold,
    p50: times[49],
    p95: times[94],
    gzip: sizes.reduce((a, b) => a + b),
    offline: true,
  });
} finally {
  await browser.close();
  server.close();
}
