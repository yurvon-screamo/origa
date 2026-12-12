import assert from "node:assert/strict";
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { describe, it } from "node:test";

import { corpusWordFromCdn, resolveCorpusDir } from "./corpus.ts";

describe("resolveCorpusDir", () => {
  it("prefers ORIGA_CDN_CACHE_DIR over every other level", () => {
    assert.equal(
      resolveCorpusDir({
        ORIGA_CDN_CACHE_DIR: "/cache/corpus",
        ORIGA_CDN_DIR: "/dir/corpus",
        HOME: "/home/tester",
      }),
      "/cache/corpus",
    );
  });

  it("falls through an empty ORIGA_CDN_CACHE_DIR to ORIGA_CDN_DIR", () => {
    assert.equal(
      resolveCorpusDir({
        ORIGA_CDN_CACHE_DIR: "",
        ORIGA_CDN_DIR: "/dir/corpus",
        HOME: "/home/tester",
      }),
      "/dir/corpus",
    );
  });

  it("falls through an empty ORIGA_CDN_DIR to HOME/origa-cdn", () => {
    assert.equal(
      resolveCorpusDir({
        ORIGA_CDN_CACHE_DIR: "",
        ORIGA_CDN_DIR: "",
        HOME: "/home/tester",
        USERPROFILE: "/users/tester",
      }),
      join("/home/tester", "origa-cdn"),
    );
  });

  it("falls through an empty HOME to USERPROFILE/origa-cdn", () => {
    assert.equal(
      resolveCorpusDir({ HOME: "", USERPROFILE: "/users/tester" }),
      join("/users/tester", "origa-cdn"),
    );
  });

  it("falls back to relative origa-cdn when no home is set", () => {
    assert.equal(resolveCorpusDir({}), "origa-cdn");
    assert.equal(resolveCorpusDir({ HOME: "", USERPROFILE: "" }), "origa-cdn");
  });
});

function tempCorpus(words: string[]): string {
  const dir = mkdtempSync(join(tmpdir(), "origa-corpus-test-"));
  mkdirSync(join(dir, "well_known_set"), { recursive: true });
  writeFileSync(
    join(dir, "well_known_set", "jlpt_n1.json"),
    JSON.stringify({ words }),
  );
  return dir;
}

describe("corpusWordFromCdn", () => {
  it("returns the middle word from the corpus named by ORIGA_CDN_DIR (CI form)", () => {
    const dir = tempCorpus(["first", "middle", "last"]);
    try {
      assert.equal(corpusWordFromCdn({ ORIGA_CDN_DIR: dir }), "middle");
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("prefers the corpus named by ORIGA_CDN_CACHE_DIR", () => {
    const dir = tempCorpus(["from-cache"]);
    try {
      assert.equal(
        corpusWordFromCdn({
          ORIGA_CDN_CACHE_DIR: dir,
          ORIGA_CDN_DIR: "/nonexistent",
        }),
        "from-cache",
      );
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("throws with the resolved absolute path when the file is missing", () => {
    const dir = mkdtempSync(join(tmpdir(), "origa-corpus-test-"));
    try {
      const expected = resolve(join(dir, "well_known_set", "jlpt_n1.json"));
      assert.throws(
        () => corpusWordFromCdn({ ORIGA_CDN_DIR: dir }),
        (error: unknown) =>
          error instanceof Error && error.message.includes(expected),
      );
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("keeps the empty-words-list error naming the path", () => {
    const dir = tempCorpus([]);
    try {
      const expected = resolve(join(dir, "well_known_set", "jlpt_n1.json"));
      assert.throws(
        () => corpusWordFromCdn({ ORIGA_CDN_DIR: dir }),
        (error: unknown) =>
          error instanceof Error &&
          error.message === `N1 corpus at ${expected} has no words`,
      );
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});
