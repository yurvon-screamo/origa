import assert from "node:assert/strict";
import { test } from "node:test";

import {
  parseInventoryToml,
  serializeInventoryToml,
} from "./inventory-toml.ts";

/** The strict TOML subset parser: anything outside the canonical form is a
 * loud error naming the line, so a hand edit cannot rot silently (#1844). */

const HEADER = `# Documentation inventory — the single source of truth for shot
# scenarios and coverage obligations (uwuwu#1844). Edit by hand inside
# the subset, then regenerate the projection:
#   npm run shots -- gen-inventory

`;
const MINIMAL = `${HEADER}[[scenarios]]
id = "home"
title = "Главный экран"
route = "/home"
locale = "ru-RU"
preset = "fresh"
feature = "home"

[[states]]
id = "page:home"
kind = "page"
route = "/home"
source = "Home"
scenario = "home"
screens = ["home"]
viewports = ["desktop", "mobile"]
status = "covered"
feature = "home"
`;

test("parses the canonical subset and serializes it back byte-for-byte", () => {
  const parsed = parseInventoryToml(MINIMAL);
  assert.equal(parsed.scenarios[0]?.id, "home");
  assert.equal(parsed.states[0]?.published.length, 0);
  assert.equal(serializeInventoryToml(parsed), MINIMAL);
});

test("a duplicate key is an error naming the line", () => {
  const broken = MINIMAL.replace(
    'title = "Главный экран"',
    'title = "Главный экран"\ntitle = "Ещё"',
  );
  assert.throws(
    () => parseInventoryToml(broken),
    /inventory\.toml:9: duplicate key title/,
  );
});

test("an unknown key is an error naming the line", () => {
  const broken = MINIMAL.replace(
    'preset = "fresh"',
    'preset = "fresh"\nunknownKey = "x"',
  );
  assert.throws(
    () => parseInventoryToml(broken),
    /inventory\.toml:12: unknown key unknownKey/,
  );
});

test("an unterminated string is an error naming the line", () => {
  const broken = MINIMAL.replace(
    'title = "Главный экран"',
    'title = "Главный экран',
  );
  assert.throws(
    () => parseInventoryToml(broken),
    /inventory\.toml:8: unterminated string/,
  );
});

test("an unknown section is an error", () => {
  assert.throws(
    () => parseInventoryToml('[[things]]\nid = "x"\n'),
    /inventory\.toml:1: unknown section things/,
  );
});

test("published sub-tables attach to their state", () => {
  const withPublished = `${MINIMAL}
[[states.published]]
frame = "home--home--desktop--ru-RU"
url = "https://cdn.example/home--home--desktop-12345678.png"
uploadedSha256 = "12345678"
uploadedAt = "2026-12-14T00:00:00.000Z"
`;
  const parsed = parseInventoryToml(withPublished);
  assert.equal(
    parsed.states[0]?.published[0]?.frame,
    "home--home--desktop--ru-RU",
  );
  assert.equal(serializeInventoryToml(parsed), withPublished);
});

test("lessonSeed inline table parses with its nested expect", () => {
  const text = MINIMAL.replace(
    'feature = "home"\n\n[[states]]',
    'feature = "home"\nlessonSeed = { seed = 3, expect = { kind = "yesno", withinCards = 10, atCard = 2 }, note = "seed note" }\n\n[[states]]',
  );
  const parsed = parseInventoryToml(text);
  assert.deepEqual(parsed.scenarios[0]?.lessonSeed, {
    seed: 3,
    expect: { kind: "yesno", withinCards: 10, atCard: 2 },
    note: "seed note",
  });
  assert.equal(serializeInventoryToml(parsed), text);
});

test("a seed-only pin parses with its acquaintance order and no expect", () => {
  const text = MINIMAL.replace(
    'feature = "home"\n\n[[states]]',
    'feature = "home"\nlessonSeed = { seed = 5, acquaintance = { grammarCardId = "01JCAHGP8PDPMSG05VZE3S45EN" }, note = "seed only" }\n\n[[states]]',
  );
  const parsed = parseInventoryToml(text);
  assert.deepEqual(parsed.scenarios[0]?.lessonSeed, {
    seed: 5,
    acquaintance: { grammarCardId: "01JCAHGP8PDPMSG05VZE3S45EN" },
    note: "seed only",
  });
  assert.equal(serializeInventoryToml(parsed), text);
});

test("a lessonSeed without expect or acquaintance is refused", () => {
  const text = MINIMAL.replace(
    'feature = "home"\n\n[[states]]',
    'feature = "home"\nlessonSeed = { seed = 5, note = "bare seed" }\n\n[[states]]',
  );
  assert.throws(
    () => parseInventoryToml(text),
    /lessonSeed must carry expect and\/or acquaintance/,
  );
});
