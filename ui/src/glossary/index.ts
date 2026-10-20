// Glossary data (data/glossary/terms.json): bilingual terms used by tooltips now and by the
// glossary browser and vocabulary trainer later (Phase 5).

import data from "../../../data/glossary/terms.json";
import type { Language } from "../i18n/language";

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
  demo?: string;
}

export const TERMS: readonly GlossaryTerm[] = data.terms;

const byId = new Map(TERMS.map((t) => [t.id, t]));

export function getTerm(id: string): GlossaryTerm | undefined {
  return byId.get(id);
}
