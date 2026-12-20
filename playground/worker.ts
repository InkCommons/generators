import init, { generate, replay } from "./bindings.js";
const ready = init();
globalThis.onmessage = async ({ data }) => {
  try {
    await ready;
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
