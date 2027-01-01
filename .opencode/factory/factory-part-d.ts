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
import {
  WORKTREES_ROOT,
  LOG_PATH,
  SPAWN_TIMEOUT_MS,
  log,
  sh,
  shOk,
  reconcileOrphans,
} from "./factory-part-b";
import {
  STATE_DIR,
  LOCK_DIR,
  rotateLog,
  acquireLock,
  asIssues,
} from "./factory-part-c";

export const STATE_FILE = join(STATE_DIR, "state.json");

export const SERVICE_REG = join(
  homedir(),
  ".local/state/opencode/service.json",
);

export function loadState(): FactoryState {
  try {
    const raw: unknown = JSON.parse(readFileSync(STATE_FILE, "utf-8"));
    const issues = (raw as { issues?: unknown }).issues;
    const out: FactoryState = { issues: {} };
    if (issues !== null && typeof issues === "object") {
      for (const [k, v] of Object.entries(issues as Record<string, unknown>)) {
        if (Number.isInteger(Number(k)) && isValidTracked(v)) {
          out.issues[k] = { ...v, attempts: v.attempts ?? 0 };
        } else {
          log(`state: запись #${k} битая — пропущена`);
        }
      }
    }
    return out;
  } catch {
    return { issues: {} };
  }
}

export const issueState = (v: unknown): "open" | "closed" | null => {
  if (v === null || typeof v !== "object") return null;
  const s = (v as { state?: unknown }).state;
  if (typeof s !== "string") return null;
  const norm = s.toLowerCase();
  return norm === "open" || norm === "closed" ? norm : null;
};

export async function notifyIssue(n: number, body: string): Promise<void> {
  const args = [
    GH_AS_AGENT,
    "issue",
    "comment",
    String(n),
    "--repo",
    REPO,
    "--body",
    body,
  ];
  if (await shOk(args)) return;
  await new Promise((r) => setTimeout(r, 15_000));
  if (!(await shOk(args)))
    log(`issue #${n}: уведомление не доставлено — ${body.slice(0, 80)}`);
}
