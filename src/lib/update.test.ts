import { describe, expect, it } from "vitest";
import {
  applyEvent,
  checkErrorText,
  checkMessage,
  findUpdate,
  progressText,
  stageUpdate,
  startProgress,
  type PendingUpdate,
  type UpdateDeps,
} from "./update";

const fakeUpdate: PendingUpdate = {
  version: "1.0.1",
  body: "Fixes the scan",
  downloadAndInstall: async () => {},
  download: async () => {},
  install: async () => {},
};

/** An update that records what was called, in order. */
function recorder(over: Partial<PendingUpdate> = {}) {
  const calls: string[] = [];
  const update: PendingUpdate = {
    ...fakeUpdate,
    download: async () => {
      calls.push("download");
    },
    install: async () => {
      calls.push("install");
    },
    ...over,
  };
  let onClose: (() => Promise<void>) | undefined;
  const hookClose = async (h: () => Promise<void>) => {
    calls.push("hook");
    onClose = h;
    return () => {
      calls.push("unhook");
    };
  };
  return { calls, update, hookClose, close: () => onClose?.() };
}

describe("stageUpdate", () => {
  it("downloads first and only then waits for Ferrule to close", async () => {
    const r = recorder();
    await stageUpdate(r.update, r.hookClose, () => true);
    expect(r.calls).toEqual(["download", "hook"]);
  });
  it("installs when Ferrule closes", async () => {
    const r = recorder();
    await stageUpdate(r.update, r.hookClose, () => true);
    await r.close();
    expect(r.calls).toEqual(["download", "hook", "install"]);
  });
  it("skips the install on close when automatic installs were turned off since", async () => {
    const r = recorder();
    await stageUpdate(r.update, r.hookClose, () => false);
    await r.close();
    expect(r.calls).toEqual(["download", "hook"]);
  });
  it("lets Ferrule close even when the install fails", async () => {
    const r = recorder({ install: async () => Promise.reject(new Error("signature mismatch")) });
    await stageUpdate(r.update, r.hookClose, () => true);
    await expect(r.close()).resolves.toBeUndefined();
  });
  it("hooks nothing when the download fails", async () => {
    const r = recorder({ download: async () => Promise.reject(new Error("offline")) });
    await expect(stageUpdate(r.update, r.hookClose, () => true)).rejects.toThrow("offline");
    expect(r.calls).toEqual([]);
  });
  it("can be cancelled, which stops the install on close", async () => {
    const r = recorder();
    const staged = await stageUpdate(r.update, r.hookClose, () => true);
    staged.cancel();
    expect(r.calls).toEqual(["download", "hook", "unhook"]);
  });
  it("can install right away", async () => {
    const r = recorder();
    const staged = await stageUpdate(r.update, r.hookClose, () => true);
    await staged.installNow();
    expect(r.calls).toEqual(["download", "hook", "install"]);
  });
});

function deps(over: Partial<UpdateDeps> = {}): UpdateDeps {
  return {
    inTauri: true,
    available: async () => true,
    check: async () => fakeUpdate,
    ...over,
  };
}

describe("findUpdate", () => {
  it("says the build cannot update itself outside the desktop app", async () => {
    let asked = false;
    const r = await findUpdate(deps({ inTauri: false, available: async () => ((asked = true), true) }));
    expect(r).toEqual({ kind: "unavailable" });
    expect(asked).toBe(false);
  });
  it("says the build cannot update itself when it carries no updater key, and never calls check", async () => {
    let checked = false;
    const r = await findUpdate(deps({ available: async () => false, check: async () => ((checked = true), null) }));
    expect(r).toEqual({ kind: "unavailable" });
    expect(checked).toBe(false);
  });
  it("reports the current version as up to date", async () => {
    expect(await findUpdate(deps({ check: async () => null }))).toEqual({ kind: "current" });
  });
  it("returns the new version, its notes, and the update to install", async () => {
    const r = await findUpdate(deps());
    expect(r.kind).toBe("available");
    if (r.kind !== "available") return;
    expect(r.version).toBe("1.0.1");
    expect(r.notes).toBe("Fixes the scan");
    expect(r.update).toBe(fakeUpdate);
  });
  it("drops empty notes", async () => {
    const r = await findUpdate(deps({ check: async () => ({ ...fakeUpdate, body: "  " }) }));
    expect(r.kind === "available" && r.notes).toBeUndefined();
  });
  it("lets a failed check throw, so the caller decides whether to show it", async () => {
    await expect(findUpdate(deps({ check: async () => Promise.reject(new Error("offline")) }))).rejects.toThrow("offline");
  });
});

describe("download progress", () => {
  it("counts bytes against the size the server announced", () => {
    let p = applyEvent(startProgress(), { event: "Started", data: { contentLength: 1000 } });
    p = applyEvent(p, { event: "Progress", data: { chunkLength: 250 } });
    p = applyEvent(p, { event: "Progress", data: { chunkLength: 170 } });
    expect(p).toEqual({ downloaded: 420, total: 1000, done: false });
    expect(progressText(p)).toBe("Downloading 42%");
  });
  it("shows megabytes when the size is unknown", () => {
    let p = applyEvent(startProgress(), { event: "Started", data: {} });
    p = applyEvent(p, { event: "Progress", data: { chunkLength: 1_572_864 } });
    expect(progressText(p)).toBe("Downloading 1.5 MB");
  });
  it("never shows more than 100%", () => {
    let p = applyEvent(startProgress(), { event: "Started", data: { contentLength: 100 } });
    p = applyEvent(p, { event: "Progress", data: { chunkLength: 150 } });
    expect(progressText(p)).toBe("Downloading 100%");
  });
  it("says the installer is starting once the download finishes", () => {
    const p = applyEvent(startProgress(), { event: "Finished" });
    expect(p.done).toBe(true);
    expect(progressText(p)).toMatch(/installer/i);
  });
  it("says it is starting before any bytes arrive", () => {
    expect(progressText(startProgress())).toBe("Starting download");
  });
});

describe("checkErrorText", () => {
  const plain = "No update information found. You may be offline, or no release has been published yet.";
  it("explains a missing or unreadable latest.json in plain words", () => {
    expect(checkErrorText("Could not fetch a valid release JSON from the remote")).toBe(plain);
  });
  it("treats network failures the same way", () => {
    expect(checkErrorText("error sending request for url (https://github.com/x/latest.json)")).toBe(plain);
    expect(checkErrorText("Network Error: dns error: no such host is known")).toBe(plain);
    expect(checkErrorText("operation timed out")).toBe(plain);
  });
  it("keeps any other error, with a lead-in", () => {
    expect(checkErrorText("signature mismatch")).toBe("Could not check for updates: signature mismatch");
  });
});

describe("checkMessage", () => {
  it("has a plain line for each result of a manual check", () => {
    expect(checkMessage({ kind: "current" })).toBe("You have the latest version.");
    expect(checkMessage({ kind: "unavailable" })).toMatch(/cannot update itself/);
    expect(checkMessage({ kind: "available", version: "1.0.1", update: fakeUpdate })).toBe("Ferrule 1.0.1 is available.");
  });
});
