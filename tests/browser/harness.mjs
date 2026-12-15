// Helpers for the browser tests: compile a Dicto app, serve it, open it. See run.mjs.

import { spawnSync } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";

const here = import.meta.dirname;
const root = path.resolve(here, "../..");
const dicto = process.env.DICTO || path.join(root, "target", "debug", process.platform === "win32" ? "dicto.exe" : "dicto");
const work = fs.mkdtempSync(path.join(os.tmpdir(), "dicto-browser-"));

export const tests = [];
export const test = (name, fn) => tests.push({ name, fn });

export function assert(cond, msg) {
  if (!cond) throw new Error(msg);
}
export function eq(actual, expected, msg) {
  if (actual !== expected) throw new Error(`${msg}: expected ${JSON.stringify(expected)}, got ${JSON.stringify(actual)}`);
}

const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".json": "application/json", ".svg": "image/svg+xml", ".png": "image/png" };
const server = http.createServer((req, res) => {
  const file = path.join(work, decodeURIComponent(new URL(req.url, "http://x").pathname));
  if (!file.startsWith(work) || !fs.existsSync(file) || !fs.statSync(file).isFile()) {
    res.writeHead(404).end();
    return;
  }
  res.writeHead(200, { "content-type": types[path.extname(file)] || "application/octet-stream" });
  fs.createReadStream(file).pipe(res);
});
await new Promise((ok) => server.listen(0, "127.0.0.1", ok));
const base = `http://127.0.0.1:${server.address().port}`;

let count = 0;
/** Writes `app.dicto` (plus `files`), runs `dicto build` and returns the folder and the page URL. */
export function build(src, files = {}) {
  const dir = path.join(work, `app${++count}`);
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(path.join(dir, "app.dicto"), src);
  for (const [name, content] of Object.entries(files)) {
    fs.mkdirSync(path.dirname(path.join(dir, name)), { recursive: true });
    fs.writeFileSync(path.join(dir, name), content);
  }
  const r = spawnSync(dicto, ["build", "app.dicto", "--out", "out"], { cwd: dir, encoding: "utf8", env: { ...process.env, DICTO_LANG: "en" } });
  if (r.status !== 0) throw new Error(`dicto build failed:\n${r.stdout}${r.stderr}`);
  return { dir, out: path.join(dir, "out"), url: `${base}/app${count}/out/index.html`, log: r.stdout };
}

/** Builds the app and opens it (optionally with `#hash`). */
export async function open(page, src, { files, hash = "" } = {}) {
  const app = build(src, files);
  await page.goto(app.url + hash);
  await page.waitForSelector(".dicto-content");
  return app;
}

export function stop() {
  server.close();
  fs.rmSync(work, { recursive: true, force: true });
}
