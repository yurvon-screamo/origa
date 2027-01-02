// Один проход демона: новые ишью, закрытые ишью, мостинг комментов в сессии.
import {
  newUserComments,
  untrackedIssues,
  wakeupPrompt,
  type FactoryState,
  type IssueComment,
  type IssueRef,
  type TrackedIssue,
} from "./factory-lib";
import { ALLOWED_AUTHORS } from "./config";
import { log } from "./log";
import { listOpenIssues, viewIssue, type IssueView } from "./github";
import { promptSession, sessionLiveness } from "./opencode_api";
import { saveState } from "./state";
import {
  finishIssue,
  notifyIssue,
  registerFailure,
  startIssue,
} from "./lifecycle";

// ——— цикл ———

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

/** Перезапуск задачи: граница комментов двигается ДО старта (иначе петля
 *  на старых комментах), счётчик попыток передаётся явно и переживает путь. */
async function restartIssue(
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

export function viewedToRef(n: number, viewed: IssueView): IssueRef {
  return {
    number: n,
    title: `issue #${n}`,
    body: "(перезапуск после сбоя — см. комменты ишью)",
    state: viewed.state,
    updatedAt: "",
  };
}
