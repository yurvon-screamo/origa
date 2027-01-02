// Доступ к ишью через gh CLI: список, просмотр, комментарий от агента.
import type { IssueComment, IssueRef } from "./factory-lib";
import { ISSUE_LIMIT, LABEL, REPO } from "./config";
import { log } from "./log";
import { sh } from "./shell";

async function ghJson<T>(
  args: string[],
  fields: string,
  guard: (v: unknown) => T | null,
): Promise<T | null> {
  try {
    const out = await sh(["gh", ...args, "--json", fields]);
    const parsed: unknown = JSON.parse(out === "" ? "{}" : out);
    return guard(parsed);
  } catch (e) {
    log(`gh ${args.join(" ")}: ${e}`);
    return null;
  }
}

export const asIssues = (v: unknown): IssueRef[] | null =>
  Array.isArray(v)
    ? v.filter(
        (i): i is IssueRef =>
          i !== null &&
          typeof i === "object" &&
          typeof (i as IssueRef).number === "number" &&
          typeof (i as IssueRef).title === "string",
      )
    : null;

interface GhComment {
  id?: unknown;
  author?: unknown;
  body?: unknown;
  createdAt?: unknown;
}

const asComments = (v: unknown): IssueComment[] | null => {
  if (v === null || typeof v !== "object") return null;
  const arr: unknown = (v as { comments?: unknown }).comments;
  if (!Array.isArray(arr)) return null;
  const out: IssueComment[] = [];
  for (const raw of arr as GhComment[]) {
    if (raw === null || typeof raw !== "object") continue;
    if (
      typeof raw.id !== "string" ||
      typeof raw.body !== "string" ||
      typeof raw.createdAt !== "string"
    )
      continue;
    const author =
      raw.author !== null &&
      typeof raw.author === "object" &&
      typeof (raw.author as { login?: unknown }).login === "string"
        ? (raw.author as { login: string }).login
        : "?";
    out.push({ id: raw.id, author, body: raw.body, createdAt: raw.createdAt });
  }
  return out;
};

const issueState = (v: unknown): "open" | "closed" | null => {
  if (v === null || typeof v !== "object") return null;
  const s = (v as { state?: unknown }).state;
  if (typeof s !== "string") return null;
  const norm = s.toLowerCase();
  return norm === "open" || norm === "closed" ? norm : null;
};

export async function listOpenIssues(): Promise<IssueRef[]> {
  return (
    (await ghJson(
      [
        "issue",
        "list",
        "--repo",
        REPO,
        "--label",
        LABEL,
        "--state",
        "open",
        "--limit",
        String(ISSUE_LIMIT),
      ],
      "number,title,body,state,updatedAt",
      asIssues,
    )) ?? []
  );
}

export interface IssueView {
  state: "open" | "closed";
  comments: IssueComment[];
}

export async function viewIssue(n: number): Promise<IssueView | null> {
  const raw = await ghJson(
    ["issue", "view", String(n), "--repo", REPO],
    "state,comments",
    (v): unknown => v,
  );
  if (raw === null) return null;
  const state = issueState(raw);
  const comments = asComments(raw);
  if (state === null || comments === null) return null;
  return { state, comments };
}
