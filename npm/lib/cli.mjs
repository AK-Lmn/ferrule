// The command line behind `npx @aklmnz/ferrule`. Everything that touches the outside world comes in through `deps`,
// so the tests run without a network, a disk or a real installer.
import { installedExe, installerName, parseSums, releaseUrls, verifyDownload } from "./release.mjs";

const USAGE = `Ferrule: one window for every AI agent skill on your PC.

Usage:
  ferrule              start the installed app
  ferrule install      download the installer for this version, check it, and run it
  ferrule install --silent
                       same, with no installer window (waits until it finishes)
  ferrule --version    print the version
  ferrule --help       print this text

Ferrule runs on Windows 11 only. The installer comes from the GitHub release
tagged v<version> and is checked against that release's SHA256SUMS.txt.`;

async function download(deps, url, as) {
  let res;
  try {
    res = await deps.fetch(url);
  } catch (e) {
    throw new Error(`could not download ${url}: ${e.message}`);
  }
  if (!res.ok) {
    throw new Error(
      `could not download ${url}: HTTP ${res.status} ${res.statusText}. ` +
        `Release v${deps.version} may not exist yet, or may still be a draft.`,
    );
  }
  return as === "text" ? res.text() : Buffer.from(await res.arrayBuffer());
}

async function open(deps) {
  const exe = (deps.installedExe ?? installedExe)(deps.env);
  if (!exe || !deps.exists(exe)) {
    deps.err("Ferrule is not installed. Run: npx @aklmnz/ferrule install");
    return 1;
  }
  await deps.launch(exe, [], { wait: false });
  deps.out("Started Ferrule.");
  return 0;
}

async function install(deps, silent) {
  const name = installerName(deps.version);
  const urls = releaseUrls(deps.version);
  try {
    const sums = parseSums(await download(deps, urls.sums, "text"));
    const bytes = await download(deps, urls.installer, "bytes");
    const check = verifyDownload(bytes, name, sums);
    if (!check.ok) {
      deps.err(`Not running the installer: ${check.reason}.`);
      return 1;
    }
    const path = await deps.writeTemp(name, bytes);
    deps.out(`Checked ${name} against SHA256SUMS.txt. Starting the installer.`);
    const code = await deps.launch(path, silent ? ["/S"] : [], { wait: silent });
    if (silent) await deps.removeTemp(path);
    return code ?? 0;
  } catch (e) {
    deps.err(e.message);
    return 1;
  }
}

/** Run one command. Returns the process exit code. */
export async function run(argv, deps) {
  const [cmd = "open", ...rest] = argv;
  if (cmd === "--version" || cmd === "-v") {
    deps.out(deps.version);
    return 0;
  }
  if (cmd === "--help" || cmd === "-h" || cmd === "help") {
    deps.out(USAGE);
    return 0;
  }
  if (cmd !== "open" && cmd !== "install") {
    deps.err(`unknown command: ${cmd}\n\n${USAGE}`);
    return 2;
  }
  if (deps.platform !== "win32") {
    deps.err("Ferrule runs on Windows 11 only, so there is nothing to start or install on this system.");
    return 1;
  }
  return cmd === "install" ? install(deps, rest.includes("--silent")) : open(deps);
}
