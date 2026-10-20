export const SUPPORTED_LANGUAGES = ["pl", "en"] as const;
export type Language = (typeof SUPPORTED_LANGUAGES)[number];

export function isLanguage(value: unknown): value is Language {
  return typeof value === "string" && (SUPPORTED_LANGUAGES as readonly string[]).includes(value);
}

/** Saved choice first, then the first supported system language, then English. */
export function detectInitialLanguage(
  stored: string | null,
  systemLanguages: readonly string[],
): Language {
  if (isLanguage(stored)) return stored;
  const system = systemLanguages.map((l) => l.slice(0, 2).toLowerCase()).find(isLanguage);
  return system ?? "en";
}
