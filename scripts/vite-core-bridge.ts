// Development only: lets the browser preview (which has no Tauri) call the Rust core. The Vite dev
// server answers POST /__core/<command> by running the tm-roads `core` tool, so the preview uses
// exactly the same Rust code as the app. The tool is built on the first call (not at start-up, so
// `npm run tauri dev` is never slowed down).

import { spawn } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import type { Plugin } from "vite";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
const TOOL = `${ROOT}target/release/examples/core${process.platform === "win32" ? ".exe" : ""}`;
const COMMANDS: Record<string, string> = {
  sandbox_edit: "edit",
  sandbox_mesh: "mesh",
  sandbox_info: "info",
  sandbox_preview: "preview",
};
/** Commands that answer with raw bytes (the others with JSON). */
const BINARY = new Set(["mesh", "preview"]);

function run(cmd: string, args: string[], input?: Buffer): Promise<{ code: number; out: Buffer; err: string }> {
  return new Promise((resolve, reject) => {
    const child = spawn(cmd, args, { cwd: ROOT, windowsHide: true });
    const out: Buffer[] = [];
    let err = "";
    child.stdout.on("data", (d: Buffer) => out.push(d));
    child.stderr.on("data", (d: Buffer) => (err += d.toString()));
    child.on("error", reject);
    child.on("close", (code) => resolve({ code: code ?? 1, out: Buffer.concat(out), err }));
    child.stdin.end(input);
  });
}

let built: Promise<void> | null = null;
function buildTool(): Promise<void> {
  built ??= run("cargo", ["build", "-q", "-p", "tm-roads", "--release", "--example", "core"]).then(({ code, err }) => {
    if (code !== 0) {
      built = null;
      throw new Error(`building the core tool failed:\n${err}`);
    }
  });
  return built;
}

export function coreBridge(): Plugin {
  return {
    name: "bandicroc-core-bridge",
    apply: "serve",
    configureServer(server) {
      // Saves a PNG sent by the page (map snapshots for checking the drawing) to target/screenshots.
      server.middlewares.use("/__screenshot/", (req, res) => {
        const name = (req.url ?? "").replace(/^\//, "").replace(/[^\w.-]/g, "_");
        const body: Buffer[] = [];
        req.on("data", (d: Buffer) => body.push(d));
        req.on("end", () => {
          const dir = `${ROOT}target/screenshots/sandbox`;
          mkdirSync(dir, { recursive: true });
          writeFileSync(`${dir}/${name}.png`, Buffer.concat(body));
          res.end("ok");
        });
      });
      server.middlewares.use("/__core/", (req, res) => {
        const command = COMMANDS[(req.url ?? "").replace(/^\//, "")];
        if (req.method !== "POST" || !command) {
          res.statusCode = 404;
          res.end();
          return;
        }
        const body: Buffer[] = [];
        req.on("data", (d: Buffer) => body.push(d));
        req.on("end", () => {
          buildTool()
            .then(() => run(TOOL, [command], Buffer.concat(body)))
            .then(({ code, out, err }) => {
              if (err) server.config.logger.warn(`[core ${command}] ${err.trim()}`);
              res.statusCode = code === 0 ? 200 : 500;
              res.setHeader("content-type", BINARY.has(command) ? "application/octet-stream" : "application/json");
              res.end(code === 0 ? out : err);
            })
            .catch((e: unknown) => {
              server.config.logger.error(String(e));
              res.statusCode = 500;
              res.end(String(e));
            });
        });
      });
    },
  };
}
