import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { PROJECT_ROOT } from "./i18n/testUtils";
// @ts-expect-error: plain JavaScript script without type declarations
import { COPIES, agentInstructions } from "../../scripts/sync-agent-instructions.mjs";

// Git on Windows may check the files out with CRLF line endings; only the text is compared.
const lf = (text: string) => text.replace(/\r\n/g, "\n");

describe("instructions for AI assistants", () => {
  for (const copy of COPIES as string[]) {
    it(`${copy} matches CLAUDE.md (run node scripts/sync-agent-instructions.mjs)`, () => {
      expect(lf(readFileSync(join(PROJECT_ROOT, copy), "utf8"))).toBe(lf((agentInstructions as (root: string) => string)(PROJECT_ROOT)));
    });
  }
});
