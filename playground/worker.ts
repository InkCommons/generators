import init, { generate, replay, symlg } from "./bindings.js";
const ready = init();
globalThis.onmessage = async ({ data }) => {
  try {
    await ready;
    if (data.op === "symlg" || data.op === "symlg-zip") {
      const value = symlg(data.input, data.op === "symlg-zip");
      postMessage({ value }, { transfer: [value.buffer] });
      return;
    }
    const value =
      data.op === "generate"
        ? JSON.parse(generate(data.input, (n) => postMessage({ progress: n })))
        : replay(data.input)
            .trimEnd()
            .split("\n")
            .map((s) => JSON.parse(s));
    postMessage({ value });
  } catch (e) {
    postMessage({ error: String(e) });
  }
};
