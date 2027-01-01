// Part of `factory.ts`, extracted without behavior change (uwuwu#3493).
import {
  appendFileSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  statSync,
  writeFileSync,
  renameSync,
  existsSync,
  rmSync,
} from "node:fs";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import {
  newUserComments,
  untrackedIssues,
  kickoffPrompt,
  wakeupPrompt,
  worktreePaths,
  isValidTracked,
  GH_AS_AGENT,
  type FactoryState,
  type IssueComment,
  type IssueRef,
  type TrackedIssue,
} from "./factory-lib";
import {
  REPO,
  LABEL,
  ALLOWED_AUTHORS,
  ORIGA,
  asComments,
  readdirSafe,
} from "./factory-part-a";

export const WORKTREES_ROOT = join(
  homedir(),
  ".local/share/origa-factory/worktrees",
);

export const LOG_PATH = join(
  homedir(),
  ".local/share/opencode/log/origa-factory.log",
);

export const SPAWN_TIMEOUT_MS = 60_000;

export const log = (m: string): void => {
  try {
    appendFileSync(LOG_PATH, `${new Date().toISOString()} ${m}\n`);
  } catch {}
};

export async function sh(cmd: string[]): Promise<string> {
  const proc = Bun.spawn({ cmd, cwd: ORIGA, stdout: "pipe", stderr: "pipe" });
  const killer = setTimeout(() => proc.kill(), SPAWN_TIMEOUT_MS);
  const [out, err] = await Promise.all([
    new Response(proc.stdout).text(),
    new Response(proc.stderr).text(),
  ]);
  const code = await proc.exited;
  clearTimeout(killer);
  if (code !== 0)
    throw new Error(
      `${cmd[0]} (${code}): ${(err.trim() || out.trim()).slice(0, 200)}`,
    );
  return out.trim();
}

export async function shOk(cmd: string[]): Promise<boolean> {
  try {
    await sh(cmd);
    return true;
  } catch {
    return false;
  }
}

export function reconcileOrphans(state: FactoryState): void {
  const known = new Set(Object.values(state.issues).map((t) => t.worktree));
  if (!existsSync(WORKTREES_ROOT)) return;
  for (const name of readdirSafe(WORKTREES_ROOT)) {
    const full = join(WORKTREES_ROOT, name);
    if (!known.has(full) && /^issue-\d+$/.test(name)) {
      try {
        log(`reconcile: осиротевший ворктри ${full} — удаляю`);
        rmSync(full, { recursive: true, force: true });
        void shOk(["git", "-C", ORIGA, "worktree", "prune"]);
        const m = name.match(/^issue-(\d+)$/);
        if (m) void shOk(["git", "-C", ORIGA, "branch", "-D", `work/${name}`]);
      } catch (e) {
        log(
          `reconcile: ${full} не удался — ${e} (не критично, попробую на след. старте)`,
        );
      }
    }
  }
}
