import { readdir, readFile } from "node:fs/promises";
import { join } from "node:path";

export const NON_VISUAL_SUFFIX = ["_test.rs", "_tests.rs", ".md", ".sh", ".c"];
export const JUNK_DIRS = new Set(["dist", "target", "node_modules", ".git"]);

export function posix(path: string): string {
  return path.split("\\").join("/");
}

export function isTestClass(rel: string): boolean {
  const segments = rel.split("/");
  return (
    segments.includes("tests") ||
    NON_VISUAL_SUFFIX.slice(0, 2).some((suffix) => rel.endsWith(suffix))
  );
}

/** Every file under a directory, as posix paths relative to the root. */
export async function walk(root: string, relDir: string): Promise<string[]> {
  const found: string[] = [];
  const stack = [relDir];
  while (stack.length > 0) {
    const rel = stack.pop()!;
    let entries;
    try {
      entries = await readdir(join(root, rel), { withFileTypes: true });
    } catch {
      continue;
    }
    for (const entry of entries) {
      const child = `${rel}/${entry.name}`;
      if (entry.isDirectory()) {
        if (!JUNK_DIRS.has(entry.name)) stack.push(child);
      } else if (entry.isFile()) {
        found.push(child);
      }
    }
  }
  return found.sort();
}

export async function readText(
  root: string,
  rel: string,
): Promise<string | null> {
  try {
    return await readFile(join(root, rel), "utf-8");
  } catch {
    return null;
  }
}
