// origa-factory — issue-driven фабрика разработки.
// Демон: поллит ишью с label `work` в yurvon-screamo/origa, на каждую поднимает
// сессию девелопера в своём ворктри от свежего master, мостит комменты юзера
// (allowlist-авторы) в сессию, агент сам постит вопросы/отчёты/PR через gh.
// Закрытие ишью — сессия и ворктри умирают. Запуск: systemd --user.
// Точка входа: захват lock, восстановление состояния, цикл тиков.
import { mkdirSync } from "node:fs";
import { dirname } from "node:path";
import { LABEL, LOG_PATH, MODEL, POLL_SEC, REPO } from "./config";
import { log, rotateLog } from "./log";
import { acquireLock } from "./lock";
import { loadState } from "./state";
import { reconcileOrphans } from "./worktrees";
import { tick } from "./tick";

/** Ротация лога раз в столько тиков (~10 минут живого демона). */
const ROTATE_EVERY_TICKS = 10;

async function main(): Promise<void> {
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
  for (let tickNumber = 1; ; tickNumber++) {
    try {
      await tick(state);
    } catch (e) {
      log(`tick: ${e}`);
    }
    if (tickNumber % ROTATE_EVERY_TICKS === 0) rotateLog();
    await new Promise((r) => setTimeout(r, POLL_SEC * 1000));
  }
}

void main();
