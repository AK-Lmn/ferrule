import type { MarkTone } from "../lib/chart";

/** Filled background and text colour per harness family. Paseo's yellow takes ink text for contrast. */
export const toneFill: Record<MarkTone, string> = {
  cc: "bg-el-cc text-raised",
  cx: "bg-el-cx text-raised",
  oc: "bg-el-oc text-raised",
  ag: "bg-el-ag text-raised",
  pa: "bg-el-pa text-ink",
  sh: "bg-el-sh text-raised",
  other: "bg-el-other text-raised",
};

/**
 * The element symbol of a harness, as drawn in the column head: 24px in a filled tile.
 * A harness that is missing shows the bare letters in dim, so it cannot be read as an Off cell.
 */
export function Tile({ symbol, tone, missing }: { symbol: string; tone: MarkTone; missing?: boolean }) {
  return (
    <span
      aria-hidden
      className={`flex size-11 items-center justify-center font-display text-[24px] font-semibold leading-none ${
        missing ? "text-dim" : toneFill[tone]
      }`}
    >
      {symbol}
    </span>
  );
}
