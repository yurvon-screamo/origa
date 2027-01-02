// Файловый лог фабрики с ротацией по размеру.
import {
  appendFileSync,
  existsSync,
  renameSync,
  rmSync,
  statSync,
} from "node:fs";
import { LOG_PATH } from "./config";

export const log = (m: string): void => {
  try {
    appendFileSync(LOG_PATH, `${new Date().toISOString()} ${m}\n`);
  } catch {}
};

/** Ротация: >5MB → .old (перезапись предыдущего .old). */
export function rotateLog(): void {
  try {
    if (!existsSync(LOG_PATH)) return;
    if (statSync(LOG_PATH).size > 5 * 1024 * 1024) {
      rmSync(`${LOG_PATH}.old`, { force: true });
      renameSync(LOG_PATH, `${LOG_PATH}.old`);
    }
  } catch {}
}
