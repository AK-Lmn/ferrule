// Tests for the OpenCode plugin Ferrule installs. The plugin is a template; here it is filled in with
// node and a fake hook script, so the whole path (prompt hook -> hook program -> context hook) is real.
import { describe, expect, it } from "vitest";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { pathToFileURL } from "node:url";

const template = fs.readFileSync(new URL("./opencode-server.js", import.meta.url), "utf8");

const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "ferrule-oc-"));
let n = 0;

/** A fake `ferrule-hook`: reads stdin JSON, runs `body` with `input`, prints what it returns. */
function fakeHook(body) {
  const file = path.join(tmp, `hook-${n++}.cjs`);
  fs.writeFileSync(
    file,
    `let s=""; process.stdin.on("data",d=>s+=d); process.stdin.on("end",()=>{ const input=JSON.parse(s||"{}"); const out=(${body})(input); if(out!==undefined) process.stdout.write(out); });`,
  );
  return file;
}

async function load(script) {
  const source = template
    .replace("__FERRULE_COMMAND__", JSON.stringify(process.execPath))
    .replace("__FERRULE_ARGS__", JSON.stringify([script, "opencode"]));
  const file = path.join(tmp, `plugin-${n++}.mjs`);
  fs.writeFileSync(file, source);
  return (await import(pathToFileURL(file).href)).default;
}

/** The slice of OpenCode's plugin context the plugin touches. */
function fakeCtx() {
  const hooks = {};
  const disposed = [];
  return {
    hooks,
    disposed,
    session: {
      async hook(name, cb) {
        hooks[name] = cb;
        return { dispose: async () => void disposed.push(name) };
      },
    },
  };
}

const reply = (text) => JSON.stringify({ hookSpecificOutput: { hookEventName: "UserPromptSubmit", additionalContext: text } });

async function setup(script) {
  const plugin = await load(script);
  const ctx = fakeCtx();
  const cleanup = await plugin.setup(ctx);
  return { plugin, ctx, cleanup };
}

const promptEvent = (text, sessionID = "s1") => ({ sessionID, prompt: { text, files: [] }, metadata: {}, delivery: "steer" });
const contextEvent = (sessionID = "s1") => ({ sessionID, system: [{ type: "text", text: "base" }], messages: [], options: {}, tools: {}, agent: "build" });

describe("the OpenCode plugin", () => {
  it("has the id and shape OpenCode 2 loads", async () => {
    const plugin = await load(fakeHook(`() => undefined`));
    expect(plugin.id).toBe("ferrule");
    expect(typeof plugin.setup).toBe("function");
    expect(template.split("\n")[0]).toMatch(/ferrule-managed/);
  });

  it("registers a prompt hook and a context hook", async () => {
    const { ctx } = await setup(fakeHook(`() => undefined`));
    expect(Object.keys(ctx.hooks).sort()).toEqual(["context", "prompt"]);
  });

  it("adds the skill text to the system context when the hook matches", async () => {
    const { ctx } = await setup(fakeHook(`(i) => ${JSON.stringify(reply("SKILL TEXT"))}`));
    await ctx.hooks.prompt(promptEvent("extract the pdf"));
    const event = contextEvent();
    await ctx.hooks.context(event);
    expect(event.system).toEqual([
      { type: "text", text: "base" },
      { type: "text", text: "SKILL TEXT" },
    ]);
  });

  it("sends the prompt to the hook and never changes it", async () => {
    const { ctx } = await setup(fakeHook(`(i) => JSON.stringify({ hookSpecificOutput: { additionalContext: "GOT:" + i.prompt + "|" + ("session_id" in i) } })`));
    const event = promptEvent("hello  PDF  world");
    await ctx.hooks.prompt(event);
    expect(event.prompt.text).toBe("hello  PDF  world");
    expect(event.prompt.files).toEqual([]);
    const c = contextEvent();
    await ctx.hooks.context(c);
    // No session id is sent, so the hook's once-per-eight-prompts memory stays out of it.
    expect(c.system[1].text).toBe("GOT:hello  PDF  world|false");
  });

  it("adds nothing when the hook prints nothing", async () => {
    const { ctx } = await setup(fakeHook(`() => undefined`));
    await ctx.hooks.prompt(promptEvent("what is the weather"));
    const event = contextEvent();
    await ctx.hooks.context(event);
    expect(event.system).toHaveLength(1);
  });

  it("fails open on garbage output, a crash, a missing program and blank prompts", async () => {
    for (const body of [`() => "not json"`, `() => { process.exit(3); }`, `() => JSON.stringify({ hookSpecificOutput: { additionalContext: 5 } })`]) {
      const { ctx } = await setup(fakeHook(body));
      await ctx.hooks.prompt(promptEvent("extract the pdf"));
      const event = contextEvent();
      await ctx.hooks.context(event);
      expect(event.system).toHaveLength(1);
    }

    const missing = await load(fakeHook(`() => undefined`));
    const src = template.replace("__FERRULE_COMMAND__", JSON.stringify(path.join(tmp, "nope.exe"))).replace("__FERRULE_ARGS__", "[]");
    const file = path.join(tmp, `missing-${n++}.mjs`);
    fs.writeFileSync(file, src);
    const gone = (await import(pathToFileURL(file).href)).default;
    const ctx = fakeCtx();
    await gone.setup(ctx);
    await expect(ctx.hooks.prompt(promptEvent("extract the pdf"))).resolves.toBeUndefined();
    const event = contextEvent();
    await ctx.hooks.context(event);
    expect(event.system).toHaveLength(1);
    expect(missing.id).toBe("ferrule");

    const { ctx: c2 } = await setup(fakeHook(`() => ${JSON.stringify(reply("X"))}`));
    await c2.hooks.prompt(promptEvent("   "));
    const e2 = contextEvent();
    await c2.hooks.context(e2);
    expect(e2.system).toHaveLength(1);
  });

  it("keeps each session's match to itself", async () => {
    const { ctx } = await setup(fakeHook(`(i) => JSON.stringify({hookSpecificOutput:{additionalContext:"for "+i.prompt}})`));
    await ctx.hooks.prompt(promptEvent("one", "a"));
    await ctx.hooks.prompt(promptEvent("two", "b"));
    const a = contextEvent("a");
    const b = contextEvent("b");
    const c = contextEvent("c");
    await ctx.hooks.context(a);
    await ctx.hooks.context(b);
    await ctx.hooks.context(c);
    expect(a.system[1].text).toBe("for one");
    expect(b.system[1].text).toBe("for two");
    expect(c.system).toHaveLength(1);
  });

  it("keeps the skill for every model call of the same prompt, then drops it on a prompt that matches nothing", async () => {
    const { ctx } = await setup(fakeHook(`(i) => i.prompt.includes("pdf") ? ${JSON.stringify(reply("PDF SKILL"))} : undefined`));
    await ctx.hooks.prompt(promptEvent("use the pdf skill"));
    for (let i = 0; i < 3; i++) {
      const e = contextEvent();
      await ctx.hooks.context(e);
      expect(e.system[1]?.text).toBe("PDF SKILL"); // tool-driven continuations still see it
    }
    await ctx.hooks.prompt(promptEvent("thanks, now something else"));
    const after = contextEvent();
    await ctx.hooks.context(after);
    expect(after.system).toHaveLength(1);
  });

  it("gives up on a slow hook instead of holding the prompt", async () => {
    const slow = template.replace("const TIMEOUT_MS = 8000;", "const TIMEOUT_MS = 300;");
    expect(slow).not.toBe(template);
    const script = fakeHook(`() => { setTimeout(() => process.stdout.write(${JSON.stringify(reply("LATE"))}), 5000); }`);
    const source = slow.replace("__FERRULE_COMMAND__", JSON.stringify(process.execPath)).replace("__FERRULE_ARGS__", JSON.stringify([script]));
    const file = path.join(tmp, `slow-${n++}.mjs`);
    fs.writeFileSync(file, source);
    const plugin = (await import(pathToFileURL(file).href)).default;
    const ctx = fakeCtx();
    await plugin.setup(ctx);
    const started = Date.now();
    await ctx.hooks.prompt(promptEvent("extract the pdf"));
    expect(Date.now() - started).toBeLessThan(3000);
    const e = contextEvent();
    await ctx.hooks.context(e);
    expect(e.system).toHaveLength(1);
  });

  it("ignores an event with no session id", async () => {
    const { ctx } = await setup(fakeHook(`() => ${JSON.stringify(reply("X"))}`));
    await expect(ctx.hooks.prompt({ prompt: { text: "pdf" } })).resolves.toBeUndefined();
    const e = contextEvent(undefined);
    await ctx.hooks.context(e);
    expect(e.system).toHaveLength(1);
  });

  it("disposes both hooks when OpenCode unloads it", async () => {
    const { ctx, cleanup } = await setup(fakeHook(`() => undefined`));
    expect(typeof cleanup).toBe("function");
    await cleanup();
    expect(ctx.disposed.sort()).toEqual(["context", "prompt"]);
  });
});
