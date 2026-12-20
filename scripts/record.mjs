import { chromium } from "playwright";
import { execFileSync } from "node:child_process";
import { serve } from "./serve.mjs";
const { server, url } = await serve();
const browser = await chromium.launch();
try {
  const size = { width: 1280, height: 840 };
  const context = await browser.newContext({
    viewport: size,
    recordVideo: { dir: "artifacts", size },
  });
  const page = await context.newPage();
  await page.goto(url);
  await page.waitForSelector("math");
  await page.evaluate(() => document.fonts.ready);
  const pause = () => page.waitForTimeout(1450);
  async function session(
    domain,
    strategy,
    topic = "all",
    mode = "expression",
    level = "3",
  ) {
    for (const [id, value] of Object.entries({
      domain,
      strategy,
      mode,
      topic,
      level,
    })) {
      if (await page.isVisible("#" + id))
        await page.selectOption("#" + id, value);
    }
    await page.click("#go");
    await page.waitForSelector("#go:enabled");
    if (await page.innerText("#error"))
      throw Error(await page.innerText("#error"));
    await pause();
  }
  await pause();
  await page.click("#next");
  await pause();
  await session("mathematics", "balanced", "all", "identity");
  await session("mathematics", "progressive", "all", "expression", "1");
  for (let i = 0; i < 4; i++) {
    await page.click("#advance");
    await pause();
  }
  await session("mathematics", "adversarial", "radical-scope");
  await page.click("#select");
  await page.click("#next");
  await pause();
  await session("engineering", "balanced", "control", "model");
  await session("natural-language", "coverage");
  await page.selectOption("#language", "en");
  await page.click("#go");
  await pause();
  await page.click("#download");
  await pause();
  await context.close();
  const file = await page.video().path();
  execFileSync("ffmpeg", [
    "-loglevel",
    "error",
    "-y",
    "-threads",
    "1",
    "-i",
    file,
    "-c:v",
    "libx264",
    "-preset",
    "veryfast",
    "-threads",
    "1",
    "-pix_fmt",
    "yuv420p",
    "-movflags",
    "+faststart",
    "examples/playground.mp4",
  ]);
} finally {
  await browser.close();
  server.close();
}
