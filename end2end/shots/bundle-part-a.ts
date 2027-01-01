// Part of `bundle.ts`, extracted without behavior change (uwuwu#3493).

export const ASSET_PATTERN = /origa_ui-[^"'\s]+\.(?:js|wasm)/g;

export const CHUNK_BYTES = 64 * 1024;

export const CHUNK_OVERLAP = 512;

export function chunksOf(bytes: Buffer): string[] {
  const chunks: string[] = [];
  for (let offset = 0; offset < bytes.length; offset += CHUNK_BYTES) {
    const end = Math.min(offset + CHUNK_BYTES + CHUNK_OVERLAP, bytes.length);
    chunks.push(bytes.toString("latin1", offset, end));
  }
  return chunks;
}

export async function scanBundle(
  indexHtml: string,
  loadAsset: (asset: string) => Promise<Buffer>,
  isComplete: (chunks: string[]) => boolean = () => false,
): Promise<string[]> {
  const assets = [...indexHtml.matchAll(ASSET_PATTERN)].map(
    (match) => match[0],
  );
  if (assets.length === 0) {
    throw new Error("в index.html бандла нет ассетов origa_ui-*.js/wasm");
  }
  const chunks: string[] = [];

  // JS first: it is small and carries the URLs in some build layouts.
  const ordered = [
    ...assets.filter((asset) => asset.endsWith(".js")),
    ...assets.filter((asset) => asset.endsWith(".wasm")),
  ];
  for (const asset of ordered) {
    chunks.push(...chunksOf(await loadAsset(asset)));
    if (isComplete(chunks)) break;
  }
  if (chunks.length === 0) {
    throw new Error("не удалось прочитать бандл — ассеты пусты");
  }
  return chunks;
}

export function endpointVariants(target: string): string[] {
  let url: URL;
  try {
    url = new URL(target);
  } catch {
    throw new Error(
      `некорректный ожидаемый URL: "${target}" — задайте SHOT_CDN_BASE_URL или E2E_*_PORT`,
    );
  }
  const hosts =
    url.hostname === "localhost" || url.hostname === "127.0.0.1"
      ? ["localhost", "127.0.0.1"]
      : [url.hostname.toLowerCase()];
  const authority = url.port ? `:${url.port}` : "";
  return hosts.flatMap((host) => {
    const origin = `${url.protocol}//${host}${authority}`;
    return [origin, `${origin}/`];
  });
}
