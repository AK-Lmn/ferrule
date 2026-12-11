// Names for the programs Tauri ships beside the app. Kept free of I/O so it can be tested.

const exe = (triple) => (triple.includes("windows") ? ".exe" : "");

/** The cargo binaries bundled next to ferrule(.exe): the prompt hook and the command line. */
export const SIDECARS = ["ferrule-hook", "ferrule-cli"];

/** The file `cargo build` writes for a binary. */
export const builtName = (bin, triple) => `${bin}${exe(triple)}`;

/** The name Tauri looks for before bundling: the sidecar name plus the target triple. */
export const sidecarName = (bin, triple) => `${bin}-${triple}${exe(triple)}`;

/** The `host:` line of `rustc -vV`. */
export function hostTriple(rustcVerbose) {
  const line = rustcVerbose.split(/\r?\n/).find((l) => l.startsWith("host:"));
  if (!line) throw new Error("could not find the host line in `rustc -vV`");
  return line.slice("host:".length).trim();
}
