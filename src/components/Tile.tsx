import type { MarkTone } from "../lib/chart";
import { harnessLogo } from "../lib/logos";

/** Filled background and text colour per harness family. Paseo's yellow takes ink for contrast. */
export const toneFill: Record<MarkTone, string> = {
  cc: "bg-el-cc text-raised",
  cx: "bg-el-cx text-raised",
  oc: "bg-el-oc text-raised",
  ag: "bg-el-ag text-raised",
  pa: "bg-el-pa text-ink",
  sh: "bg-el-sh text-raised",
  other: "bg-el-other text-raised",
};

/** A harness's one-colour logo in currentColor, or its two letters when Ferrule has no logo for it. */
export function Mark({ id, symbol, className }: { id: string; symbol: string; className: string }) {
  const logo = harnessLogo(id);
  if (!logo) return <span className="font-display font-semibold leading-none">{symbol}</span>;
  return (
    <svg aria-hidden viewBox={logo.viewBox} fill="currentColor" fillRule="evenodd" className={className}>
      <path d={logo.d} />
    </svg>
  );
}

/**
 * The harness mark in the column head: a 44px filled tile with a 24px logo.
 * A harness that is missing shows its logo in dim with no fill, so it cannot be read as an Off cell.
 */
export function Tile({ id, symbol, tone, missing }: { id: string; symbol: string; tone: MarkTone; missing?: boolean }) {
  return (
    <span
      aria-hidden
      className={`flex size-11 items-center justify-center text-[24px] transition-[background-color,color,translate] duration-200 ease-out group-hover:-translate-y-0.5 ${missing ? "text-dim" : toneFill[tone]}`}
    >
      <Mark id={id} symbol={symbol} className="size-6" />
    </span>
  );
}
