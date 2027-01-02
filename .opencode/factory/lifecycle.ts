// Жизненный цикл задачи: старт в свежем ворктри, чистка после закрытия ишью,
// учёт неудачного старта.
import { existsSync, mkdirSync, rmSync } from "node:fs";
import {
  GH_AS_AGENT,
  kickoffPrompt,
  worktreePaths,
  type FactoryState,
  type IssueComment,
  type IssueRef,
  type TrackedIssue,
} from "./factory-lib";
import { MAX_ATTEMPTS, ORIGA, REPO, WORKTREES_ROOT } from "./config";
import { log } from "./log";
import { sh, shOk } from "./shell";
import { saveState } from "./state";
import { viewIssue } from "./github";
import { createSession, deleteSession, promptSession } from "./opencode_api";

// ——— жизненный цикл задачи ———

/** Уведомление в ишью от uwuwu-agent[bot] с одним ретраем (F2: потеря коммента недопустима). */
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
    const last = viewed.comments.reduce<IssueComment>(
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

/** Полная чистка; помечает задачу удалённой ТОЛЬКО при подтверждении каждого шага. */
export async function finishIssue(
  n: number,
  tracked: TrackedIssue,
  state: FactoryState,
): Promise<void> {
  // Сессию девелопера НЕ удаляем: закрытые сессии — источник для механизмов
  // памяти (опыт задач живёт в истории). Чистим только ФС: ворктри и ветку.
  log(`issue #${n}: закрыта — чистка (сессия сохранена)`);
  let clean = true;
  if (existsSync(tracked.worktree)) {
    const removed = await shOk([
      "git",
      "-C",
      ORIGA,
      "worktree",
      "remove",
      "--force",
      tracked.worktree,
    ]);
    if (!removed) {
      rmSync(tracked.worktree, { recursive: true, force: true });
      await shOk(["git", "-C", ORIGA, "worktree", "prune"]);
    }
    if (existsSync(tracked.worktree)) {
      clean = false;
      log(`issue #${n}: ворктри не удалился — ретрай чистки на след. тике`);
    }
  }
  await shOk(["git", "-C", ORIGA, "branch", "-D", tracked.branch]);
  if (clean) {
    delete state.issues[String(n)];
    saveState(state);
    log(`issue #${n}: чистка завершена`);
  }
}

/** Учесть неудачную попытку (seed — счётчик ДО попытки, из записи рестарт-пути). */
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
