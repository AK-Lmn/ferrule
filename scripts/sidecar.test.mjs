import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { SIDECARS, builtName, hostTriple, sidecarName } from "./sidecar.mjs";

const json = (rel) => JSON.parse(readFileSync(new URL(rel, import.meta.url), "utf8"));

describe("sidecarName", () => {
  it("adds the target triple, and .exe on Windows", () => {
    expect(sidecarName("ferrule-hook", "x86_64-pc-windows-msvc")).toBe("ferrule-hook-x86_64-pc-windows-msvc.exe");
    expect(sidecarName("ferrule-cli", "x86_64-pc-windows-msvc")).toBe("ferrule-cli-x86_64-pc-windows-msvc.exe");
  });
  it("has no extension elsewhere", () => {
    expect(sidecarName("ferrule-hook", "aarch64-apple-darwin")).toBe("ferrule-hook-aarch64-apple-darwin");
    expect(sidecarName("ferrule-cli", "x86_64-unknown-linux-gnu")).toBe("ferrule-cli-x86_64-unknown-linux-gnu");
  });
});

describe("builtName", () => {
  it("is the file cargo writes for the host", () => {
    expect(builtName("ferrule-hook", "x86_64-pc-windows-msvc")).toBe("ferrule-hook.exe");
    expect(builtName("ferrule-cli", "x86_64-unknown-linux-gnu")).toBe("ferrule-cli");
  });
});

describe("hostTriple", () => {
  it("reads the host line of rustc -vV", () => {
    const out = "rustc 1.90.0 (abc 2026-01-01)\nbinary: rustc\nhost: x86_64-pc-windows-msvc\nrelease: 1.90.0\n";
    expect(hostTriple(out)).toBe("x86_64-pc-windows-msvc");
  });
  it("handles CRLF", () => {
    expect(hostTriple("host: aarch64-apple-darwin\r\nrelease: 1\r\n")).toBe("aarch64-apple-darwin");
  });
  it("throws a plain message when there is no host line", () => {
    expect(() => hostTriple("nothing here")).toThrow(/host/);
  });
});

describe("bundle config", () => {
  it("the bundle-only config ships the hook and the CLI next to the app", () => {
    expect(SIDECARS).toEqual(["ferrule-hook", "ferrule-cli"]);
    expect(json("../src-tauri/tauri.bundle.conf.json").bundle.externalBin).toEqual(SIDECARS.map((b) => `binaries/${b}`));
  });
  it("the everyday config does not need the sidecar, so cargo test and tauri dev keep working", () => {
    expect(json("../src-tauri/tauri.conf.json").bundle.externalBin).toBeUndefined();
  });
});
