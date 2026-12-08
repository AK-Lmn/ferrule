import { describe, expect, it } from "vitest";
import { createStartupUpdate, type StartupDeps } from "./startupUpdate";
import type { CheckResult, PendingUpdate, Staged } from "./update";
import type { UpdatePrefs } from "./updatePrefs";

const update: PendingUpdate = {
  version: "0.1.2",
  downloadAndInstall: async () => {},
  download: async () => {},
  install: async () => {},
};
const available: CheckResult = { kind: "available", version: "0.1.2", update };

function setup(prefs: UpdatePrefs, result: CheckResult | Error = available) {
  const log: string[] = [];
  const staged: Staged = {
    installNow: async () => {
      log.push("installNow");
    },
    cancel: () => {
      log.push("cancel");
    },
  };
  const deps: StartupDeps = {
    prefs: () => prefs,
    find: async () => {
      log.push("find");
      if (result instanceof Error) throw result;
      return result;
    },
    stage: async () => {
      log.push("stage");
      return staged;
    },
    markChecked: () => {
      log.push("markChecked");
    },
  };
  return { log, staged, store: createStartupUpdate(deps) };
}

const flush = () => new Promise((r) => setTimeout(r, 0));

describe("startup update", () => {
  it("checks only once however many times a screen asks", async () => {
    const { log, store } = setup({ checkOnStart: true, autoInstall: false });
    store.start();
    store.start();
    await flush();
    expect(log.filter((l) => l === "find")).toHaveLength(1);
  });
  it("does not check when the startup check is off", async () => {
    const { log, store } = setup({ checkOnStart: false, autoInstall: true });
    store.start();
    await flush();
    expect(log).toEqual([]);
    expect(store.get().found).toBeUndefined();
  });
  it("offers the update without downloading when installs are manual", async () => {
    const { log, store } = setup({ checkOnStart: true, autoInstall: false });
    store.start();
    await flush();
    expect(log).toEqual(["find", "markChecked"]);
    expect(store.get().found?.version).toBe("0.1.2");
    expect(store.get().staged).toBeUndefined();
  });
  it("stages the update when installs are automatic, and never cancels it on its own", async () => {
    const { log, staged, store } = setup({ checkOnStart: true, autoInstall: true });
    store.start();
    await flush();
    expect(log).toEqual(["find", "markChecked", "stage"]);
    expect(store.get().staged).toBe(staged);
    store.start();
    await flush();
    expect(log).not.toContain("cancel");
  });
  it("tells listeners when the result arrives", async () => {
    const { store } = setup({ checkOnStart: true, autoInstall: false });
    let calls = 0;
    store.subscribe(() => calls++);
    store.start();
    await flush();
    expect(calls).toBeGreaterThan(0);
  });
  it("keeps the notice hidden once hidden, while the staged install stays", async () => {
    const { staged, store } = setup({ checkOnStart: true, autoInstall: true });
    store.start();
    await flush();
    store.hide();
    expect(store.get().hidden).toBe(true);
    expect(store.get().staged).toBe(staged);
  });
  it("falls back to the plain notice when the download fails", async () => {
    const { store } = setup({ checkOnStart: true, autoInstall: true });
    const failing = createStartupUpdate({
      prefs: () => ({ checkOnStart: true, autoInstall: true }),
      find: async () => available,
      stage: async () => Promise.reject(new Error("offline")),
      markChecked: () => {},
    });
    failing.start();
    await flush();
    expect(failing.get().found?.version).toBe("0.1.2");
    expect(failing.get().staged).toBeUndefined();
    expect(store.get().found).toBeUndefined();
  });
  it("stays quiet when the check fails or finds nothing", async () => {
    const failed = setup({ checkOnStart: true, autoInstall: true }, new Error("offline"));
    failed.store.start();
    await flush();
    expect(failed.store.get().found).toBeUndefined();
    expect(failed.log).not.toContain("markChecked");
    const current = setup({ checkOnStart: true, autoInstall: true }, { kind: "current" });
    current.store.start();
    await flush();
    expect(current.store.get().found).toBeUndefined();
    expect(current.log).toEqual(["find", "markChecked"]);
  });
});
