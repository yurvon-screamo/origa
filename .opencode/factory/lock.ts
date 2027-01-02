// Одиночный инстанс: lock-каталог с pid, самоосвобождение по SIGTERM.
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { LOCK_DIR } from "./config";

// ——— одиночный инстанс: lock-каталог + pid, самоосвобождение по SIGTERM ———

export function acquireLock(): boolean {
  try {
    mkdirSync(LOCK_DIR, { recursive: false });
  } catch {
    // каталог есть: жив ли владелец?
    try {
      const pid = Number(readFileSync(join(LOCK_DIR, "pid"), "utf-8").trim());
      if (Number.isInteger(pid)) {
        process.kill(pid, 0); // бросает, если процесс мёртв
        return false; // живой конкурент
      }
    } catch {
      // pid-файла нет или процесс мёртв — захватываем брошенный lock
    }
    try {
      rmSync(LOCK_DIR, { recursive: true, force: true });
      mkdirSync(LOCK_DIR, { recursive: false });
    } catch {
      return false;
    }
  }
  writeFileSync(join(LOCK_DIR, "pid"), String(process.pid));
  const release = (): void => {
    try {
      rmSync(LOCK_DIR, { recursive: true, force: true });
    } catch {}
    process.exit(0);
  };
  process.on("SIGTERM", release);
  process.on("SIGINT", release);
  return true;
}
