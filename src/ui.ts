// Shared control styles. Focus rings come from the global :focus-visible rule in index.css.

import type { Tone } from "./lib/auto";

/** Status words are coloured text, never boxed badges. */
export const toneText: Record<Tone, string> = {
  on: "text-el-oc",
  off: "text-dim",
  warn: "text-problem",
  blocked: "text-problem",
  native: "text-dim",
};

export const status = "text-[12px] font-medium";

const base =
  "inline-flex h-9 shrink-0 items-center justify-center gap-2 border px-3.5 font-medium transition-[background-color,border-color,color,opacity,scale] duration-150 active:scale-98 disabled:cursor-not-allowed disabled:opacity-45 disabled:active:scale-100";

/** Secondary action: white on the chart paper, one-pixel rule. */
export const btn = `${base} border-rule bg-raised text-ink hover:border-ink active:bg-ground`;

/** The one main action on a screen. */
export const btnPrimary = `${base} border-ink bg-ink text-raised hover:bg-ink-hover active:bg-ink`;

/** A second click that overwrites or discards. */
export const btnDanger = `${base} border-problem bg-problem text-raised hover:opacity-90`;

/** Small text action, for "Use default" and the like. */
export const link = "text-dim underline underline-offset-2 hover:text-ink disabled:opacity-45";

export const field =
  "h-9 w-full min-w-0 border border-rule bg-raised px-3 text-ink placeholder:text-dim hover:border-rule-strong disabled:opacity-60 aria-[invalid=true]:border-problem";

export const fieldMono = `${field} font-mono text-[12px]`;

export const area =
  "w-full border border-rule bg-raised px-3 py-2 font-mono text-[12px] text-ink placeholder:text-dim hover:border-rule-strong";

export const select = `${field} pr-8`;

export const label = "block font-medium text-ink";

/** A page section: a one-pixel rule above, no box around. */
export const section = "border-t border-rule py-6 first:border-t-0 first:pt-0";

export const heading = "font-display text-[17px] font-medium text-ink";

/** A page of settings-like content, centred under the top bar. */
export const page = "mx-auto w-full max-w-[960px] px-8 py-8";
