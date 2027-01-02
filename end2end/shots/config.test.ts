import assert from "node:assert/strict";
import { existsSync, mkdtempSync, mkdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

import {
  APP_SERVER_TIMEOUT,
  DEFAULT_PROD_CDN_URL,
  LOCAL_CDN_PORT,
  TRAILBASE_PORT,
  checkoutSlug,
  defaultCdnCacheDir,
  defaultRunDir,
  derivedE2ePorts,
  derivedPortTrioNote,
  expectedCdnBaseUrl,
  formatE2ePortEnv,
  parseTimeout,
  ensureCorpusFontsLink,
  resolveCdnSource,
  resolveE2ePorts,
} from "./config.ts";

test("ensureCorpusFontsLink links dist fonts into a fontless corpus", () => {
  // uwuwu#3589 root fix: a fresh corpus has no fonts/; the staged dist
  // fonts are linked in instead of 404ing every @font-face at capture.
  const root = mkdtempSync(join(tmpdir(), "shots-font-link-"));
  try {
    const corpus = join(root, "corpus");
    const distFonts = join(root, "dist-public-fonts");
    mkdirSync(corpus);
    mkdirSync(distFonts);
    assert.equal(ensureCorpusFontsLink(corpus, distFonts), true);
    assert.ok(existsSync(join(corpus, "fonts")));
    // Second call is a no-op: the link target now exists.
    assert.equal(ensureCorpusFontsLink(corpus, distFonts), false);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("ensureCorpusFontsLink leaves a corpus with real fonts untouched", () => {
  const root = mkdtempSync(join(tmpdir(), "shots-font-link-keep-"));
  try {
    const corpus = join(root, "corpus");
    const distFonts = join(root, "dist-public-fonts");
    mkdirSync(join(corpus, "fonts"), { recursive: true });
    mkdirSync(distFonts);
    assert.equal(ensureCorpusFontsLink(corpus, distFonts), false);
    assert.equal(ensureCorpusFontsLink(null, distFonts), false);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("parseTimeout accepts positive milliseconds as number and string", () => {
  assert.equal(parseTimeout("E2E_APP_SERVER_TIMEOUT", 1500), 1500);
  assert.equal(parseTimeout("E2E_APP_SERVER_TIMEOUT", "3600000"), 3600000);
});

test("parseTimeout rejects zero, negative, non-finite and garbage", () => {
  const rejected: Array<string | number> = [
    0,
    -1,
    "0",
    "-5",
    Number.NaN,
    Infinity,
    "abc",
    "",
  ];
  for (const raw of rejected) {
    assert.throws(
      () => parseTimeout("E2E_APP_SERVER_TIMEOUT", raw),
      /должно быть положительным числом миллисекунд/,
      `raw: ${String(raw)}`,
    );
  }
});

test("APP_SERVER_TIMEOUT resolves the shared startup default without an override", () => {
  // The unit run has no E2E_APP_SERVER_TIMEOUT in its environment, so the
  // constant must carry the hour ceiling shared by both playwright configs.
  assert.equal(APP_SERVER_TIMEOUT, 3_600_000);
});

test("two different checkouts get different default port trios", () => {
  // The slot is a hash of the checkout path; search a pair that lands in
  // different slots instead of pinning one hash value.
  const first = resolveE2ePorts({}, "/repo/checkout-0");
  let second = first;
  for (let index = 1; index < 500; index++) {
    second = resolveE2ePorts({}, `/repo/checkout-${index}`);
    if (second.trailbase !== first.trailbase) break;
  }
  assert.notEqual(first.trailbase, second.trailbase);
  assert.notEqual(first.app, second.app);
  assert.notEqual(first.cdn, second.cdn);
});

test("explicit E2E_*_PORT values win over the derived defaults", () => {
  const ports = resolveE2ePorts(
    {
      E2E_TRAILBASE_PORT: "14000",
      E2E_CDN_PORT: "18080",
      E2E_APP_PORT: "11420",
    },
    "/repo/checkout-0",
  );

  assert.deepEqual(ports, {
    trailbase: 14000,
    cdn: 18080,
    app: 11420,
  });
});

test("the derived trio is the non-CI branch of resolveE2ePorts", () => {
  const root = "/repo/checkout-0";

  assert.deepEqual(derivedE2ePorts(root), resolveE2ePorts({}, root));
  // The derived trio is the path-hash ports even where CI resolves
  // canonical ones: it is what the mismatch message prints as the
  // rebuild recipe (origa#2808).
  assert.notDeepEqual(
    derivedE2ePorts(root),
    resolveE2ePorts({ CI: "true" }, root),
  );
});

test("the derived trio note is signed with a trio and empty without one", () => {
  assert.equal(derivedPortTrioNote(undefined), "");
  assert.equal(
    derivedPortTrioNote({ trailbase: 5065, cdn: 9145, app: 2485 }),
    " derived-тройка этого чекаута: E2E_APP_PORT=2485 E2E_TRAILBASE_PORT=5065 E2E_CDN_PORT=9145",
  );
});

test("the env trio formats app, TrailBase and CDN in declaration order", () => {
  assert.equal(
    formatE2ePortEnv({ trailbase: 5065, cdn: 9145, app: 2485 }),
    "E2E_APP_PORT=2485 E2E_TRAILBASE_PORT=5065 E2E_CDN_PORT=9145",
  );
});

test("CI keeps the canonical ports baked into its jobs", () => {
  assert.deepEqual(resolveE2ePorts({ CI: "true" }, "/repo/checkout-0"), {
    trailbase: 4000,
    cdn: 8080,
    app: 1420,
  });
});

test("equal service ports are a loud error, not a silent fallback", () => {
  assert.throws(
    () =>
      resolveE2ePorts(
        {
          E2E_TRAILBASE_PORT: "14000",
          E2E_CDN_PORT: "14000",
          E2E_APP_PORT: "11420",
        },
        "/repo/checkout-0",
      ),
    /порты сервисов коллидируют/,
  );
});

test("two different checkouts get different slugs and run directories", () => {
  // The slug carries the full path hash; search a pair that lands in
  // different slugs instead of pinning one hash value (uwuwu#2728).
  const firstRoot = "/repo/checkout-0";
  let secondRoot = firstRoot;
  for (let index = 1; index < 500; index++) {
    secondRoot = `/repo/checkout-${index}`;
    if (checkoutSlug(secondRoot) !== checkoutSlug(firstRoot)) break;
  }
  assert.notEqual(checkoutSlug(secondRoot), checkoutSlug(firstRoot));
  assert.notEqual(
    defaultRunDir("store-refresh-2728", secondRoot),
    defaultRunDir("store-refresh-2728", firstRoot),
  );
});

test("checkout slug is stable and its charset is a safe directory name", () => {
  const slug = checkoutSlug("/repo/checkout-0");
  assert.equal(slug, checkoutSlug("/repo/checkout-0"));
  assert.match(slug, /^[A-Za-z0-9._-]+$/);
  assert.match(slug, /^checkout-0-[0-9a-f]{8}$/);
  assert.equal(
    defaultRunDir("label-x", "/repo/checkout-0"),
    join("/tmp/opencode/shots", slug, "label-x"),
  );
});

test("TRAILBASE_PORT is the resolved constant of this checkout", () => {
  assert.equal(TRAILBASE_PORT, resolveE2ePorts().trailbase);
});

// resolveCdnSource: an empty env string counts as unset at every level
// (canon origa/src/corpus.rs, ADR-024; uwuwu#2469). A non-empty missing
// candidate still stops the chain — existence is checked after selection.
function liveTempDir(): string {
  return mkdtempSync(join(tmpdir(), "origa-cdn-source-test-"));
}

test("resolveCdnSource falls through an empty ORIGA_CDN_CACHE_DIR to a live ORIGA_CDN_DIR", () => {
  const dir = liveTempDir();
  try {
    const source = resolveCdnSource({
      ORIGA_CDN_CACHE_DIR: "",
      ORIGA_CDN_DIR: dir,
    });
    assert.equal(source.serveLocally, true);
    assert.equal(source.cacheDir, dir);
    assert.equal(source.baseUrl, `http://localhost:${LOCAL_CDN_PORT}`);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("resolveCdnSource with both env vars empty never picks the empty string", () => {
  const source = resolveCdnSource({
    ORIGA_CDN_CACHE_DIR: "",
    ORIGA_CDN_DIR: "",
  });
  // The home-corpus outcome is machine-dependent; pin only the invariant:
  // the empty string is never the candidate.
  if (source.serveLocally) {
    assert.equal(source.cacheDir, defaultCdnCacheDir);
    assert.ok(source.cacheDir !== "");
  } else {
    assert.equal(source.cacheDir, null);
    assert.equal(source.baseUrl, DEFAULT_PROD_CDN_URL);
  }
});

test("resolveCdnSource prefers a live ORIGA_CDN_CACHE_DIR", () => {
  const cacheDir = liveTempDir();
  const dir = liveTempDir();
  try {
    const source = resolveCdnSource({
      ORIGA_CDN_CACHE_DIR: cacheDir,
      ORIGA_CDN_DIR: dir,
    });
    assert.equal(source.serveLocally, true);
    assert.equal(source.cacheDir, cacheDir);
  } finally {
    rmSync(cacheDir, { recursive: true, force: true });
    rmSync(dir, { recursive: true, force: true });
  }
});

test("resolveCdnSource keeps a non-empty missing ORIGA_CDN_CACHE_DIR from falling back", () => {
  const dir = liveTempDir();
  try {
    const source = resolveCdnSource({
      ORIGA_CDN_CACHE_DIR: join(dir, "missing-cache"),
      ORIGA_CDN_DIR: dir,
    });
    assert.equal(source.serveLocally, false);
    assert.equal(source.cacheDir, null);
    assert.equal(source.baseUrl, DEFAULT_PROD_CDN_URL);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

// SHOT_CDN_BASE_URL (uwuwu#2538): an empty string counts as unset in both
// readers — resolveCdnSource used `??` (empty is not nullish, so it handed
// the empty string to the webServer env) while expectedCdnBaseUrl used
// `||` (prod default). Both must now agree.
test("empty SHOT_CDN_BASE_URL counts as unset in resolveCdnSource and expectedCdnBaseUrl", () => {
  const dir = liveTempDir();
  try {
    const env = {
      ORIGA_CDN_CACHE_DIR: join(dir, "missing-cache"),
      SHOT_CDN_BASE_URL: "",
    };
    const source = resolveCdnSource(env);
    assert.equal(source.serveLocally, false);
    assert.equal(source.cacheDir, null);
    assert.equal(source.baseUrl, DEFAULT_PROD_CDN_URL);
    assert.equal(expectedCdnBaseUrl(env), DEFAULT_PROD_CDN_URL);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("non-empty SHOT_CDN_BASE_URL override wins in both readers", () => {
  const dir = liveTempDir();
  try {
    const env = {
      ORIGA_CDN_CACHE_DIR: join(dir, "missing-cache"),
      SHOT_CDN_BASE_URL: "http://cdn.example.test",
    };
    assert.equal(resolveCdnSource(env).baseUrl, "http://cdn.example.test");
    assert.equal(expectedCdnBaseUrl(env), "http://cdn.example.test");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("empty SHOT_CDN_BASE_URL does not disturb the live local corpus branch", () => {
  const dir = liveTempDir();
  try {
    const env = { ORIGA_CDN_CACHE_DIR: dir, SHOT_CDN_BASE_URL: "" };
    const source = resolveCdnSource(env);
    assert.equal(source.serveLocally, true);
    assert.equal(source.cacheDir, dir);
    assert.equal(source.baseUrl, `http://localhost:${LOCAL_CDN_PORT}`);
    assert.equal(expectedCdnBaseUrl(env), `http://localhost:${LOCAL_CDN_PORT}`);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("resolveCdnSource falls through an empty cache dir to a missing ORIGA_CDN_DIR and stops there", () => {
  const dir = liveTempDir();
  try {
    const source = resolveCdnSource({
      ORIGA_CDN_CACHE_DIR: "",
      ORIGA_CDN_DIR: join(dir, "missing-dir"),
    });
    assert.equal(source.serveLocally, false);
    assert.equal(source.cacheDir, null);
    assert.equal(source.baseUrl, DEFAULT_PROD_CDN_URL);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
