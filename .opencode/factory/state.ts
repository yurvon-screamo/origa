// Состояние фабрики: чтение с валидацией и атомарная запись.
import { mkdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { isValidTracked, type FactoryState } from "./factory-lib";
import { STATE_DIR, STATE_FILE } from "./config";
import { log } from "./log";

// ——— состояние (валидация + атомарная запись) ———

export function loadState(): FactoryState {
  try {
    const raw: unknown = JSON.parse(readFileSync(STATE_FILE, "utf-8"));
    const issues = (raw as { issues?: unknown }).issues;
    const out: FactoryState = { issues: {} };
    if (issues !== null && typeof issues === "object") {
      for (const [k, v] of Object.entries(issues as Record<string, unknown>)) {
        if (Number.isInteger(Number(k)) && isValidTracked(v)) {
          out.issues[k] = { ...v, attempts: v.attempts ?? 0 };
        } else {
          log(`state: запись #${k} битая — пропущена`);
        }
      }
    }
    return out;
  } catch {
    return { issues: {} };
  }
}

export function saveState(state: FactoryState): void {
  mkdirSync(STATE_DIR, { recursive: true });
  const tmp = `${STATE_FILE}.tmp`;
  writeFileSync(tmp, JSON.stringify(state, null, 2));
  renameSync(tmp, STATE_FILE);
}
