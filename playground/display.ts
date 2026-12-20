import type { Reference } from "./api.js";
export function fit(box: HTMLElement) {
  const node = box.firstElementChild as HTMLElement | null;
  if (!node || !box.clientWidth) return;
  node.style.fontSize = "";
  const base = parseFloat(getComputedStyle(node).fontSize);
  for (let i = 0; i < 3; i++) {
    const scale = Math.min(
      (box.clientWidth - 16) /
        Math.max(node.scrollWidth, node.getBoundingClientRect().width),
      ((box.clientHeight - 16) /
        Math.max(
          node.getBoundingClientRect().height,
          node.scrollHeight,
          box.scrollHeight > box.clientHeight
            ? 2 * box.scrollHeight - box.clientHeight
            : 0,
        )) *
        (box.scrollHeight > box.clientHeight ? 0.93 : 1),
    );
    if (scale >= 1) break;
    node.style.fontSize =
      (i ? parseFloat(getComputedStyle(node).fontSize) : base) * scale * 0.97 +
      "px";
  }
}
// Only pass locally generated or replay-validated records here.
export function renderInto(box: HTMLElement, r: Reference) {
  if (!r.view.mathml) {
    const text = document.createElement("span");
    text.lang = r.config.language;
    text.textContent = r.view.plain;
    box.replaceChildren(text);
    return;
  }
  const doc = new DOMParser().parseFromString(r.view.mathml, "application/xml");
  for (const node of doc.querySelectorAll("*")) {
    if (
      node.namespaceURI !== "http://www.w3.org/1998/Math/MathML" ||
      !/^m(ath|row|i|o|n|sub|sup|frac|sqrt|underover)$/.test(node.localName) ||
      Array.from(node.attributes).some(
        (a) => !["xmlns", "display", "mathvariant"].includes(a.name),
      )
    )
      throw Error("Invalid presentation");
  }
  box.replaceChildren(document.importNode(doc.documentElement, true));
}
