// Glossary data (data/glossary/terms.json): bilingual terms used by tooltips and the glossary
// dialog now, and by the glossary browser and vocabulary trainer later (Phase 5).

import { useSyncExternalStore } from "react";
import data from "../../../data/glossary/terms.json";
import type { Language } from "../i18n/language";
import type { LosLevel } from "../theme/presets";

export type LocalizedText = Record<Language, string>;

export interface GlossaryTerm {
  id: string;
  /** 1 basic, 2 road hierarchy, 3 capacity and delay, 4 demand modelling, 5 assignment. */
  level: number;
  term: LocalizedText;
  abbr?: LocalizedText;
  short: LocalizedText;
  long: LocalizedText;
  formula?: LocalizedText;
  related: string[];
  /** LOS level entries show their V/C range from the active country profile. */
  losLevel?: LosLevel;
  /** Set for country-specific terms (e.g. Polish road classes): the profile they belong to. */
  profile?: string;
  demo?: string;
}

// Shape and completeness are checked against glossary.schema.json in glossary.test.ts.
export const TERMS = data.terms as readonly GlossaryTerm[];

const byId = new Map(TERMS.map((t) => [t.id, t]));

export function getTerm(id: string): GlossaryTerm | undefined {
  return byId.get(id);
}

/** Glossary entry id for a LOS level, e.g. "los-c". */
export function losTermId(level: LosLevel): string {
  return `los-${level.toLowerCase()}`;
}

// Which entry the glossary dialog shows (null = closed).
let openId: string | null = null;
const listeners = new Set<() => void>();

export function openGlossary(id: string): void {
  if (!byId.has(id)) return;
  openId = id;
  listeners.forEach((l) => l());
}

export function closeGlossary(): void {
  openId = null;
  listeners.forEach((l) => l());
}

export function useOpenGlossaryId(): string | null {
  return useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    () => openId,
  );
}
