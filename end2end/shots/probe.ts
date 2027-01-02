import { execFile } from "node:child_process";
import {
  existsSync,
  readFileSync,
  readlinkSync,
  readdirSync,
  statSync,
} from "node:fs";
import { homedir } from "node:os";
import { isAbsolute, join, relative as relativePath } from "node:path";
import { promisify } from "node:util";

const run = promisify(execFile);

/** A process listening on a port. */
export interface ListenerInfo {
  port: number;
  pid: number | null;
  /** Working directory of the process — the zombie-worktree signal. */
  cwd: string | null;
}

/** Corpus object probed to detect a stale local corpus. */
export interface CorpusProbe {
  path: string;
  present: boolean;
}

/** Whether the local corpus carries the branded fonts. */
export interface FontState {
  /** The fonts dir the build reads exists (build mode). */
  sourcePresent: boolean;
  /** The served bundle injects `@font-face` for Cormorant (dist mode). */
  bakedInBundle: boolean;
}

/**
 * The fonts dir the build reads (mirror of build.rs `cdn_dir`): the
 * `$ORIGA_CDN_DIR` override (empty counts as unset), else `~/origa-cdn` —
 * when the corpus carries a `fonts/` dir. `null` — no fonts source
 * anywhere, the build bakes a sans-serif bundle.
 *
 * Deliberately not `resolveCdnSource().cacheDir`: that chain picks the
 * corpus for shot content (`ORIGA_CDN_CACHE_DIR` first), while the build
 * registry follows the corpus canon only. Mirroring the serving chain here
 * would pass preflight on a corpus the build never reads — the round-5
 * review seam (task 20261110041750-4bs23o3).
 *
 * Directory check, not a bare exists: build.rs resolves with `is_dir()`, so
 * a regular file named `fonts` degrades the build to sans-serif and the
 * mirror must say the same thing.
 */
export function resolveBuildFontsDir(
  explicitDir: string | undefined,
  home: string,
): string | null {
  const corpus = explicitDir ? explicitDir : join(home, "origa-cdn");
  const fonts = join(corpus, "fonts");
  return isDirectory(fonts) ? fonts : null;
}

/** Whether the path exists and is a directory (symlinks resolved). */
function isDirectory(path: string): boolean {
  try {
    return statSync(path).isDirectory();
  } catch {
    return false;
  }
}

/** Font availability of the local corpus and of the built bundle. */
export function inspectFonts(
  explicitCdnDir: string | undefined,
  distDir: string,
): FontState {
  const sourcePresent =
    resolveBuildFontsDir(explicitCdnDir, homedir()) !== null;
  return { sourcePresent, bakedInBundle: bundleHasBrandedFonts(distDir) };
}

/**
 * Lists the processes listening on a TCP port.
 *
 * `ss` is Linux-only and does not report the working directory — that
 * comes from `/proc/<pid>/cwd`. On platforms without either tool the
 * probe degrades to "no information" instead of failing the capture.
 */
export async function listListeners(port: number): Promise<ListenerInfo[]> {
  const linux = await readLinuxListeners(port);
  if (linux !== null) return linux;
  return await readDarwinListeners(port);
}

async function readLinuxListeners(
  port: number,
): Promise<ListenerInfo[] | null> {
  let stdout: string;
  try {
    ({ stdout } = await run("ss", ["-tlnpH", `sport = :${port}`], {
      timeout: 5_000,
    }));
  } catch {
    return null;
  }
  const listeners: ListenerInfo[] = [];
  for (const line of stdout.split("\n")) {
    if (!line.includes(`:${port}`)) continue;
    const pidMatch = /pid=(\d+)/.exec(line);
    const pid = pidMatch ? Number(pidMatch[1]) : null;
    listeners.push({ port, pid, cwd: pid === null ? null : readProcCwd(pid) });
  }
  return listeners;
}

async function readDarwinListeners(port: number): Promise<ListenerInfo[]> {
  try {
    const { stdout } = await run(
      "lsof",
      ["-nP", `-iTCP:${port}`, "-sTCP:LISTEN", "-Fpc"],
      {
        timeout: 5_000,
      },
    );
    const listeners: ListenerInfo[] = [];
    let pid: number | null = null;
    for (const line of stdout.split("\n")) {
      if (line.startsWith("p")) {
        pid = Number(line.slice(1).trim());
      } else if (line.startsWith("c") && pid !== null) {
        listeners.push({ port, pid, cwd: null });
        pid = null;
      }
    }
    return listeners;
  } catch {
    return [];
  }
}

/** Working directory of a process (Linux only). */
export function readProcCwd(pid: number): string | null {
  try {
    // /proc/<pid>/cwd is a symlink to a directory: readFileSync would
    // fail with EISDIR — the link target is the answer.
    return readlinkSync(`/proc/${pid}/cwd`) || null;
  } catch {
    return null;
  }
}

/**
 * Picks a small object of the CDN manifest and checks whether the local
 * corpus still carries it.
 *
 * The manifest is the repo's inventory of the corpus (1209 paths), so the
 * probe is reproducible. A missing object means the local corpus lags
 * behind the deployment — a warning, not a failure: the capture still
 * renders, it just shows older content.
 */
export function probeCorpus(
  manifestPath: string,
  cacheDir: string,
): CorpusProbe | null {
  if (!existsSync(manifestPath)) return null;
  const entries = readFileSync(manifestPath, "utf-8")
    .split("\n")
    .filter(Boolean);
  for (const entry of entries) {
    const file = join(cacheDir, entry);
    try {
      const stats = statSync(file);
      if (stats.isFile() && stats.size < 1_000_000) {
        return { path: entry, present: true };
      }
    } catch {
      return { path: entry, present: false };
    }
  }
  return null;
}

/**
 * Whether the built bundle injects `@font-face` for Cormorant and ships the
 * woff2 files — including the Noto Sans body face (uwuwu#2118): without the
 * `noto-sans-latin*.woff2` file in `dist/public/fonts` the frames would be
 * captured with the system sans body even though the Cormorant check passes.
 */
function bundleHasBrandedFonts(distDir: string): boolean {
  try {
    const fontFiles = existsSync(join(distDir, "public", "fonts"))
      ? readdirSync(join(distDir, "public", "fonts")).filter((name) =>
          name.endsWith(".woff2"),
        )
      : [];
    if (fontFiles.length === 0) return false;
    if (!fontFiles.some((name) => name.startsWith("noto-sans-latin"))) {
      return false;
    }
    return readdirSync(distDir)
      .filter((name) => name.endsWith(".css"))
      .some((name) => {
        const css = readFileSync(join(distDir, name), "utf-8");
        return css.includes("@font-face") && css.includes("Cormorant");
      });
  } catch {
    return false;
  }
}

/**
 * Whether the built bundle still carries the trunk live-reload bridge.
 *
 * `trunk serve` mutates `dist/index.html`; serving that file statically
 * breaks the WASM load mid-capture.
 */
export function isDistPoisoned(distDir: string): boolean {
  try {
    return readFileSync(join(distDir, "index.html"), "utf-8").includes(
      ".well-known/trunk/ws",
    );
  } catch {
    return false;
  }
}

/**
 * Whether the tree is cold for a wasm32 debug build (uwuwu#2556).
 *
 * The slice-1 probe measured both candidates: deleting only
 * `origa_ui/dist` with a warm `target/` rebuilds fast, so the absence
 * of dist does not predict a slow build — the absence of wasm32 debug
 * artifacts does (a fresh worktree has no `target/` at all). An empty
 * artifacts dir counts as cold: an interrupted first build left
 * nothing reusable behind.
 */
export function probeColdBuild(repoRoot: string): boolean {
  const artifacts = join(repoRoot, "target", "wasm32-unknown-unknown", "debug");
  try {
    return readdirSync(artifacts).length === 0;
  } catch {
    return true;
  }
}

/** Whether the AWS profile the upload needs exists in the credentials file. */
export function hasAwsProfile(profile: string): boolean {
  try {
    const credentials = readFileSync(
      join(homedir(), ".aws", "credentials"),
      "utf-8",
    );
    return credentials
      .split("\n")
      .some((line) => line.trim() === `[${profile}]`);
  } catch {
    return false;
  }
}

/** Where the screenshot upload credentials come from: env keys win, an
 * explicitly named profile is the laptop fallback (uwuwu #3578 R-4). */
export interface UploadCredentials {
  profile: string | null;
}

export const UPLOAD_CREDENTIALS_HINT =
  "нет кредов для заливки кадров в дев-CDN: задайте AWS_ACCESS_KEY_ID/" +
  "AWS_SECRET_ACCESS_KEY из секретов uwuwu (проект origa, TIGRIS_ACCESS_KEY_ID — " +
  "дев-ключ) или ORIGA_CDN_PROFILE=<профиль> (ноутбук владельца)";

export function resolveUploadCredentials(
  env: NodeJS.ProcessEnv = process.env,
): UploadCredentials | null {
  if (env.AWS_ACCESS_KEY_ID) return { profile: null };
  const profile = env.ORIGA_CDN_PROFILE;
  if (profile && hasAwsProfile(profile)) return { profile };
  return null;
}

/** Whether a path lies inside another path (the same path counts as inside). */
export function isInside(inner: string, outer: string): boolean {
  // path.relative works with the separator of the platform — a string
  // comparison would miss the Windows backslash.
  const relative = relativePath(outer, inner);
  return !relative.startsWith("..") && !isAbsolute(relative);
}
