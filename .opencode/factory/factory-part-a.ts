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
import type { GhComment } from "./factory";

export const REPO = "yurvon-screamo/origa";

export const LABEL = "work";

export const ALLOWED_AUTHORS: readonly string[] = ["yurvon-screamo"];

export const ORIGA = join(homedir(), "origa");

export const asComments = (v: unknown): IssueComment[] | null => {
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

export function readdirSafe(p: string): string[] {
  try {
    return readdirSync(p);
  } catch {
    return [];
  }
}
