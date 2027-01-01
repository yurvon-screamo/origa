// Part of `capture-selective.ts`, extracted without behavior change (uwuwu#3493).
import { spawnSync } from "node:child_process";

export const FEATURES_RELPATH = "end2end/documentation/features";

export const LEGACY_IMAGES_RELPATH = "docs/ui-screenshots/images";

export function baseFramePaths(
  repoRoot: string,
  ref: string,
): Map<string, string> {
  const paths = new Map<string, string>();
  for (const dir of [FEATURES_RELPATH, LEGACY_IMAGES_RELPATH]) {
    const result = spawnSync(
      "git",
      ["-C", repoRoot, "ls-tree", "-r", "--name-only", ref, "--", dir],
      { maxBuffer: 64 * 1024 * 1024, encoding: "utf-8" },
    );
    if (result.status !== 0) {
      // A base predating the directory simply has no frames there.
      if (String(result.stderr ?? "").includes("Not a valid object name"))
        continue;
      throw new Error(
        `git ls-tree ${ref} failed: ${String(result.stderr ?? "").trim()}`,
      );
    }
    for (const line of result.stdout.split("\n")) {
      if (!line.endsWith(".png")) continue;
      const base = line.split("/").pop() as string;
      const key = base.replace(/\.png$/, "");
      if (!paths.has(key)) paths.set(key, line);
    }
  }
  return paths;
}

export function baseFrame(
  repoRoot: string,
  ref: string,
  key: string,
  paths: Map<string, string>,
): Buffer | null {
  const relpath = paths.get(key);
  if (relpath === undefined) return null;
  const result = spawnSync(
    "git",
    ["-C", repoRoot, "show", `${ref}:${relpath}`],
    {
      maxBuffer: 64 * 1024 * 1024,
    },
  );
  if (result.status === 0) return result.stdout;
  const stderr = String(result.stderr ?? "");
  if (
    /exists on disk, but not in|does not exist|not a valid object name/.test(
      stderr,
    )
  ) {
    return null;
  }
  throw new Error(`git show ${ref}:${relpath} failed: ${stderr.trim()}`);
}

export const INVENTORY_RELPATH = "end2end/documentation/inventory.toml";

export const GEN_RELPATH = "end2end/shots/inventory.generated.ts";

export function gitBlobText(
  repoRoot: string,
  ref: string,
  relpath: string,
): string | null {
  const verify = spawnSync(
    "git",
    ["-C", repoRoot, "rev-parse", "--verify", `${ref}^{commit}`],
    { encoding: "utf-8" },
  );
  if (verify.status !== 0) {
    throw new Error(
      `proof capture: anchor commit ${ref} is not present in this checkout ` +
        `(git rev-parse --verify ${ref}^{commit} failed) — capture at a committed HEAD`,
    );
  }
  const result = spawnSync(
    "git",
    ["-C", repoRoot, "show", `${ref}:${relpath}`],
    { maxBuffer: 64 * 1024 * 1024, encoding: "utf-8" },
  );
  if (result.status === 0) return result.stdout;
  const stderr = String(result.stderr ?? "");
  if (
    /exists on disk, but not in|does not exist|not a valid object name/.test(
      stderr,
    )
  ) {
    return null;
  }
  throw new Error(`git show ${ref}:${relpath} failed: ${stderr.trim()}`);
}
