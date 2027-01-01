// origa-factory — issue-driven фабрика разработки.
// Демон: поллит ишью с label `work` в yurvon-screamo/origa, на каждую поднимает
// сессию девелопера в своём ворктри от свежего master, мостит комменты юзера
// (allowlist-авторы) в сессию, агент сам постит вопросы/отчёты/PR через gh.
// Закрытие ишью — сессия и ворктри умирают. Запуск: systemd --user.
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
import {
  sessionLiveness,
  finishIssue,
  tick,
  restartIssue,
} from "./factory-part-g";
import { main } from "./factory-part-h";
export type { Liveness }; // used by split siblings (uwuwu#3493)
export type { IssueView }; // used by split siblings (uwuwu#3493)
export type { GhComment }; // used by split siblings (uwuwu#3493)

/** allowlist авторов: комменты остальных аккаунтов мост игнорирует (репо публичное) */

/** Ротация: >5MB → .old (перезапись предыдущего .old). */

// ——— одиночный инстанс: lock-каталог + pid, самоосвобождение по SIGTERM ———

// ——— состояние (валидация + атомарная запись) ———

// ——— процессы (gh/git) с таймаутом ———

/** Команда, которой разрешено падать (например, удаление уже отсутствующего). */

interface GhComment {
  id?: unknown;
  author?: unknown;
  body?: unknown;
  createdAt?: unknown;
}

interface IssueView {
  state: "open" | "closed";
  comments: IssueComment[];
}

// ——— opencode REST (service.json): статусы проверяются, ошибки не молчат ———

type Liveness = "alive" | "dead" | "unknown";

/** 404 = сессии нет; таймаут/сеть/5xx = неизвестно — разрушать нельзя. */

// ——— жизненный цикл задачи ———

/** Сверка на старте: осиротевшие ворктри/ветки без state — вычистить. */

/** Полная чистка; помечает задачу удалённой ТОЛЬКО при подтверждении каждого шага. */

// ——— цикл ———

/** Уведомление в ишью от uwuwu-agent[bot] с одним ретраем (F2: потеря коммента недопустима). */

/** Учесть неудачную попытку (seed — счётчик ДО попытки, из записи рестарт-пути). */

/** Перезапуск задачи: граница комментов двигается ДО старта (иначе петля
 *  на старых комментах), счётчик попыток передаётся явно и переживает путь. */

void main();
