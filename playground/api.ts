export type Strategy =
  | "random"
  | "balanced"
  | "coverage"
  | "progressive"
  | "adversarial";
export type Domain =
  | "mathematics"
  | "scientific"
  | "engineering"
  | "physics"
  | "natural-language";
export type Config = Partial<{
  version: "icg/1";
  seed: string;
  strategy: Strategy;
  domain: Domain;
  engine: "probabilistic-grammar" | "constraint-based";
  mode: "expression" | "open" | "identity" | "evaluated" | "model";
  notation: "stacked" | "inline";
  topic: string;
  language: "fr" | "en";
  count: number;
  level: number;
  per_band: number;
  nodes: number;
  depth: number;
  width: number;
  digits: number;
  exponent: number;
  pool: number;
  attempts: number;
  pattern_cap: number;
  families: Weights;
  weights: Weights;
  goals: Weights;
}>;
type Weights = Record<string, number>;
export interface Reference {
  id: string;
  position: number;
  family: string;
  explanation: string;
  config: Required<Config>;
  target_band: number;
  gained: string[];
  presentation_key: string;
  pair: null | { class: string; id: string; order: number; path: string };
  prompt: { ast: unknown; kind: string; evidence: unknown; rules: string[] };
  view: {
    latex: string;
    mathml: string;
    plain: string;
    assumptions: string[];
    features: string[];
    band: number;
    score: number;
    nodes: number;
    depth: number;
    spatial: number;
    width: number;
    fractions: number;
    scripts: number;
    bounds: number;
    structural_key: string;
    pattern_key: string;
  };
}
export interface Batch {
  records: Reference[];
  report: {
    requested: number;
    accepted: number;
    records: number;
    distinct_patterns: number;
    attempts: number;
    observed: Weights;
    allocations: Weights;
    rejected: Weights;
    exhaustion: string | null;
    reason_by_family: Record<string, string>;
    coverage: Record<
      "covered" | "pending" | "unreachable" | "unresolved",
      string[]
    >;
  };
}
export class Generators {
  private worker?: Worker;
  private reject?: (error: Error) => void;
  cancel() {
    this.worker?.terminate();
    this.worker = undefined;
    this.reject?.(new DOMException("Request cancelled", "AbortError"));
    this.reject = undefined;
  }
  private request<T>(
    op: "generate" | "replay" | "symlg" | "symlg-zip",
    input: string,
    progress?: (n: number) => void,
  ): Promise<T> {
    if (this.reject)
      return Promise.reject(
        Error("Finish or cancel the current request first"),
      );
    const w = (this.worker ??= new Worker(
      new URL("./worker.js", import.meta.url),
      { type: "module" },
    ));
    return new Promise((resolve, reject) => {
      this.reject = reject;
      w.onerror = (e) => {
        this.reject = undefined;
        reject(Error(e.message));
        this.cancel();
      };
      w.onmessage = ({ data }) => {
        if (w !== this.worker) return;
        if ("progress" in data) {
          progress?.(data.progress);
          return;
        }
        this.reject = undefined;
        if (data.error) reject(Error(data.error));
        else resolve(data.value);
      };
      w.postMessage({ op, input });
    });
  }
  generate(config: Config, progress?: (n: number) => void) {
    return this.request<Batch>("generate", JSON.stringify(config), progress);
  }
  replay(lines: string) {
    return this.request<Reference[]>("replay", lines);
  }
  async validate(lines: string) {
    await this.replay(lines);
    return true;
  }
  /** A verified single layout or a ZIP with one layout per selected record. */
  async exportSymLG(records: Reference[]) {
    const archive = records.length > 1;
    const input = this.export(records);
    const name = archive
      ? "layouts-" + records[0].config.seed + ".zip"
      : records[0].id + ".lg";
    const bytes = await this.request<Uint8Array<ArrayBuffer>>(
      archive ? "symlg-zip" : "symlg",
      input,
    );
    return { name, bytes };
  }
  export(records: Reference[]) {
    if (!records.length) throw Error("Empty selection");
    for (let i = 0; i < records.length; i++) {
      const p = records[i].pair;
      if (
        p &&
        (p.order !== 0 ||
          records[i + 1]?.pair?.id !== p.id ||
          records[++i].pair?.order !== 1)
      )
        throw Error("Export both members in presentation order");
    }
    return records.map((r) => JSON.stringify(r) + "\n").join("");
  }
}
export function attachReference(xml: string, r: Reference) {
  if (/<!DOCTYPE/i.test(xml)) throw Error("Doctype is unsupported");
  const root = new DOMParser().parseFromString(
    xml,
    "application/xml",
  ).documentElement;
  const ns = "http://www.w3.org/2003/InkML";
  if (root.localName !== "ink" || root.namespaceURI !== ns)
    throw Error("Expected InkML");
  const anchor = root.firstChild;
  for (const [key, value] of [
    ["prompt-id", r.id],
    r.view.latex
      ? ["reference-latex", r.view.latex]
      : ["reference-text", r.view.plain],
  ]) {
    const type = "inkcommons:" + key;
    if (Array.from(root.children).some((n) => n.getAttribute("type") === type))
      throw Error("Already annotated");
    const entry = root.ownerDocument.createElementNS(ns, "annotation");
    entry.setAttribute("type", type);
    entry.textContent = value;
    root.insertBefore(entry, anchor);
  }
  return new XMLSerializer().serializeToString(root);
}

/** Optional text-only selector. Pass an already installed on-device runtime.
 * It can select an existing reference, never introduce unverified content. */
export interface LocalLanguageModel {
  availability(): Promise<string>;
  create(): Promise<{
    prompt(input: string, options?: { signal?: AbortSignal }): Promise<string>;
    destroy(): void;
  }>;
}
export async function chooseTextLocally(
  records: Reference[],
  local: LocalLanguageModel,
  signal?: AbortSignal,
): Promise<Reference> {
  if (
    !records.length ||
    records.length > 32 ||
    records.some(
      (r) => r.config.domain !== "natural-language" || r.prompt.kind !== "text",
    )
  )
    throw Error("Choose between 1 and 32 generated sentences");
  signal?.throwIfAborted();
  if ((await local.availability()) !== "available")
    throw Error("Local model unavailable");
  signal?.throwIfAborted();
  const model = await local.create();
  try {
    signal?.throwIfAborted();
    const choices = records.map((r, i) => i + " " + r.view.plain).join("\n");
    const result = (
      await model.prompt(
        "Choose one sentence to copy by hand. Return only its zero-based number.\n" +
          choices,
        { signal },
      )
    ).trim();
    signal?.throwIfAborted();
    if (!/^[0-9]{1,2}$/.test(result) || !records[Number(result)])
      throw Error("Invalid local selection");
    return records[Number(result)];
  } finally {
    model.destroy();
  }
}
