// ferrule-managed: OpenCode plugin written by Ferrule. Turn off auto-trigger in Ferrule to remove it.
//
// On each prompt it asks Ferrule's hook program which of your skills fit, and adds the matching
// skill text to the model's system context for that prompt. It never edits the prompt, never
// writes a file, and does nothing at all if the hook program is missing or fails.
import { spawn } from "node:child_process";

const COMMAND = __FERRULE_COMMAND__;
const ARGS = __FERRULE_ARGS__;
const TIMEOUT_MS = 8000;
const MAX_OUTPUT = 2_000_000;
const MAX_SESSIONS = 200;

/** Runs the hook program for one prompt. Resolves with text to add, or undefined. Never rejects. */
function ask(prompt) {
  return new Promise((resolve) => {
    let out = "";
    let done = false;
    let child;
    const finish = (value) => {
      if (done) return;
      done = true;
      clearTimeout(timer);
      resolve(value);
    };
    const stop = () => {
      try {
        child?.kill();
      } catch {}
      finish(undefined);
    };
    const timer = setTimeout(stop, TIMEOUT_MS);
    try {
      // No session id is sent, so the program's once-per-eight-prompts memory is not used: OpenCode
      // does not keep the added text in the chat, so it has to go in again on every model call.
      child = spawn(COMMAND, ARGS, { stdio: ["pipe", "pipe", "ignore"], windowsHide: true });
      child.on("error", () => finish(undefined));
      child.stdin.on("error", () => {});
      child.stdout.on("data", (chunk) => {
        out += chunk;
        if (out.length > MAX_OUTPUT) stop();
      });
      child.on("close", () => {
        try {
          const text = JSON.parse(out).hookSpecificOutput.additionalContext;
          finish(typeof text === "string" && text.trim() ? text : undefined);
        } catch {
          finish(undefined);
        }
      });
      child.stdin.end(JSON.stringify({ prompt }));
    } catch {
      finish(undefined);
    }
  });
}

export default {
  id: "ferrule",
  async setup(ctx) {
    // What the last prompt of each session matched. Kept until that session's next prompt.
    const pending = new Map();

    const onPrompt = await ctx.session.hook("prompt", async (event) => {
      try {
        const id = event?.sessionID;
        if (typeof id !== "string") return;
        pending.delete(id);
        const text = event.prompt?.text;
        if (typeof text !== "string" || !text.trim()) return;
        const found = await ask(text);
        if (!found) return;
        pending.set(id, found);
        while (pending.size > MAX_SESSIONS) pending.delete(pending.keys().next().value);
      } catch {}
    });

    const onContext = await ctx.session.hook("context", (event) => {
      try {
        const found = pending.get(event?.sessionID);
        if (found) event.system.push({ type: "text", text: found });
      } catch {}
    });

    return async () => {
      pending.clear();
      await onPrompt.dispose();
      await onContext.dispose();
    };
  },
};
