import type { ScanResult } from "./types";

const inTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** Ask the Rust backend to scan every harness folder. */
export async function scanHarnesses(): Promise<ScanResult> {
  if (inTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<ScanResult>("scan_harnesses");
  }
  // Plain browser (vite dev): read a local sample if one exists. Never shipped, git-ignored.
  const res = await fetch("/sample-scan.json");
  if (!res.ok) throw new Error("Not running inside Ferrule and no public/sample-scan.json to preview.");
  return (await res.json()) as ScanResult;
}