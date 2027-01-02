// Настройки фабрики: репо, пути на диске, модель и лимиты. Только данные.
import { join } from "node:path";
import { homedir } from "node:os";

export const REPO = "yurvon-screamo/origa";
export const LABEL = "work";
/** allowlist авторов: комменты остальных аккаунтов мост игнорирует (репо публичное) */
export const ALLOWED_AUTHORS: readonly string[] = ["yurvon-screamo"];
export const ORIGA = join(homedir(), "origa");
export const WORKTREES_ROOT = join(
  homedir(),
  ".local/share/origa-factory/worktrees",
);
export const STATE_DIR = join(homedir(), ".local/state/origa-factory");
export const STATE_FILE = join(STATE_DIR, "state.json");
export const LOCK_DIR = join(homedir(), ".local/state/origa-factory/lock");
export const LOG_PATH = join(
  homedir(),
  ".local/share/opencode/log/origa-factory.log",
);
export const SERVICE_REG = join(
  homedir(),
  ".local/state/opencode/service.json",
);
export const POLL_SEC = 60;
export const MODEL = {
  providerID: "zai-coding-plan",
  id: "glm-5.3-flash",
} as const;
export const SPAWN_TIMEOUT_MS = 60_000;
export const REST_TIMEOUT_MS = 15_000;
export const MAX_ATTEMPTS = 3;
export const ISSUE_LIMIT = 300;
