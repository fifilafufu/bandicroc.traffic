// Copies CLAUDE.md (the one source of instructions for AI assistants) to the files other tools
// read: AGENTS.md (agent tools in general) and .github/copilot-instructions.md (GitHub Copilot).
// Run after editing CLAUDE.md: node scripts/sync-agent-instructions.mjs
// The UI tests fail while a copy differs (ui/src/agentInstructions.test.ts).

import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");

export const COPIES = ["AGENTS.md", ".github/copilot-instructions.md"];

export function agentInstructions(root = ROOT) {
  const source = readFileSync(join(root, "CLAUDE.md"), "utf8");
  return `<!-- Generated from CLAUDE.md by scripts/sync-agent-instructions.mjs. Edit CLAUDE.md, not this file. -->\n\n${source}`;
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const text = agentInstructions();
  for (const copy of COPIES) {
    mkdirSync(dirname(join(ROOT, copy)), { recursive: true });
    writeFileSync(join(ROOT, copy), text);
    console.log(`wrote ${copy}`);
  }
}
