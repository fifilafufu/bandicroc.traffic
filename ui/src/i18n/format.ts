// Language-aware formatting. Every number, date and unit shown in the UI goes through here,
// so Polish gets "12 345,6" and English gets "12,345.6".

import type { Language } from "./language";

// British English: day-month-year dates and the spelling used throughout the app.
const INTL_LOCALES: Record<Language, string> = { pl: "pl-PL", en: "en-GB" };

export function intlLocale(lang: Language): string {
  return INTL_LOCALES[lang];
}

/** Formats a number. With `decimals` the fraction digits are fixed; otherwise up to 2 are shown. */
export function formatNumber(value: number, lang: Language, decimals?: number): string {
  const options: Intl.NumberFormatOptions =
    decimals === undefined
      ? { maximumFractionDigits: 2 }
      : { minimumFractionDigits: decimals, maximumFractionDigits: decimals };
  return new Intl.NumberFormat(intlLocale(lang), options).format(value);
}

/** 0.456 → "46%" (Polish and English both write the sign directly after the number). */
export function formatPercent(fraction: number, lang: Language): string {
  return new Intl.NumberFormat(intlLocale(lang), { style: "percent", maximumFractionDigits: 0 }).format(fraction);
}

export function formatDate(date: Date, lang: Language): string {
  return new Intl.DateTimeFormat(intlLocale(lang), { dateStyle: "long" }).format(date);
}
