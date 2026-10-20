// Fails if any component contains visible text that does not go through i18n:
// JSX text, string literals rendered as children, or text attributes like title/placeholder.

import { parse } from "@babel/parser";
import { relative } from "node:path";
import { expect, it } from "vitest";
import { PROJECT_ROOT, read, sourceFiles } from "./testUtils";

const TEXT_ATTRIBUTES = new Set(["title", "placeholder", "alt", "aria-label", "label", "aria-description"]);
const HAS_LETTER = /\p{L}/u;

type Node = { type: string; [key: string]: unknown };

function isNode(value: unknown): value is Node {
  return typeof value === "object" && value !== null && typeof (value as Node).type === "string";
}

function findHardcoded(code: string): string[] {
  const ast = parse(code, { sourceType: "module", plugins: ["jsx", "typescript"] });
  const found: string[] = [];

  const visit = (node: Node, parent: Node | null) => {
    if (node.type === "JSXText" && HAS_LETTER.test(String(node.value))) {
      found.push(String(node.value).trim());
    }
    if (node.type === "JSXAttribute" && isNode(node.value) && node.value.type === "StringLiteral") {
      const name = isNode(node.name) ? String(node.name.name) : "";
      if (TEXT_ATTRIBUTES.has(name) && HAS_LETTER.test(String(node.value.value))) {
        found.push(`${name}="${String(node.value.value)}"`);
      }
    }
    if (
      node.type === "JSXExpressionContainer" &&
      parent?.type === "JSXElement" &&
      isNode(node.expression) &&
      (node.expression.type === "StringLiteral" || node.expression.type === "TemplateLiteral")
    ) {
      const text = code.slice(Number(node.expression.start), Number(node.expression.end));
      if (HAS_LETTER.test(text)) found.push(text);
    }
    for (const [key, child] of Object.entries(node)) {
      if (key === "loc" || key === "extra") continue;
      if (Array.isArray(child)) child.filter(isNode).forEach((c) => visit(c, node));
      else if (isNode(child)) visit(child, node);
    }
  };
  visit(ast as unknown as Node, null);
  return found;
}

it("UI components contain no hard-coded visible text", () => {
  const files = sourceFiles("ui/src", [".tsx"]).filter((f) => !f.endsWith(".test.tsx"));
  expect(files.length).toBeGreaterThan(0);
  const problems = files.flatMap((f) =>
    findHardcoded(read(f)).map((text) => `${relative(PROJECT_ROOT, f)}: ${text}`),
  );
  expect(problems, "use t(\"key\") instead of literal text").toEqual([]);
});

it("the checker itself catches literal text", () => {
  expect(findHardcoded(`const A = () => <p title="Hello">World {"again"}</p>;`)).toEqual([
    'title="Hello"',
    "World",
    '"again"',
  ]);
  expect(findHardcoded(`const B = () => <p className="x">{t("a.b")} {n}</p>;`)).toEqual([]);
});
