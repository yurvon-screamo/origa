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
import {
  restCall,
  createSession,
  promptSession,
  deleteSession,
  startIssue,
} from "./factory-part-f";
import type { Liveness } from "./factory";

export async function sessionLiveness(sessionID: string): Promise<Liveness> {
  if (sessionID === "") return "dead";
  try {
    await restCall(`/session/${sessionID}`);
    return "alive";
  } catch (e) {
    const status = (e as { status?: number }).status;
    if (status === 404 || status === 400) return "dead";
    return "unknown";
  }
}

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

export async function tick(state: FactoryState): Promise<void> {
  const issues = await listOpenIssues();

  for (const issue of untrackedIssues(issues, state)) {
    try {
      await startIssue(issue, state, 0);
    } catch (e) {
      await registerFailure(issue.number, state, 0, e);
    }
  }

  for (const key of Object.keys(state.issues)) {
    const tracked = state.issues[key];
    const n = Number(key);
    const viewed = await viewIssue(n);
    if (viewed === null) continue;
    if (viewed.state === "closed") {
      try {
        await finishIssue(n, tracked, state);
      } catch (e) {
        log(`issue #${n}: cleanup не удался — ${e}`);
      }
      continue;
    }
    const fresh = newUserComments(
      viewed.comments,
      { at: tracked.lastCommentAt, id: tracked.lastCommentId },
      ALLOWED_AUTHORS,
    );

    if (tracked.sessionID === "") {
      // карантин: ждём явной активности юзера
      if (fresh.length === 0) continue;
      await restartIssue(n, tracked, fresh, issues, viewed, state);
      continue;
    }

    if (fresh.length === 0) {
      // юзер молчит, но сессия могла умереть посреди прогона — заметить (R3):
      // dead без fresh → уведомление и карантин (рестарт по комменту юзера,
      // несохранённая работа ворктри не стирается молча)
      const quiet = await sessionLiveness(tracked.sessionID);
      if (quiet === "dead") {
        log(
          `issue #${n}: сессия умерла (юзер молчит) — карантин + уведомление`,
        );
        tracked.sessionID = "";
        saveState(state);
        await notifyIssue(
          n,
          "🤖 [factory] сессия разработки потеряна. Напиши комментарий — перезапущу задачу (несохранённые изменения ворктри будут перезаписаны с master).",
        );
      }
      continue;
    }

    const liveness = await sessionLiveness(tracked.sessionID);
    if (liveness === "unknown") {
      log(
        `issue #${n}: живость сессии неизвестна (сеть/таймаут) — пропускаю тик`,
      );
      continue; // разрушать живую сессию по неоднозначному сигналу нельзя
    }
    if (liveness === "dead") {
      log(`issue #${n}: сессия умерла — перезапуск задачи`);
      await restartIssue(n, tracked, fresh, issues, viewed, state);
      continue;
    }
    log(`issue #${n}: ${fresh.length} новых коммент(ов) → сессия`);
    if (await promptSession(tracked.sessionID, wakeupPrompt(n, fresh))) {
      const last = fresh[fresh.length - 1];
      tracked.lastCommentAt = last.createdAt;
      tracked.lastCommentId = last.id;
      saveState(state);
    } else {
      log(`issue #${n}: промпт не ушёл — граница комментов не сдвинута`);
    }
  }
}

export async function restartIssue(
  n: number,
  tracked: TrackedIssue,
  fresh: IssueComment[],
  issues: IssueRef[],
  viewed: { state: "open" | "closed"; comments: IssueComment[] },
  state: FactoryState,
): Promise<void> {
  const seed = tracked.attempts;
  const last = fresh[fresh.length - 1];
  tracked.lastCommentAt = last.createdAt;
  tracked.lastCommentId = last.id;
  tracked.sessionID = ""; // карантин до успеха старта
  saveState(state);
  const ref = issues.find((i) => i.number === n) ?? viewedToRef(n, viewed);
  try {
    await startIssue(ref, state, seed);
  } catch (e) {
    await registerFailure(n, state, seed, e);
  }
}
