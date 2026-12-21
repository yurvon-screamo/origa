import assert from "node:assert/strict";
import { access, readFile } from "node:fs/promises";
import { join } from "node:path";
import { test } from "node:test";

import { repoRoot } from "./config.ts";
import {
  applyReferencesBlock,
  BLOCK_HEADING,
  etalonPngs,
  generateDesignReferences,
  parseDesignReferences,
  parseEtalonManifest,
  readContourFrames,
  referenceTableProblems,
  referencedPngs,
  REFERENCES_END,
  REFERENCES_START,
  renderReferencesBlock,
  type DesignReferences,
  type EtalonManifest,
  type FrameName,
  type StateReferences,
} from "./design-references.ts";
import { documentationDir } from "./frames.ts";
import { states as inventoryStates } from "./inventory.generated.ts";

/**
 * Design references: the state ↔ etalon table, its block generator and the
 * contract of the committed pseudodocumentation. Hermetic — the live
 * manifest/inventory/README checks only read the working tree.
 */

const MANIFEST: EtalonManifest = {
  screens: {
    "screens/home/Home.html": {
      png: "screens/home/Home.png",
      title: "Главная",
      width: 1280,
      height: 1024,
    },
    "screens/home/HomeMobile.html": {
      png: "screens/home/HomeMobile.png",
      title: "Главная (Mobile)",
      width: 390,
      height: 884,
    },
    "screens/login/Login.png": {
      png: "screens/login/Login.png",
      title: "Вход",
      width: 1280,
      height: 1024,
    },
  },
};

const STATES = [
  {
    id: "page:home",
    kind: "page",
    route: "/home",
    source: "Home",
    scenario: "home",
    screens: ["home"],
    viewports: ["desktop", "mobile"],
    status: "covered",
    feature: "home",
    published: [],
  },
  {
    id: "variation:home-due-counter",
    kind: "variation",
    route: "/home",
    source: "Home",
    scenario: "home-due",
    screens: ["due-counter", "due-day-one"],
    viewports: ["desktop", "mobile"],
    status: "covered",
    feature: "home",
    published: [],
  },
  {
    id: "surface:lists-empty",
    kind: "surface",
    route: "/words",
    source: "Words",
    scenario: null,
    screens: [],
    viewports: ["desktop", "mobile"],
    status: "covered",
    feature: "home",
    published: [],
  },
  {
    id: "excluded:loading-overlay",
    kind: "surface",
    route: null,
    source: "App",
    scenario: null,
    screens: [],
    viewports: ["desktop", "mobile"],
    status: "excluded",
    feature: "home",
    published: [],
  },
] as const;

const VALID_TABLE = `# header
[[state]]
id = "page:home"
references = ["screens/home/Home.png", "screens/home/HomeMobile.png"]

[[state]]
id = "variation:home-due-counter"
references = ["screens/home/Home.png", "screens/home/HomeMobile.png"]

[[state]]
id = "surface:lists-empty"
reason = "в дизайне пустое состояние списка не нарисовано"

[[state]]
id = "excluded:loading-overlay"
reason = "исключено"

[[design_only]]
png = "screens/login/Login.png"
reason = "вход не входит в contour"
`;

test("parses the table subset and yields one references-or-reason row per state", () => {
  const table = parseDesignReferences(VALID_TABLE);
  assert.equal(table.states.length, 4);
  assert.deepEqual(table.states[0]?.references, [
    "screens/home/Home.png",
    "screens/home/HomeMobile.png",
  ]);
  assert.equal(
    table.states[2]?.reason,
    "в дизайне пустое состояние списка не нарисовано",
  );
  assert.equal(table.states[3]?.reason, "исключено");
  assert.equal(table.designOnly.length, 1);
  assert.deepEqual(referenceTableProblems(table, STATES, MANIFEST), []);
});

test("a state row with both references and reason is refused", () => {
  const table = `${VALID_TABLE}
[[state]]
id = "page:login"
references = ["screens/home/Home.png"]
reason = "и то и другое"
`;
  assert.throws(
    () => parseDesignReferences(table),
    /page:login: exactly one of references or reason/,
  );
});

test("an unknown key and a duplicate key fail loudly on the line", () => {
  assert.throws(
    () =>
      parseDesignReferences(
        VALID_TABLE.replace(
          'reason = "исключено"',
          'reason = "исключено"\nwhy = "unknown"',
        ),
      ),
    /unknown key why/,
  );
  assert.throws(
    () =>
      parseDesignReferences(
        VALID_TABLE.replace(
          'id = "page:home"',
          'id = "page:home"\nid = "page:home"',
        ),
      ),
    /duplicate key id/,
  );
});

test("the contract catches a missing row, a foreign reference and an orphan etalon", () => {
  const missing = parseDesignReferences(
    VALID_TABLE.replace(
      '[[state]]\nid = "variation:home-due-counter"\nreferences = ["screens/home/Home.png", "screens/home/HomeMobile.png"]\n\n',
      "",
    ),
  );
  const problems = referenceTableProblems(missing, STATES, MANIFEST);
  assert.ok(
    problems.some((p) => p.includes("variation:home-due-counter: no row")),
  );

  const foreign = parseDesignReferences(
    VALID_TABLE.replace("screens/login/Login.png", "screens/nope/Nope.png"),
  );
  const foreignProblems = referenceTableProblems(foreign, STATES, MANIFEST);
  assert.ok(foreignProblems.some((p) => p.includes("not a manifest etalon")));

  const orphan = parseDesignReferences(
    VALID_TABLE.replace(
      '[[design_only]]\npng = "screens/login/Login.png"\nreason = "вход не входит в contour"\n',
      "",
    ),
  );
  const orphanProblems = referenceTableProblems(orphan, STATES, MANIFEST);
  assert.ok(
    orphanProblems.some((p) =>
      p.includes("referenced by no state and missing from design_only"),
    ),
  );
});

test("a design_only row that is also referenced is refused", () => {
  const table = parseDesignReferences(
    VALID_TABLE.replace("screens/login/Login.png", "screens/home/Home.png"),
  );
  const problems = referenceTableProblems(table, STATES, MANIFEST);
  assert.ok(problems.some((p) => p.includes("design_only but referenced")));
});

function frames(): FrameName[] {
  return [
    {
      folder: "home",
      scenario: "home",
      screen: "home",
      viewport: "desktop",
      locale: "ru-RU",
      file: "home--home--desktop--ru-RU.png",
    },
    {
      folder: "home",
      scenario: "home",
      screen: "home",
      viewport: "mobile",
      locale: "ru-RU",
      file: "home--home--mobile--ru-RU.png",
    },
    {
      folder: "capture",
      scenario: "home-due",
      screen: "due-counter",
      viewport: "desktop",
      locale: "ru-RU",
      file: "home-due--due-counter--desktop--ru-RU.png",
    },
    {
      folder: "capture",
      scenario: "home-due",
      screen: "due-day-one",
      viewport: "desktop",
      locale: "ru-RU",
      file: "home-due--due-day-one--desktop--ru-RU.png",
    },
  ];
}

function render(table: DesignReferences): string {
  return renderReferencesBlock({
    feature: "home",
    states: STATES as never,
    descriptors: { home: { title: "Главный экран", locale: "ru-RU" } },
    scenarioFeatures: { home: "home", "home-due": "capture" },
    table,
    manifest: MANIFEST,
    frames: frames(),
  });
}

test("the block pairs every state/screen/viewport fact with the right etalon and names missing plans", () => {
  const block = render(parseDesignReferences(VALID_TABLE));
  assert.match(block, new RegExp(`^${BLOCK_HEADING}$`, "m"));
  assert.match(
    block,
    /\| `page-home` Главный экран \| home \| desktop \| !\[факт\]\(screenshots\/home--home--desktop--ru-RU\.png\) \| !\[план\]\(\.\.\/\.\.\/\.\.\/\.\.\/design\/screens\/home\/Home\.png\) \|/,
  );
  assert.match(
    block,
    /\| `page-home` Главный экран \| home \| mobile \| .*HomeMobile\.png.* \|/,
  );
  // A scenario folder different from the state's feature folder links across.
  assert.match(
    block,
    /\[факт\]\(\.\.\/capture\/screenshots\/home-due--due-counter--desktop--ru-RU\.png\)/,
  );
  // A state without a covered frame keeps the plan and prints the dash fact.
  assert.match(
    block,
    /\| `variation-home-due-counter` \| due-counter \| mobile \| — \| /,
  );
  // A covered state without an etalon is listed with its reason, not in the table.
  assert.match(block, /Без плана в дизайне:/);
  assert.match(
    block,
    /`surface-lists-empty` — в дизайне пустое состояние списка не нарисовано/,
  );
  assert.doesNotMatch(block, /excluded-loading-overlay/);
});

test("the block goes in before the action section and is idempotent", () => {
  const readme = `# Главный экран

## Что видит пользователь

- факт

## Что может сделать пользователь

- открыть экран
`;
  const block = render(parseDesignReferences(VALID_TABLE));
  const first = applyReferencesBlock(readme, block);
  assert.match(first, new RegExp(`${REFERENCES_START}\\n${BLOCK_HEADING}`));
  assert.match(
    first,
    new RegExp(`${REFERENCES_END}\\n\\n## Что может сделать пользователь`),
  );
  assert.equal(applyReferencesBlock(first, block), first);
  // An existing block is replaced, never duplicated.
  assert.equal(first.split(REFERENCES_START).length - 1, 1);
  assert.throws(
    () => applyReferencesBlock(`${REFERENCES_START}\nno end\n`, block),
    /unbalanced references/,
  );
});

test("the committed table, manifest and README blocks agree", async () => {
  const docDir = documentationDir(repoRoot);
  const table = parseDesignReferences(
    await readFile(join(docDir, "design-references.toml"), "utf-8"),
  );
  const manifest = parseEtalonManifest(
    await readFile(join(repoRoot, "design", "manifest.json"), "utf-8"),
  );
  assert.deepEqual(
    referenceTableProblems(table, inventoryStates, manifest),
    [],
  );
  assert.deepEqual(
    [...etalonPngs(manifest)]
      .filter((png) => !referencedPngs(table).has(png))
      .sort(),
    table.designOnly.map((row) => row.png).sort(),
  );

  const frames = await readContourFrames(docDir);
  const features = [
    ...new Set(inventoryStates.map((state) => state.feature)),
  ].sort();
  const { descriptors, scenarioFeatures } = await import(
    "./inventory.generated.ts"
  );
  for (const feature of features) {
    const readme = await readFile(
      join(docDir, "features", feature, "README.md"),
      "utf-8",
    );
    const block = renderReferencesBlock({
      feature,
      states: inventoryStates.filter((state) => state.feature === feature),
      descriptors,
      scenarioFeatures,
      table,
      manifest,
      frames,
    });
    assert.equal(
      applyReferencesBlock(readme, block),
      readme,
      `${feature}: README block drifted from design-references.toml`,
    );
    for (const link of block.matchAll(/\]\((\.\.\/[^)]+)\)/g)) {
      const target = join(docDir, "features", feature, link[1] as string);
      await access(target).catch(() =>
        assert.fail(
          `${feature}: broken link ${link[1]} in the references block`,
        ),
      );
    }
  }
});

test("the check mode reports drift without writing", async () => {
  const result = await generateDesignReferences(repoRoot, true);
  assert.deepEqual(result.drift, []);
  assert.ok(result.rows > 0);
});

test("a state-level reference set supplies missing screen rows", () => {
  const row: StateReferences = {
    id: "variation:words-add-wizard",
    line: 1,
    references: ["screens/words/Words.png"],
    reason: null,
    screens: [
      {
        screen: "words-add-preview",
        references: ["screens/words-add-preview/WordsAddPreview.png"],
        line: 2,
      },
    ],
  };
  const table: DesignReferences = { states: [row], designOnly: [] };
  assert.deepEqual(
    referencedPngs(table),
    new Set([
      "screens/words/Words.png",
      "screens/words-add-preview/WordsAddPreview.png",
    ]),
  );
});
