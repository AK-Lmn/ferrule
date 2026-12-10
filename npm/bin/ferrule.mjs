#!/usr/bin/env node
// Entry point for `npx @aklmnz/ferrule`. Wires the real network, disk and process calls into lib/cli.mjs.
import { spawn } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { run } from "../lib/cli.mjs";

const { version } = JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8"));

function launch(path, args, { wait }) {
  return new Promise((resolve, reject) => {
    const child = spawn(path, args, wait ? { stdio: "inherit" } : { detached: true, stdio: "ignore" });
    child.once("error", reject);
    if (wait) {
      child.once("close", (code) => resolve(code ?? 1));
    } else {
      child.once("spawn", () => {
        child.unref();
        resolve(0);
      });
    }
  });
}

const code = await run(process.argv.slice(2), {
  platform: process.platform,
  env: process.env,
  version,
  fetch: (url) => fetch(url, { redirect: "follow" }),
  exists: existsSync,
  writeTemp: async (name, bytes) => {
    const dir = await mkdtemp(join(tmpdir(), "ferrule-"));
    const path = join(dir, name);
    await writeFile(path, bytes);
    return path;
  },
  removeTemp: (path) => rm(dirname(path), { recursive: true, force: true }),
  launch,
  out: (s) => console.log(s),
  err: (s) => console.error(s),
});
process.exit(code);
