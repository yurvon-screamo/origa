/**
 * CDN publication of captured frames: content-addressed keys (a changed
 * capture gets a new URL an edge cache cannot serve stale) and the
 * markdown block for a pull request body.
 */
import type { UploadInfo } from "../shots/frames.ts";
import type { ShotEntry } from "../shots/manifest.ts";

import { run } from "./shots-env.ts";

const CDN_HOST = "https://s3.origa.jp";
const CDN_BUCKET = "origa";
const CDN_ENDPOINT = "https://t3.storage.dev";
const CDN_PROFILE = "origa-t3";

/**
 * Publishes a capture under a content-addressed key.
 *
 * The key carries the hash of the file: the same content keeps the same
 * URL, a changed capture gets a new one — an edge cache can never serve
 * a picture of an earlier build.
 */
export async function uploadEntry(
  entry: ShotEntry,
  label: string,
): Promise<UploadInfo> {
  const key = `pr-screenshots/${label}/${entry.scenario}--${entry.screen}--${entry.viewport}-${entry.sha256.slice(0, 8)}.png`;
  await run(
    "aws",
    [
      "s3",
      "cp",
      entry.file,
      `s3://${CDN_BUCKET}/${key}`,
      "--profile",
      CDN_PROFILE,
      "--endpoint-url",
      CDN_ENDPOINT,
      "--cache-control",
      "public,max-age=31536000,immutable",
      "--content-type",
      "image/png",
    ],
    { timeout: 120_000 },
  );
  return {
    url: `${CDN_HOST}/${key}`,
    sha256: entry.sha256,
    uploadedAt: new Date().toISOString(),
  };
}

/** The markdown block for a pull request body. */
export function renderMarkdown(
  entries: ShotEntry[],
  uploads: Map<string, UploadInfo>,
): string {
  return entries
    .map((entry) => {
      const label = `${entry.scenario}/${entry.screen} (${entry.viewport})`;
      const target = uploads.get(entry.file)?.url ?? entry.file;
      return `![${label}](${target})`;
    })
    .join("\n");
}
