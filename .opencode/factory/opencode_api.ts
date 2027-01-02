// REST opencode (service.json): сессии фабрики. Статусы проверяются, ошибки не молчат.
import { readFileSync } from "node:fs";
import { MODEL, REST_TIMEOUT_MS, SERVICE_REG } from "./config";
import { log } from "./log";

// ——— opencode REST (service.json): статусы проверяются, ошибки не молчат ———

async function restCall(
  path: string,
  init?: { method?: string; body?: unknown },
): Promise<unknown> {
  const reg = JSON.parse(readFileSync(SERVICE_REG, "utf-8")) as {
    url?: string;
    password?: string;
  };
  const base = (reg.url ?? "").replace("0.0.0.0", "127.0.0.1");
  const auth =
    "Basic " + Buffer.from(`opencode:${reg.password ?? ""}`).toString("base64");
  let res: Response;
  try {
    res = await fetch(`${base}/api${path}`, {
      method: init?.method ?? "GET",
      headers: { authorization: auth, "content-type": "application/json" },
      body: init?.body === undefined ? undefined : JSON.stringify(init.body),
      signal: AbortSignal.timeout(REST_TIMEOUT_MS),
    });
  } catch (e) {
    // транспортная ошибка/таймаут — статус неизвестен
    throw Object.assign(new Error(`transport: ${e}`), { status: 0 });
  }
  const text = await res.text();
  if (!res.ok) {
    throw Object.assign(
      new Error(`HTTP ${res.status}: ${text.slice(0, 120)}`),
      { status: res.status },
    );
  }
  if (text.trim() === "") return {};
  const j: unknown = JSON.parse(text);
  return (j as { data?: unknown }).data ?? j;
}

export async function createSession(
  worktree: string,
  issueNumber: number,
  issueTitle: string,
): Promise<string | null> {
  const raw = await restCall("/session", {
    method: "POST",
    body: {
      title: `#${issueNumber} · ${issueTitle.replace(/[\r\n]+/g, " ").slice(0, 60)}`,
      model: { providerID: MODEL.providerID, id: MODEL.id },
      location: { directory: worktree },
    },
  });
  const id =
    raw !== null && typeof raw === "object"
      ? (raw as { id?: unknown }).id
      : undefined;
  return typeof id === "string" && id.startsWith("ses_") ? id : null;
}

export async function promptSession(
  sessionID: string,
  text: string,
): Promise<boolean> {
  try {
    await restCall(`/session/${sessionID}/prompt`, {
      method: "POST",
      body: { text },
    });
    return true;
  } catch (e) {
    log(`prompt ${sessionID}: ${e}`);
    return false;
  }
}

export type Liveness = "alive" | "dead" | "unknown";

/** 404 = сессии нет; таймаут/сеть/5xx = неизвестно — разрушать нельзя. */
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

export async function deleteSession(sessionID: string): Promise<boolean> {
  try {
    await restCall(`/session/${sessionID}`, { method: "DELETE" });
    return true;
  } catch (e) {
    log(`delete session ${sessionID}: ${e}`);
    return false;
  }
}
