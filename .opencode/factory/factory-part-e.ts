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
import {
  STATE_FILE,
  SERVICE_REG,
  loadState,
  issueState,
  notifyIssue,
} from "./factory-part-d";
import type { IssueView } from "./factory";

export const POLL_SEC = 60;

export const MODEL = {
  providerID: "zai-coding-plan",
  id: "glm-5.3-flash",
} as const;

export const REST_TIMEOUT_MS = 15_000;

export const MAX_ATTEMPTS = 3;

export const ISSUE_LIMIT = 300;

export function saveState(state: FactoryState): void {
  mkdirSync(STATE_DIR, { recursive: true });
  const tmp = `${STATE_FILE}.tmp`;
  writeFileSync(tmp, JSON.stringify(state, null, 2));
  renameSync(tmp, STATE_FILE);
}

export async function ghJson<T>(
  args: string[],
  fields: string,
  guard: (v: unknown) => T | null,
): Promise<T | null> {
  try {
    const out = await sh(["gh", ...args, "--json", fields]);
    const parsed: unknown = JSON.parse(out === "" ? "{}" : out);
    return guard(parsed);
  } catch (e) {
    log(`gh ${args.join(" ")}: ${e}`);
    return null;
  }
}

export async function listOpenIssues(): Promise<IssueRef[]> {
  return (
    (await ghJson(
      [
        "issue",
        "list",
        "--repo",
        REPO,
        "--label",
        LABEL,
        "--state",
        "open",
        "--limit",
        String(ISSUE_LIMIT),
      ],
      "number,title,body,state,updatedAt",
      asIssues,
    )) ?? []
  );
}

export async function viewIssue(n: number): Promise<IssueView | null> {
  const raw = await ghJson(
    ["issue", "view", String(n), "--repo", REPO],
    "state,comments",
    (v): unknown => v,
  );
  if (raw === null) return null;
  const state = issueState(raw);
  const comments = asComments(raw);
  if (state === null || comments === null) return null;
  return { state, comments };
}

export async function registerFailure(
  n: number,
  state: FactoryState,
  seed: number,
  err: unknown,
): Promise<void> {
  const key = String(n);
  const attempts = seed + 1;
  const entry: TrackedIssue = state.issues[key] ?? {
    sessionID: "",
    worktree: "",
    branch: "",
    lastCommentAt: "",
    lastCommentId: "",
    createdAt: Date.now(),
    attempts: 0,
  };
  entry.attempts = attempts;
  state.issues[key] = entry;
  saveState(state);
  log(`issue #${n}: старт не удался (попытка ${attempts}) — ${err}`);
  if (attempts >= MAX_ATTEMPTS) {
    await notifyIssue(
      n,
      `🤖 [factory] не смог завестись (попытка ${attempts}). Проверь лог ~/.local/share/opencode/log/origa-factory.log и напиши комментарий — попробую снова.`,
    );
  }
}

export function viewedToRef(n: number, viewed: IssueView): IssueRef {
  return {
    number: n,
    title: `issue #${n}`,
    body: "(перезапуск после сбоя — см. комменты ишью)",
    state: viewed.state,
    updatedAt: "",
  };
}

export let tickCount = 0;
export function bumpTickCount(): number {
  return ++tickCount;
}
