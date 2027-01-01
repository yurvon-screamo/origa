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
  STATE_FILE,
  SERVICE_REG,
  loadState,
  issueState,
  notifyIssue,
} from "./factory-part-d";
import {
  POLL_SEC,
  MODEL,
  REST_TIMEOUT_MS,
  MAX_ATTEMPTS,
  ISSUE_LIMIT,
  saveState,
  ghJson,
  listOpenIssues,
  viewIssue,
  registerFailure,
  viewedToRef,
  tickCount,
} from "./factory-part-e";

export async function restCall(
  path: string,
  init?: { method?: string; body?: unknown },
): Promise<unknown> {
  const reg = JSON.parse(readFileSync(SERVICE_REG, "utf-8")) as {
    url?: string;
    password?: string;
  };
  const base = (reg.url ?? "").replace("0.0.0.0", "127.0.0.1");
  const auth =
    "Basic " + Buffer.from(`opencode:${reg.password ?? ""}`).toString("base64");
  let res: Response;
  try {
    res = await fetch(`${base}/api${path}`, {
      method: init?.method ?? "GET",
      headers: { authorization: auth, "content-type": "application/json" },
      body: init?.body === undefined ? undefined : JSON.stringify(init.body),
      signal: AbortSignal.timeout(REST_TIMEOUT_MS),
    });
  } catch (e) {
    // транспортная ошибка/таймаут — статус неизвестен
    throw Object.assign(new Error(`transport: ${e}`), { status: 0 });
  }
  const text = await res.text();
  if (!res.ok) {
    throw Object.assign(
      new Error(`HTTP ${res.status}: ${text.slice(0, 120)}`),
      { status: res.status },
    );
  }
  if (text.trim() === "") return {};
  const j: unknown = JSON.parse(text);
  return (j as { data?: unknown }).data ?? j;
}

export async function createSession(
  worktree: string,
  issueNumber: number,
  issueTitle: string,
): Promise<string | null> {
  const raw = await restCall("/session", {
    method: "POST",
    body: {
      title: `#${issueNumber} · ${issueTitle.replace(/[\r\n]+/g, " ").slice(0, 60)}`,
      model: { providerID: MODEL.providerID, id: MODEL.id },
      location: { directory: worktree },
    },
  });
  const id =
    raw !== null && typeof raw === "object"
      ? (raw as { id?: unknown }).id
      : undefined;
  return typeof id === "string" && id.startsWith("ses_") ? id : null;
}

export async function promptSession(
  sessionID: string,
  text: string,
): Promise<boolean> {
  try {
    await restCall(`/session/${sessionID}/prompt`, {
      method: "POST",
      body: { text },
    });
    return true;
  } catch (e) {
    log(`prompt ${sessionID}: ${e}`);
    return false;
  }
}

export async function deleteSession(sessionID: string): Promise<boolean> {
  try {
    await restCall(`/session/${sessionID}`, { method: "DELETE" });
    return true;
  } catch (e) {
    log(`delete session ${sessionID}: ${e}`);
    return false;
  }
}

export async function startIssue(
  issue: IssueRef,
  state: FactoryState,
  attemptsSeed: number,
): Promise<void> {
  const { branch, worktree } = worktreePaths(WORKTREES_ROOT, issue.number);
  mkdirSync(WORKTREES_ROOT, { recursive: true });

  // идемпотентность: хвосты прошлого неудачного старта вычищаем безусловно
  if (existsSync(worktree)) {
    log(`issue #${issue.number}: ворктри уже есть — чищу перед пересозданием`);
    rmSync(worktree, { recursive: true, force: true });
  }
  await shOk(["git", "-C", ORIGA, "worktree", "prune"]);
  await shOk(["git", "-C", ORIGA, "branch", "-D", branch]);

  await sh(["git", "-C", ORIGA, "fetch", "origin", "master"]);
  await sh([
    "git",
    "-C",
    ORIGA,
    "worktree",
    "add",
    "-b",
    branch,
    worktree,
    "origin/master",
  ]);
  // Пуши из ворктри — от GitHub App uwuwu-agent[bot]: локальный credential helper
  // дергает installation token (кэш в /tmp, живёт час)
  await sh([
    "git",
    "-C",
    worktree,
    "config",
    "credential.helper",
    `!f() { echo username=x-access-token; echo password=$(/home/yurvon/.bun/bin/bun /home/yurvon/origa/.opencode/factory/app-token.ts); }; f`,
  ]);

  const sessionID = await createSession(worktree, issue.number, issue.title);
  if (sessionID === null) throw new Error("сессия не создалась");

  const sent = await promptSession(sessionID, kickoffPrompt(issue, REPO));
  if (!sent) {
    await deleteSession(sessionID); // rollback: сессия создана, но не запущена
    throw new Error("kickoff-промпт не ушёл");
  }

  // актуальная граница комментов: не будить агента старыми
  const viewed = await viewIssue(issue.number);
  let lastCommentAt = "";
  let lastCommentId = "";
  if (viewed && viewed.comments.length > 0) {
    const last = viewed.comments.reduce(
      (m, c) => (c.createdAt >= m.createdAt ? c : m),
      viewed.comments[0],
    );
    lastCommentAt = last.createdAt;
    lastCommentId = last.id;
  }

  state.issues[String(issue.number)] = {
    sessionID,
    worktree,
    branch,
    lastCommentAt,
    lastCommentId,
    createdAt: Date.now(),
    attempts: attemptsSeed,
  };
  saveState(state);
  log(
    `issue #${issue.number}: сессия ${sessionID}, пайп запущен (попыток до этого: ${attemptsSeed})`,
  );
}
