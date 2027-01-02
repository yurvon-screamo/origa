// Ворктри задач: сверка на старте, осиротевшие вычищаются.
import { existsSync, readdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import type { FactoryState } from "./factory-lib";
import { ORIGA, WORKTREES_ROOT } from "./config";
import { log } from "./log";
import { shOk } from "./shell";

/** Сверка на старте: осиротевшие ворктри/ветки без state — вычистить. */
export function reconcileOrphans(state: FactoryState): void {
  const known = new Set(Object.values(state.issues).map((t) => t.worktree));
  if (!existsSync(WORKTREES_ROOT)) return;
  for (const name of readdirSafe(WORKTREES_ROOT)) {
    const full = join(WORKTREES_ROOT, name);
    if (!known.has(full) && /^issue-\d+$/.test(name)) {
      try {
        log(`reconcile: осиротевший ворктри ${full} — удаляю`);
        rmSync(full, { recursive: true, force: true });
        void shOk(["git", "-C", ORIGA, "worktree", "prune"]);
        const m = name.match(/^issue-(\d+)$/);
        if (m) void shOk(["git", "-C", ORIGA, "branch", "-D", `work/${name}`]);
      } catch (e) {
        log(
          `reconcile: ${full} не удался — ${e} (не критично, попробую на след. старте)`,
        );
      }
    }
  }
}

export function readdirSafe(p: string): string[] {
  try {
    return readdirSync(p);
  } catch {
    return [];
  }
}
