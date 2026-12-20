// Fixed tuples match Serde's externally tagged variants. The Rust validator
// checks contextual constraints and equivalence to the replayed session.
import { writeFileSync } from "node:fs";
const object = (properties) => ({
  type: "object",
  properties,
  required: Object.keys(properties),
  additionalProperties: false,
});
const tag = (name, value) => object({ [name]: value });
const array = (items) => ({ type: "array", items });
const tuple = (...items) => ({
  ...array(items),
  minItems: items.length,
  maxItems: items.length,
});
const one = (...oneOf) => ({ oneOf });
const int = (minimum = 0, maximum = 4294967295) => ({
  type: "integer",
  minimum,
  maximum,
});
const string = { type: "string" },
  strings = array(string),
  bool = { type: "boolean" },
  nullable = (v) => one({ type: "null" }, v);
const names = (s) => ({ enum: s.split(" ") });
const weights = { type: "object", additionalProperties: int(0, 1000000) };
const real = names("Real Positive NonNegative");
const space = one(
  real,
  tag(
    "Quantity",
    object({
      dimensions: { ...array(int(-128, 127)), minItems: 7, maxItems: 7 },
      unit: string,
      sign: real,
    }),
  ),
);
const e = { $ref: "#/definitions/expr" };
const literal = int(-9999, 9999);
const expr = one(
  tag("Int", literal),
  tag("Rat", tuple(literal, int(2, 9999))),
  tag("Var", tuple(string, space)),
  tag("Bound", int(0, 65535)),
  tag("Index", tuple(string, e)),
  tag("Sum", tuple(int(0, 65535), int(2, 12), e)),
  ...["Eq", "Lt", "Le", "Add", "Mul", "Div", "Pow"].map((name) =>
    tag(name, tuple(e, e)),
  ),
  ...["Neg", "Sin", "Cos", "Log", "Sqrt", "Transfer"].map((name) =>
    tag(name, e),
  ),
);
const noun = object({ stem: int(), plural: bool, adj: nullable(int()) });
const sentence = object({
  subject: noun,
  verb: int(),
  object: nullable(noun),
  place: nullable(int()),
  time: nullable(int()),
  emphatic: bool,
});
const config = object({
  version: { const: "icg/1" },
  seed: { type: "string", pattern: "^[0-9]{1,20}$" },
  domain: names("mathematics scientific physics engineering natural-language"),
  strategy: names("random balanced coverage progressive adversarial"),
  engine: names("probabilistic-grammar constraint-based"),
  language: names("fr en"),
  mode: names("expression open identity evaluated model"),
  notation: names("inline stacked"),
  topic: string,
  count: int(1, 500),
  per_band: int(1, 500),
  level: int(1, 5),
  depth: int(1, 24),
  nodes: int(1, 255),
  digits: int(1, 3),
  exponent: int(1, 9),
  attempts: int(1, 128),
  width: int(1, 512),
  pattern_cap: int(1, 500),
  pool: int(1, 32),
  weights,
  families: weights,
  goals: weights,
});
const schema = {
  $schema: "http://json-schema.org/draft-07/schema#",
  title: "InkCommons icg/1 reference",
  definitions: { expr, config },
  ...object({
    id: { type: "string", pattern: "^[a-f0-9]{64}-[0-9]+-[01]$" },
    position: int(0, 499),
    config: { $ref: "#/definitions/config" },
    family: string,
    target_band: int(1, 5),
    explanation: string,
    pair: nullable(
      object({ id: string, class: string, path: string, order: int(0, 1) }),
    ),
    prompt: object({
      ast: one(e, sentence),
      kind: names("expression identity open evaluated dimensional model text"),
      rules: strings,
      evidence: { type: "object" },
    }),
    view: object({
      latex: string,
      mathml: string,
      plain: string,
      assumptions: strings,
      features: strings,
      structural_key: string,
      pattern_key: string,
      nodes: int(),
      depth: int(),
      spatial: int(),
      scripts: int(),
      bounds: int(),
      width: int(),
      fractions: int(),
      score: int(),
      band: int(1, 5),
    }),
    presentation_key: string,
    gained: strings,
  }),
};
writeFileSync(
  "schema/icg-v1.schema.json",
  JSON.stringify(schema, null, 2) + "\n",
);
