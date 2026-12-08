import { describe, expect, it } from "vitest";
import { createHash } from "node:crypto";
import { run } from "./cli.mjs";
import { installerName, releaseUrls } from "./release.mjs";

const VERSION = "1.2.3";
const installerBytes = Buffer.from("pretend installer bytes");
const goodSum = createHash("sha256").update(installerBytes).digest("hex");
const urls = releaseUrls(VERSION);
const EXE = "C:/Users/a/AppData/Local/Ferrule/ferrule.exe";

/** A full set of fake dependencies, so no test touches the network, the disk or a real installer. */
function setup(over = {}) {
  const log = { out: [], err: [], launched: [], written: [], removed: [], fetched: [] };
  const pages = over.pages ?? {
    [urls.sums]: `${goodSum}  ${installerName(VERSION)}\n`,
    [urls.installer]: installerBytes,
  };
  const deps = {
    platform: "win32",
    env: { LOCALAPPDATA: "C:/Users/a/AppData/Local" },
    version: VERSION,
    installedExe: () => EXE,
    exists: (p) => (over.installed ?? false) && p === EXE,
    fetch: async (url) => {
      log.fetched.push(url);
      const body = pages[url];
      if (body === undefined) return { ok: false, status: 404, statusText: "Not Found" };
      const buf = Buffer.isBuffer(body) ? body : Buffer.from(body);
      return {
        ok: true,
        status: 200,
        text: async () => buf.toString("utf8"),
        arrayBuffer: async () => buf.buffer.slice(buf.byteOffset, buf.byteOffset + buf.byteLength),
      };
    },
    writeTemp: async (name, bytes) => {
      log.written.push({ name, bytes });
      return `C:/tmp/${name}`;
    },
    removeTemp: async (p) => log.removed.push(p),
    launch: async (path, args, opts) => {
      log.launched.push({ path, args, wait: !!opts?.wait });
      return over.launchCode ?? 0;
    },
    out: (s) => log.out.push(s),
    err: (s) => log.err.push(s),
    ...over.deps,
  };
  return { deps, log };
}

describe("help and version", () => {
  it("prints the version, on any platform", async () => {
    const { deps, log } = setup({ deps: { platform: "linux" } });
    expect(await run(["--version"], deps)).toBe(0);
    expect(log.out).toEqual([VERSION]);
  });
  it("prints usage for --help and lists the commands", async () => {
    const { deps, log } = setup();
    expect(await run(["--help"], deps)).toBe(0);
    const text = log.out.join("\n");
    expect(text).toMatch(/ferrule install/);
    expect(text).toMatch(/--silent/);
  });
  it("rejects an unknown command with usage and exit code 2", async () => {
    const { deps, log } = setup();
    expect(await run(["frobnicate"], deps)).toBe(2);
    expect(log.err.join("\n")).toMatch(/unknown command: frobnicate/);
  });
});

describe("platform", () => {
  it("says Ferrule is Windows only and does nothing else", async () => {
    for (const args of [[], ["open"], ["install"]]) {
      const { deps, log } = setup({ deps: { platform: "darwin" } });
      expect(await run(args, deps), args.join(" ")).toBe(1);
      expect(log.err.join("\n")).toMatch(/Windows/);
      expect(log.fetched).toEqual([]);
      expect(log.launched).toEqual([]);
    }
  });
});

describe("opening the app", () => {
  it("starts the installed app, detached", async () => {
    const { deps, log } = setup({ installed: true });
    expect(await run([], deps)).toBe(0);
    expect(log.launched).toEqual([{ path: EXE, args: [], wait: false }]);
  });
  it("treats `open` the same as no command", async () => {
    const { deps, log } = setup({ installed: true });
    expect(await run(["open"], deps)).toBe(0);
    expect(log.launched).toHaveLength(1);
  });
  it("tells you to install when the app is not there", async () => {
    const { deps, log } = setup({ installed: false });
    expect(await run([], deps)).toBe(1);
    expect(log.err.join("\n")).toMatch(/not installed/i);
    expect(log.err.join("\n")).toMatch(/ferrule install/);
    expect(log.launched).toEqual([]);
  });
});

describe("installing", () => {
  it("downloads the checksum list and the installer for its own version, then runs the installer", async () => {
    const { deps, log } = setup();
    expect(await run(["install"], deps)).toBe(0);
    expect(log.fetched).toEqual([urls.sums, urls.installer]);
    expect(log.written).toHaveLength(1);
    expect(log.written[0].name).toBe(installerName(VERSION));
    expect(log.launched).toEqual([{ path: `C:/tmp/${installerName(VERSION)}`, args: [], wait: false }]);
  });
  it("runs the installer silently and waits for it when asked", async () => {
    const { deps, log } = setup();
    expect(await run(["install", "--silent"], deps)).toBe(0);
    expect(log.launched).toEqual([{ path: `C:/tmp/${installerName(VERSION)}`, args: ["/S"], wait: true }]);
    expect(log.removed).toEqual([`C:/tmp/${installerName(VERSION)}`]);
  });
  it("passes on the installer's exit code after a silent install", async () => {
    const { deps } = setup({ launchCode: 5 });
    expect(await run(["install", "--silent"], deps)).toBe(5);
  });
  it("refuses a download that fails its checksum, and never runs it", async () => {
    const { deps, log } = setup({
      pages: {
        [urls.sums]: `${"0".repeat(64)}  ${installerName(VERSION)}\n`,
        [urls.installer]: installerBytes,
      },
    });
    expect(await run(["install"], deps)).toBe(1);
    expect(log.err.join("\n")).toMatch(/does not match/);
    expect(log.written).toEqual([]);
    expect(log.launched).toEqual([]);
  });
  it("refuses when the checksum list has no entry for the installer", async () => {
    const { deps, log } = setup({
      pages: { [urls.sums]: `${goodSum}  something-else.exe\n`, [urls.installer]: installerBytes },
    });
    expect(await run(["install"], deps)).toBe(1);
    expect(log.err.join("\n")).toMatch(/no checksum/);
    expect(log.launched).toEqual([]);
  });
  it("explains a missing release, and says the release may still be a draft", async () => {
    const { deps, log } = setup({ pages: {} });
    expect(await run(["install"], deps)).toBe(1);
    const text = log.err.join("\n");
    expect(text).toMatch(/404/);
    expect(text).toMatch(/v1\.2\.3/);
    expect(log.launched).toEqual([]);
  });
  it("reports a network failure instead of throwing", async () => {
    const { deps, log } = setup({
      deps: {
        fetch: async () => {
          throw new Error("getaddrinfo ENOTFOUND github.com");
        },
      },
    });
    expect(await run(["install"], deps)).toBe(1);
    expect(log.err.join("\n")).toMatch(/ENOTFOUND/);
  });
  it("fetches the checksum list before the installer, so a missing release costs one small request", async () => {
    const { deps, log } = setup({ pages: {} });
    await run(["install"], deps);
    expect(log.fetched).toEqual([urls.sums]);
  });
});
