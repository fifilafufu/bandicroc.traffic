// i18n setup: PL/EN resources, initial language (saved choice → system language → English),
// and live switching that is remembered between sessions.

import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import pl from "../../../data/i18n/pl.json";
import en from "../../../data/i18n/en.json";
import { detectInitialLanguage, type Language } from "./language";

const STORAGE_KEY = "bandicroc.language";

function readStoredLanguage(): string | null {
  try {
    return localStorage.getItem(STORAGE_KEY);
  } catch {
    return null; // storage unavailable: fall back to the system language
  }
}

export function setLanguage(lang: Language): void {
  void i18n.changeLanguage(lang);
  document.documentElement.lang = lang;
  try {
    localStorage.setItem(STORAGE_KEY, lang);
  } catch {
    // Not saved, but the switch still works for this session.
  }
}

const initial = detectInitialLanguage(readStoredLanguage(), navigator.languages);
document.documentElement.lang = initial;

void i18n.use(initReactI18next).init({
  resources: { pl: { translation: pl }, en: { translation: en } },
  lng: initial,
  // No fallback: a missing key shows up as the raw key instead of silently using the other language.
  fallbackLng: false,
  interpolation: { escapeValue: false }, // React already escapes
  initAsync: false,
});

export default i18n;
