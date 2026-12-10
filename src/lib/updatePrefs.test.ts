import { describe, expect, it } from "vitest";
import { DEFAULT_PREFS, lastCheckedText, markChecked, readPrefs, readSkillCheck, startupPlan, writePrefs, writeSkillCheck, type KeyValue } from "./updatePrefs";

function memory(initial: Record<string, string> = {}): KeyValue & { data: Record<string, string> } {
  const data = { ...initial };
  return {
    data,
    getItem: (k) => (k in data ? data[k] : null),
    setItem: (k, v) => {
      data[k] = v;
    },
  };
}

describe("readPrefs", () => {
  it("checks on start and leaves installing to the user when nothing is saved", () => {
    expect(readPrefs(memory())).toEqual({ checkOnStart: true, autoInstall: false });
    expect(DEFAULT_PREFS).toEqual({ checkOnStart: true, autoInstall: false });
  });
  it("reads what was saved", () => {
    const s = memory();
    writePrefs(s, { checkOnStart: false, autoInstall: true, lastChecked: "2026-12-09T10:00:00.000Z" });
    expect(readPrefs(s)).toEqual({ checkOnStart: false, autoInstall: true, lastChecked: "2026-12-09T10:00:00.000Z" });
  });
  it("falls back to the defaults for broken or partial data", () => {
    expect(readPrefs(memory({ "ferrule.updates": "{not json" }))).toEqual(DEFAULT_PREFS);
    expect(readPrefs(memory({ "ferrule.updates": '{"autoInstall":"yes","checkOnStart":0}' }))).toEqual(DEFAULT_PREFS);
    expect(readPrefs(memory({ "ferrule.updates": '{"autoInstall":true}' }))).toEqual({ checkOnStart: true, autoInstall: true });
  });
  it("ignores a lastChecked that is not a date", () => {
    expect(readPrefs(memory({ "ferrule.updates": '{"lastChecked":"soon"}' })).lastChecked).toBeUndefined();
  });
  it("still works when storage itself throws", () => {
    const broken: KeyValue = {
      getItem: () => {
        throw new Error("denied");
      },
      setItem: () => {
        throw new Error("denied");
      },
    };
    expect(readPrefs(broken)).toEqual(DEFAULT_PREFS);
    expect(() => writePrefs(broken, DEFAULT_PREFS)).not.toThrow();
  });
});

describe("markChecked", () => {
  it("records the time and keeps the other choices", () => {
    const s = memory();
    writePrefs(s, { checkOnStart: false, autoInstall: true });
    const prefs = markChecked(s, new Date("2026-12-09T12:00:00.000Z"));
    expect(prefs).toEqual({ checkOnStart: false, autoInstall: true, lastChecked: "2026-12-09T12:00:00.000Z" });
    expect(readPrefs(s)).toEqual(prefs);
  });
});

describe("startupPlan", () => {
  it("does nothing at startup when checking is off, even with automatic installs on", () => {
    expect(startupPlan({ checkOnStart: false, autoInstall: true })).toBe("skip");
  });
  it("shows the notice when checking is on and installs are manual", () => {
    expect(startupPlan({ checkOnStart: true, autoInstall: false })).toBe("notify");
  });
  it("downloads in the background when both are on", () => {
    expect(startupPlan({ checkOnStart: true, autoInstall: true })).toBe("download");
  });
});

describe("lastCheckedText", () => {
  const now = new Date("2026-12-09T12:00:00.000Z");
  it("says never when there is no record", () => {
    expect(lastCheckedText(undefined, now)).toBe("Never checked");
  });
  it("says just now inside a minute", () => {
    expect(lastCheckedText("2026-12-09T11:59:30.000Z", now)).toBe("Last checked just now");
  });
  it("counts minutes and hours", () => {
    expect(lastCheckedText("2026-12-09T11:59:00.000Z", now)).toBe("Last checked 1 minute ago");
    expect(lastCheckedText("2026-12-09T11:15:00.000Z", now)).toBe("Last checked 45 minutes ago");
    expect(lastCheckedText("2026-12-09T09:00:00.000Z", now)).toBe("Last checked 3 hours ago");
  });
  it("counts days up to a week, then gives the date", () => {
    expect(lastCheckedText("2026-12-08T11:00:00.000Z", now)).toBe("Last checked yesterday");
    expect(lastCheckedText("2026-12-05T12:00:00.000Z", now)).toBe("Last checked 4 days ago");
    expect(lastCheckedText("2026-11-20T12:00:00.000Z", now)).toBe("Last checked 20 Nov 2026");
  });
  it("treats a time in the future as just now", () => {
    expect(lastCheckedText("2026-12-09T13:00:00.000Z", now)).toBe("Last checked just now");
  });
});

describe("skill update check on start", () => {
  it("is off until turned on", () => {
    expect(readSkillCheck(memory())).toBe(false);
  });
  it("remembers the choice", () => {
    const s = memory();
    writeSkillCheck(s, true);
    expect(readSkillCheck(s)).toBe(true);
    writeSkillCheck(s, false);
    expect(readSkillCheck(s)).toBe(false);
  });
  it("treats junk as off", () => {
    expect(readSkillCheck(memory({ "ferrule.skillUpdates": "{oops" }))).toBe(false);
    expect(readSkillCheck(memory({ "ferrule.skillUpdates": '{"checkOnStart":"yes"}' }))).toBe(false);
  });
});
