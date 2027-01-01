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
  WORKTREES_ROOT,
  LOG_PATH,
  SPAWN_TIMEOUT_MS,
  log,
  sh,
  shOk,
  reconcileOrphans,
} from "./factory-part-b";

export const STATE_DIR = join(homedir(), ".local/state/origa-factory");

export const LOCK_DIR = join(homedir(), ".local/state/origa-factory/lock");

export function rotateLog(): void {
  try {
    if (!existsSync(LOG_PATH)) return;
    if (statSync(LOG_PATH).size > 5 * 1024 * 1024) {
      rmSync(`${LOG_PATH}.old`, { force: true });
      renameSync(LOG_PATH, `${LOG_PATH}.old`);
    }
  } catch {}
}

export function acquireLock(): boolean {
  try {
    mkdirSync(LOCK_DIR, { recursive: false });
  } catch {
    // каталог есть: жив ли владелец?
    try {
      const pid = Number(readFileSync(join(LOCK_DIR, "pid"), "utf-8").trim());
      if (Number.isInteger(pid)) {
        process.kill(pid, 0); // бросает, если процесс мёртв
        return false; // живой конкурент
      }
    } catch {
      // pid-файла нет или процесс мёртв — захватываем брошенный lock
    }
    try {
      rmSync(LOCK_DIR, { recursive: true, force: true });
      mkdirSync(LOCK_DIR, { recursive: false });
    } catch {
      return false;
    }
  }
  writeFileSync(join(LOCK_DIR, "pid"), String(process.pid));
  const release = (): void => {
    try {
      rmSync(LOCK_DIR, { recursive: true, force: true });
    } catch {}
    process.exit(0);
  };
  process.on("SIGTERM", release);
  process.on("SIGINT", release);
  return true;
}

export const asIssues = (v: unknown): IssueRef[] | null =>
  Array.isArray(v)
    ? v.filter(
        (i): i is IssueRef =>
          i !== null &&
          typeof i === "object" &&
          typeof (i as IssueRef).number === "number" &&
          typeof (i as IssueRef).title === "string",
      )
    : null;
