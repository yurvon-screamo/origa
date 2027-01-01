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
  bumpTickCount,
} from "./factory-part-e";
import {
  sessionLiveness,
  finishIssue,
  tick,
  restartIssue,
} from "./factory-part-g";

export async function main(): Promise<void> {
  if (!acquireLock()) {
    console.error("другой живой инстанс origa-factory держит lock — выходим");
    process.exit(1);
  }
  mkdirSync(dirname(LOG_PATH), { recursive: true });
  rotateLog();
  log(
    `origa-factory: старт (repo=${REPO}, label=${LABEL}, poll=${POLL_SEC}s, model=${MODEL.id})`,
  );
  const state = loadState();
  log(`восстановлено задач: ${Object.keys(state.issues).length}`);
  reconcileOrphans(state);
  while (true) {
    try {
      await tick(state);
    } catch (e) {
      log(`tick: ${e}`);
    }
    const tickN = bumpTickCount();
    if (tickN % 10 === 0) rotateLog(); // ~раз в 10 минут живого демона
    await new Promise((r) => setTimeout(r, POLL_SEC * 1000));
  }
}
