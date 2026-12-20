import { Generators, type Config, type Batch, type Reference } from "./api.js";
import { fit, renderInto } from "./display.js";
const el = (id: string) => document.getElementById(id)!;
const field = (id: string) => el(id) as HTMLInputElement;
const value = (id: string) => field(id).value;
const show = (id: string, yes: boolean) => {
  el(id).closest("label")!.hidden = !yes;
};
function choices(id: string, values: string[]) {
  const old = value(id);
  el(id).replaceChildren(
    ...values.map(
      (v) =>
        new Option(v[0].toUpperCase() + v.slice(1).replaceAll("-", " "), v),
    ),
  );
  if (values.includes(old)) field(id).value = old;
  show(id, values.length > 1);
}
function configure() {
  const domain = value("domain"),
    math = domain === "mathematics",
    text = domain === "natural-language";
  choices("strategy", [
    "random",
    "balanced",
    "coverage",
    "progressive",
    ...(math ? ["adversarial"] : []),
  ]);
  const s = value("strategy"),
    paired = s === "adversarial",
    progressive = s === "progressive";
  choices("mode", [
    "expression",
    ...(text || paired || progressive
      ? []
      : math
        ? ["open", "identity", "evaluated"]
        : ["model"]),
  ]);
  const m = value("mode");
  const topics = text
    ? ["motion", "observation"]
    : math
      ? paired
        ? ["glyph", "attachment", "index-power", "radical-scope"]
        : progressive
          ? []
          : [
              ...(m === "open" ? [] : ["arithmetic"]),
              "rational",
              ...(m === "evaluated"
                ? []
                : [
                    "polynomial",
                    "powers",
                    "functions",
                    "indices",
                    ...(m === "identity" ? [] : ["sums"]),
                  ]),
            ]
      : [
          ...(domain === "engineering" ? [] : ["mechanics"]),
          "circuits",
          ...(domain === "physics" ? [] : ["control"]),
        ];
  choices("topic", ["all", ...topics]);
  show("language", text);
  show("level", !paired && m !== "model");
  show("per_band", progressive);
  const hard = value("engine") === "constraint-based";
  show("goals", hard || s === "coverage");
  el("goalTitle").textContent = hard
    ? "JSON · require (1) or exclude (0)"
    : "Coverage weights (JSON)";
  field("goals").placeholder = math
    ? '{"radical":1}'
    : text
      ? '{"character:a":1}'
      : '{"power":1}';
  show("pool", s === "coverage");
  show("families", !(progressive && math));
  show("notation", !text && !progressive);
  el("quantity").textContent = paired ? "Pairs" : "Prompts";
}
function config() {
  const c: Config = {};
  for (const input of document.querySelectorAll<
    HTMLInputElement | HTMLSelectElement
  >("form input,form select")) {
    if (input.id === "goals" && !input.value.trim()) continue;
    if (input.closest("label")?.hidden) continue;
    Object.assign(c, {
      [input.id]: ["goals", "families"].includes(input.id)
        ? JSON.parse(input.value)
        : input.type === "number" || input.id === "level"
          ? Number(input.value)
          : input.value,
    });
  }
  return c;
}
const host = new Generators();
const chosen = new Set<number>(),
  skipped = new Set<number>();
let batch: Batch,
  groups: Reference[][] = [],
  index = 0,
  single = false,
  member = 0,
  busy = false;
const current = () => groups[index];
const visible = () => (single ? [current()[member]] : current());
const selection = () =>
  batch.records.filter((r) =>
    chosen.size ? chosen.has(r.position) : !skipped.has(r.position),
  );
const resize = () =>
  document.querySelectorAll<HTMLElement>(".formula").forEach(fit);
new ResizeObserver(resize).observe(el("stage"));
function draw() {
  const r = current()[0],
    p = r.position,
    selected = chosen.has(p);
  const set = visible();
  el("stage").replaceChildren(
    ...set.map((record) => {
      const box = document.createElement("div");
      box.className = "formula";
      renderInto(box, record);
      return box;
    }),
  );
  resize();
  void document.fonts.ready.then(resize);
  el("kind").textContent = r.pair
    ? "Contrast · " + r.family
    : r.prompt.kind + " · " + r.family;
  el("pos").textContent =
    index +
    1 +
    " / " +
    groups.length +
    (single ? "  ·  " + (member + 1) + " of 2" : "");
  el("assumptions").textContent = set
    .map((v) => v.view.assumptions.join("  ·  "))
    .filter(Boolean)
    .join("   /   ");
  el("select").textContent = selected ? "★ Selected" : "☆ Select";
  el("select").setAttribute("aria-pressed", String(selected));
  el("selection").textContent =
    selection().length +
    " records " +
    (chosen.size ? "selected" : "for export");
  el("toggle").hidden = !r.pair;
  el("toggle").textContent = single ? "Together" : "One at a time";
  el("copy").textContent = r.view.latex ? "Copy LaTeX" : "Copy text";
  field("copy").disabled = false;
  field("prev").disabled = !index && !member;
  field("next").disabled =
    index === groups.length - 1 && (!single || member === 1);
  const size = selection().length;
  field("download").disabled = !size;
  el("symlg").hidden = !r.view.mathml;
  field("symlg").disabled = !size;
  el("symlg").textContent = size > 1 ? "SymLG ZIP ↓" : "SymLG ↓";
  el("skip").textContent = skipped.has(p) ? "Restore" : "Skip";
  el("advance").hidden =
    r.config.strategy !== "progressive" || r.target_band === 5;
  const cov = batch.report.coverage;
  el("metrics").textContent = Object.entries(cov)
    .map(([k, v]) => v.length + " " + k)
    .join(" · ");
  el("report").textContent = JSON.stringify(batch.report, null, 2);
  el("developer").textContent = JSON.stringify(current(), null, 2);
}
function step(n: number) {
  if (!groups.length || busy) return;
  if (single && member + n >= 0 && member + n <= 1) member += n;
  else if (index + n >= 0 && index + n < groups.length) {
    index += n;
    member = n === -1 && single ? 1 : 0;
  }
  draw();
}
async function generate(params: () => Config) {
  if (busy) return;
  busy = true;
  el("error").textContent = "";
  field("go").disabled = true;
  const progress = el("progress") as HTMLProgressElement;
  progress.value = 0;
  progress.hidden = el("cancel").hidden = false;
  try {
    const c = params();
    progress.max = c.count || 1;
    const result = await host.generate(c, (n) => {
      progress.value = n;
    });
    if (!result.records.length)
      throw Error(result.report.exhaustion ?? "No feasible prompts");
    document.querySelector(".paper")!.removeAttribute("inert");
    batch = result;
    const map = new Map<number, Reference[]>();
    for (const record of batch.records) {
      if (!map.has(record.position)) map.set(record.position, []);
      map.get(record.position)!.push(record);
    }
    groups = [...map.values()];
    chosen.clear();
    skipped.clear();
    index = member = 0;
    single = false;
    el("error").textContent = batch.report.exhaustion || "";
    draw();
  } catch (e) {
    el("error").textContent = String(e);
  } finally {
    busy = false;
    field("go").disabled = false;
    progress.hidden = el("cancel").hidden = true;
  }
}
for (const id of ["strategy", "mode", "domain", "engine"])
  el(id).onchange = configure;
el("settings").onsubmit = (e) => {
  e.preventDefault();
  void generate(config);
};
el("cancel").onclick = () => host.cancel();
el("shuffle").onclick = () => {
  field("seed").value = String(
    crypto.getRandomValues(new BigUint64Array(1))[0],
  );
};
el("replay").onclick = () => generate(() => current()[0].config);
el("toggle").onclick = () => {
  single = !single;
  member = 0;
  draw();
};
el("advance").onclick = () => {
  const next = groups.findIndex(
    (g) => g[0].target_band > current()[0].target_band,
  );
  if (next >= 0) {
    index = next;
    draw();
  } else
    void generate(() => ({
      ...current()[0].config,
      level: current()[0].target_band + 1,
    }));
};
el("prev").onclick = () => step(-1);
el("next").onclick = () => step(1);
el("select").onclick = () => {
  const p = current()[0].position;
  if (!chosen.delete(p)) chosen.add(p);
  skipped.delete(p);
  draw();
};
el("skip").onclick = () => {
  const p = current()[0].position;
  if (!skipped.delete(p)) {
    skipped.add(p);
    chosen.delete(p);
    if (index < groups.length - 1) index++;
    member = 0;
  }
  draw();
};
el("copy").onclick = async () => {
  try {
    await navigator.clipboard.writeText(
      visible()
        .map((r) => r.view.latex || r.view.plain)
        .join("\n"),
    );
    el("copy").textContent = "Copied";
  } catch {
    el("error").textContent =
      "Clipboard unavailable. The reference is in Developer view.";
  }
};
function download(blob: Blob, name: string) {
  const link = document.createElement("a");
  link.href = URL.createObjectURL(blob);
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 1000);
}
el("download").onclick = () =>
  download(
    new Blob([host.export(selection())], { type: "application/x-ndjson" }),
    "prompts-" + current()[0].config.seed + ".jsonl",
  );
el("symlg").onclick = async () => {
  if (busy) return;
  busy = true;
  field("go").disabled = true;
  field("symlg").disabled = true;
  el("cancel").hidden = false;
  try {
    const { name, bytes } = await host.exportSymLG(selection());
    download(
      new Blob([bytes], {
        type: name.endsWith(".zip")
          ? "application/zip"
          : "text/plain;charset=utf-8",
      }),
      name,
    );
    el("error").textContent = batch.report.exhaustion || "";
  } catch (e) {
    el("error").textContent = String(e);
  } finally {
    busy = false;
    el("cancel").hidden = true;
    field("go").disabled = false;
    field("symlg").disabled = !selection().length;
  }
};
document.addEventListener("keydown", (e) => {
  if (
    e.altKey ||
    e.ctrlKey ||
    e.metaKey ||
    (e.target as Element).closest("form")
  )
    return;
  if (e.key === "ArrowLeft") step(-1);
  if (e.key === "ArrowRight") step(1);
});
configure();
void generate(config);
if ("serviceWorker" in navigator) {
  void navigator.serviceWorker
    .register("./sw.js")
    .then(() => navigator.serviceWorker.ready)
    .then(() => {
      el("status").textContent = "Offline ready";
    })
    .catch(() => {
      el("status").textContent = "Online only";
    });
}
