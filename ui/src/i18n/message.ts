// Messages from the Rust core arrive as an i18n key plus typed parameters (crate `tm-msg`)
// and are translated here, so switching language re-translates them instantly.

import type { TFunction } from "i18next";
import { formatNumber } from "./format";
import type { Language } from "./language";

export type MessageParam =
  | { type: "num"; value: number }
  | { type: "text"; value: string }
  | { type: "key"; value: string };

export interface Message {
  key: string;
  params: Record<string, MessageParam>;
}

/** Creates a UI-side message. Keys must be string literals so the key check test can find them. */
export function msg(key: string, params: Record<string, MessageParam> = {}): Message {
  return { key, params };
}

export function translateMessage(t: TFunction, lang: Language, message: Message): string {
  const values: Record<string, string> = {};
  for (const [name, param] of Object.entries(message.params)) {
    switch (param.type) {
      case "num":
        values[name] = formatNumber(param.value, lang);
        break;
      case "text":
        values[name] = param.value;
        break;
      case "key":
        values[name] = t(param.value);
        break;
    }
  }
  return t(message.key, values);
}
