// Calls into the Rust core: through Tauri in the app, and in the browser preview (development
// only) through the Vite dev server's bridge, which runs the same Rust code (scripts/vite-core-bridge.ts).

import { invoke, isTauri } from "@tauri-apps/api/core";
import { msg, type Message } from "./i18n/message";

/** Thrown when the core cannot be reached or reports an error; `message` is translatable. */
export class CoreError extends Error {
  constructor(readonly msg: Message) {
    super(msg.key);
  }
}

function isMessage(v: unknown): v is Message {
  return typeof v === "object" && v !== null && typeof (v as Message).key === "string";
}

export function coreAvailable(): boolean {
  return isTauri() || import.meta.env.DEV;
}

async function bridge(command: string, args: object): Promise<Response> {
  const res = await fetch(`/__core/${command}`, { method: "POST", body: JSON.stringify(args) });
  if (!res.ok) throw new Error(await res.text());
  return res;
}

/** A command that returns JSON. In the bridge, `{ok}` / `{error}` stand for Tauri's result. */
export async function callCore<T>(command: string, args: object): Promise<T> {
  if (isTauri()) {
    try {
      return await invoke<T>(command, args as Record<string, unknown>);
    } catch (e) {
      throw isMessage(e) ? new CoreError(e) : e;
    }
  }
  if (!import.meta.env.DEV) throw new CoreError(msg("core.unavailable"));
  const reply = (await (await bridge(command, args)).json()) as { ok?: T; error?: Message };
  if (reply.error) throw new CoreError(reply.error);
  return reply.ok as T;
}

/** A command that returns raw bytes. */
export async function callCoreBytes(command: string, args: object): Promise<ArrayBuffer> {
  if (isTauri()) {
    try {
      return await invoke<ArrayBuffer>(command, args as Record<string, unknown>);
    } catch (e) {
      throw isMessage(e) ? new CoreError(e) : e;
    }
  }
  if (!import.meta.env.DEV) throw new CoreError(msg("core.unavailable"));
  return (await bridge(command, args)).arrayBuffer();
}
