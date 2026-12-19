import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";

import {
  foreignManifestReason,
  pixelDigest,
  readProof,
  readPngSize,
  repoImageName,
  sha256Hex,
  shotFileName,
  shotKey,
  stampProof,
  stripProof,
  type ShotManifest,
} from "./manifest.ts";
import { minimalPng } from "./test-png.ts";

/** Minimal PNG header: signature + IHDR with the given dimensions. */
function pngHeader(width: number, height: number): Buffer {
  const buffer = Buffer.alloc(24);
  buffer.writeUInt32BE(width, 16);
  buffer.writeUInt32BE(height, 20);
  return buffer;
}

test("sha256 of the same bytes is the same hash", () => {
  const first = sha256Hex(Buffer.from("origa"));
  const second = sha256Hex(Buffer.from("origa"));

  assert.equal(first, second);
  assert.equal(first.length, 64);
});

test("sha256 of different bytes differs", () => {
  assert.notEqual(
    sha256Hex(Buffer.from("origa")),
    sha256Hex(Buffer.from("origb")),
  );
});

test("the proof stamp is excluded from the pixel digest", () => {
  const png = minimalPng(2, 2);
  const stamped = stampProof(png, {
    schema: 1,
    commit: "a".repeat(40),
    screen: "home",
  });
  assert.equal(pixelDigest(stamped), pixelDigest(png));
  assert.notEqual(sha256Hex(stamped), sha256Hex(png));
  assert.deepEqual(stripProof(stamped), png);
});

test("the cross-language pixel digest fixture agrees", async () => {
  const fixture = JSON.parse(
    await readFile(
      new URL("./fixtures/pixel-digest.json", import.meta.url),
      "utf-8",
    ),
  ) as { pngBase64: string; pixelDigest: string };
  assert.equal(
    pixelDigest(Buffer.from(fixture.pngBase64, "base64")),
    fixture.pixelDigest,
  );
});

test("png dimensions are read from the header", () => {
  const size = readPngSize(pngHeader(1280, 800));

  assert.equal(size.width, 1280);
  assert.equal(size.height, 800);
});

test("capture file name carries the scenario, the screen, the viewport and the locale", () => {
  assert.equal(
    shotFileName("home", "home", "desktop", "ru-RU"),
    "home--home--desktop--ru-RU.png",
  );
});

test("the repository image name is stable across captures", () => {
  assert.equal(
    repoImageName({
      scenario: "home",
      screen: "home",
      viewport: "mobile",
      locale: "ru-RU",
    }),
    "home--home--mobile--ru-RU.png",
  );
});

test("the locales of one screen do not share a file", () => {
  assert.notEqual(
    shotFileName("home", "home", "desktop", "ru-RU"),
    shotFileName("home", "home", "desktop", "en-US"),
  );
});

test("registry key separates the locales of one screen", () => {
  const ru = shotKey({
    scenario: "home",
    screen: "home",
    viewport: "desktop",
    locale: "ru-RU",
  });
  const en = shotKey({
    scenario: "home",
    screen: "home",
    viewport: "desktop",
    locale: "en-US",
  });

  assert.notEqual(ru, en);
});

test("a proof survives a stamp and read round trip", () => {
  const proof = { schema: 1 as const, commit: "abc123", screen: "home" };
  const stamped = stampProof(minimalPng(), proof);

  assert.deepEqual(readProof(stamped), proof);
  assert.equal(readProof(minimalPng()), null);
});

test("a damaged proof chunk fails loudly", () => {
  const stamped = stampProof(minimalPng(), {
    schema: 1,
    commit: "abc123",
    screen: "home",
  });
  const damaged = Buffer.from(stamped);
  damaged[damaged.length - 20] ^= 0xff;

  assert.throws(() => readProof(damaged), /corrupt PNG chunk/);
});

test("a proof with an unknown schema is rejected", () => {
  const png = stampProof(minimalPng(), {
    schema: 99 as 1,
    commit: "abc123",
    screen: "home",
  });
  assert.throws(() => readProof(png), /invalid proof payload/);
});

test("a manifest with a foreign label is refused before capture (uwuwu#2728)", () => {
  const head = "a".repeat(40);
  const manifest = {
    version: 1,
    label: "store-refresh",
    entries: [{ commit: head }],
  } as unknown as ShotManifest;
  assert.match(
    foreignManifestReason(manifest, "store-refresh-2728", head) ?? "",
    /метка манифеста "store-refresh"/,
  );
});

test("a manifest at a foreign commit is refused before capture (uwuwu#2728)", () => {
  const head = "a".repeat(40);
  const manifest = {
    version: 1,
    label: "store-refresh-2728",
    entries: [{ commit: "b".repeat(40) }],
  } as unknown as ShotManifest;
  assert.match(
    foreignManifestReason(manifest, "store-refresh-2728", head) ?? "",
    /коммит записей bbbb/,
  );
});

test("the same label at the same HEAD is a legitimate sequential re-run (uwuwu#2728)", () => {
  const head = "a".repeat(40);
  const manifest = {
    version: 1,
    label: "store-refresh-2728",
    entries: [{ commit: head }, { commit: head }],
  } as unknown as ShotManifest;
  assert.equal(
    foreignManifestReason(manifest, "store-refresh-2728", head),
    null,
  );
});

test("a manifest without an entries array is refused by shape, not by crash (uwuwu#2728)", () => {
  const head = "a".repeat(40);
  const manifest = {
    version: 1,
    label: "store-refresh-2728",
  } as unknown as ShotManifest;
  assert.match(
    foreignManifestReason(manifest, "store-refresh-2728", head) ?? "",
    /без массива entries/,
  );
});

test("the same pixels with a different commit have a different hash", () => {
  const png = minimalPng();
  const first = stampProof(png, { schema: 1, commit: "aaa", screen: "home" });
  const second = stampProof(png, { schema: 1, commit: "bbb", screen: "home" });

  assert.notEqual(sha256Hex(first), sha256Hex(second));
});
