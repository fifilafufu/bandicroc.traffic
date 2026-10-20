// Writes UI errors to the same log file as the Rust side (tauri-plugin-log), so one file holds
// everything a bug report needs. Outside the Tauri window it falls back to the console.

import { isTauri } from "@tauri-apps/api/core";
import { error as logToFile } from "@tauri-apps/plugin-log";

export function logError(context: string, detail: unknown): void {
  const text = `${context}: ${detail instanceof Error ? `${detail.message}\n${detail.stack ?? ""}` : String(detail)}`;
  if (isTauri()) {
    logToFile(text).catch(() => console.error(text));
  } else {
    console.error(text);
  }
}

/** Errors nobody caught (a failed promise, a script error) are logged instead of disappearing. */
export function installGlobalErrorLogging(): void {
  window.addEventListener("error", (e) => logError("uncaught error", e.error ?? e.message));
  window.addEventListener("unhandledrejection", (e) => logError("unhandled promise rejection", e.reason));
  // A blocked resource (Content Security Policy) would otherwise fail silently, e.g. a blank map.
  document.addEventListener("securitypolicyviolation", (e) =>
    logError("content security policy blocked", `${e.effectiveDirective} ${e.blockedURI}`),
  );
}
