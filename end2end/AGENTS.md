# AGENTS.md: `end2end/`

Playwright E2E tests for Origa: TypeScript with `@playwright/test`. The directory also owns the screenshot tool (`shots/`) and the documentation contour (`documentation/`).

## npm scripts

```bash
npm test                     # Playwright suite, headless; pretest runs bddgen
npm run test:unit            # unit tests of shots/, helpers and the contract tests (node --test, no browser)
npm run test:ui              # Playwright UI mode
npm run test:headed          # visible browser
npm run test:debug           # debug mode
npm run report               # HTML report on 0.0.0.0:9323
npm run bdd:gen              # generate Playwright tests from the .feature files
npm run test:bdd             # bddgen and the BDD project only
npm run guard:matrix         # the CI e2e matrix covers every scenario
npm run typecheck            # tsc --noEmit
npm run lint                 # eslint
npm run shots -- <command>   # screenshot CLI, see Screenshot tool
npm run trailbase:start      # TrailBase on this checkout's derived port; writes .trailbase.pid
npm run trailbase:stop       # stops only the TrailBase recorded in that pid file
```

From the repo root the guarded delegates are `make e2e ARGS="..."` and `make shots ARGS="..."`.

## Structure

```text
end2end/
├── config.ts                 reads .env; exports getTrailBaseUrl() and getAppBaseUrl()
├── global-setup.ts           starts TrailBase, sets the admin password
├── global-teardown.ts        kills the TrailBase process
├── playwright.config.ts      Playwright config and webServer definitions
├── playwright.screenshots.config.ts   screenshot-only runner
├── .env, .env.example        admin credentials (gitignored) and the template
├── bdd/                      features/ (Russian Gherkin), steps/, fixtures.ts
├── pages/                    Page Objects, exported through index.ts
├── fixtures/                 admin tokens, test data
├── helpers/                  navigation, auth, HTTP, cleanup, paths, ports
├── shots/                    screenshot tool: inventory projection, scenarios, presets, examiner
├── screenshots-spec/         Playwright entry points of the scenarios
├── documentation/            inventory.toml, feature READMEs, Gherkin, baseline PNGs
├── trailbase-fixture/        TrailBase app fixture of the local backend
├── scripts/                  shots.ts (screenshot CLI), shots-exam-static.ts, check-ci-matrix.mjs
└── cdn-manifest.txt          files E2E downloads from the production CDN
```

## Local infrastructure

Playwright starts every service. There is no manual setup.

**Ports.** `shots/config.ts` derives a trio from the checkout path (FNV-1a hash of the absolute path, 500 slots, stride 3): TrailBase = 4000 + slot × 3, CDN = 8080 + slot × 3, app = 1420 + slot × 3. CI keeps the canonical 4000 / 8080 / 1420: its jobs bake those URLs into builds, and runners are isolated. An explicit `E2E_*_PORT` value wins over the derived port. Port overrides are shell env, not `.env`: the ports resolve at config load, before the dotenv bootstrap.

| Variable | Default | Purpose |
| --- | --- | --- |
| `E2E_TRAILBASE_PORT` | derived | TrailBase fixture: spawn, healthcheck, stale-instance check |
| `E2E_CDN_PORT` | derived | local corpus server (started only when a corpus exists) |
| `E2E_APP_PORT` | derived | app under test (trunk serve or the dist build) |
| `E2E_APP_SERVER_TIMEOUT` | 3600000 | app webServer startup budget in ms (cold wasm build) |

| Service | Canonical port (CI) | Started by | Command |
| --- | --- | --- | --- |
| TrailBase | 4000 | `global-setup.ts` | `trail run --dev` on the derived port |
| CDN (static files) | 8080 | `playwright.config.ts` webServer | `npx serve <corpus dir>` (`ORIGA_CDN_CACHE_DIR`, else `ORIGA_CDN_DIR`, else `~/origa-cdn`) |
| App (trunk/wasm) | 1420 | `playwright.config.ts` webServer | `trunk serve`, or `npx serve` of the dist build |

Only 500 slots exist, so two checkouts can land in the same slot; the occupied-port refusal then stops one run. There is no automatic shift to another slot: the app bundle bakes the service URLs at build time, and a silent shift would test a bundle the suite does not know.

**Stale TrailBase.** Before a run, `global-setup.ts` stops a stale TrailBase only when the pid file belongs to this checkout: Linux checks procfs cwd and argv, macOS checks `ps` argv and `lsof` cwd, Windows checks the recorded pid plus the exact address (`trail-kill.ts`). A stranger's TrailBase is never touched.

**An occupied port stops the run before the tests start.** Both Playwright configs set `reuseExistingServer: false`, so a listener on a CDN or app port is never reused. Playwright starts the webServers before `globalSetup`, so an occupied CDN or app port fails there (the CDN webServer may already be up). Then `global-setup.ts` calls `waitForPortAvailable(TRAILBASE_PORT)`, and an occupied TrailBase port raises `PortInUseError` (`helpers/ports.ts`).

**Production boundary.** Local web development and e2e never talk to the production TrailBase (`app.origa.uwuwu.net`). The production CDN (`s3.origa.jp`) is read-only and remains the documented local content source. `make serve-ui` and `make e2e` (root `Makefile`, `scripts/dev-guards.sh`) enforce this before any server starts, and the harness keeps the stack off production by construction (derived URLs, webServer env injection). A manually started `trunk serve` without the env pair is not covered by that guard: it silently bakes the production TrailBase into the bundle (incident uwuwu#1449).

**Just run** `npx playwright test`. Everything starts automatically.

**No faster boots through server reuse.** The suite always starts its own app server. Do not leave a manual `trunk serve` bound to a harness port.

**A fixed trio:** set all three ports explicitly and let the suite start the services, for example `E2E_TRAILBASE_PORT=14000 E2E_CDN_PORT=18080 E2E_APP_PORT=11420 npx playwright test ...`. The CDN starts only when a local corpus exists.

**Manual `trunk serve`:** for shots and inspection, not to speed up a test run. Give it ports outside the harness trio and bake the endpoints you actually run. The env pair is mandatory for a manual build (see the production boundary). The `wasm-dev` profile cuts the bundle from about 410 MB to about 25 MB.

**One trunk per worktree.** A manual `trunk serve` and a screenshots build (`trunk build` or the harness webServer) share `origa_ui/dist` (`Trunk.toml`, `[build] dist = "dist"`). A second build overwrites the WASM that a running server hands out: the server stays up but serves the ports of the other build. Use a separate worktree for the other build.

**Required `.env`** (gitignored; copy `.env.example`):

```ini
ORIGA_ADMIN_EMAIL=admin@localhost
ORIGA_ADMIN_PASSWORD=secret
```

That is the whole `.env` contract. The service URLs are derived, not configured: the app build receives its compile-time `TRAILBASE_URL` and `ORIGA_CDN_BASE_URL` from the Playwright webServer, and a `TRAILBASE_URL` line in `.env` is read by nothing. Manual seed and patch scripts (`scripts/*.mjs`) are the exception: they still take `TRAILBASE_URL` (shell first, their own `../.env` parse as the fallback) to talk to a running instance.

**Flow:**

1. `playwright.config.ts` webServer starts the CDN and the app on the derived ports (CI: 8080 and 1420).
2. `global-setup.ts` stops this checkout's stale TrailBase by pid file, sets the admin password and starts a fresh TrailBase on its derived port (CI: 4000).
3. Tests run against the three services.
4. `global-teardown.ts` kills the TrailBase process.

## Lockfiles and the bun audit gate

`end2end/` has two lockfiles for one dependency tree: `package-lock.json` (CI installs with `npm ci`) and `bun.lock` (local bun builds). Bump in `package.json`, regenerate both, commit both.

Dependabot maintains `/end2end` for npm only, so `bun.lock` has no automatic owner. The `bun audit` step in the `e2e-matrix-guard` job of `ci.yml` (fail-fast after checkout, bun pinned in the workflow) goes red when a pin of the bun tree sits below a known fix version. The step is fail-closed: no network to the advisory database means a red job, never a silent pass. The audit judges by fix version, not by lockfile identity.

To fix a red step: run `bun audit fix` in `end2end/`. When the range of a dependent blocks the fix, bump the direct consumers instead (raising `eslint` and `typescript-eslint` released `minimatch` to 11.x in both managers, while an npm `overrides` entry left `minimatch@10.2.5` in the bun tree). Then resync both lockfiles.

Do not force `serve-handler` onto `minimatch` 11.x with a global override. `serve-handler` calls `require('minimatch')` as a function, and the CJS build of 11.x exports a non-callable object. Its pinned `minimatch@3.1.5` is outside the advisory ranges. The bun version lives only in `ci.yml` and is bumped manually, together with a re-probe (green on the current pins, red on a downgraded pin in a scratch copy).

## Screenshot tool

`end2end/shots/` owns every UI screenshot of the repository (ADR-067). The CLI is the entry point:

```bash
npm run shots -- list                                     # the catalog of screens
npm run shots -- capture --scenario home --label issue-808 [--upload]
npm run shots -- capture --scenario <ids> --label <label> --base origin/master --proof docs/store-screenshots/proofs/issue-<task>.json
#   the proof file is committed with the PR; `store_screenshots.py prepare --proof` then deletes the older proof files whose every verdict a later proof supersedes (uwuwu#3324)
npm run shots -- gen-inventory                            # regenerate inventory.generated.ts from documentation/inventory.toml
npm run shots -- drop-published --frame <key>[,<key>...]   # proof prologue: drop stale published links before the anchor
npm run shots -- coverage                                 # inventory rows: covered, gap, excluded
npm run shots -- coverage --run /tmp/opencode/shots/<checkout-slug>/<label>   # compare the frames with the manifest
npm run shots -- store --out /tmp/opencode/shots/<checkout-slug>/<label>      # local one-off only; never in a proof PR
```

A PR that changes the interface captures against a base and writes a proof (the `--base`/`--proof` line). The harness pins `Date.prototype.getHours` and the displayed user name, so the greeting does not vary between runs; the wall clock itself is untouched, and due dates still work. Pixels are compared with the tracked frames by their digest without the `origa-proof` chunk: only changed frames are rewritten in the documentation contour, the rest keep their bytes. A second run with the same `--base`/`--proof` merges the verdicts into one file. The gate contract: `docs/store-screenshots/README.md`.

### Rules of a capture

**Screen readiness before a frame.** A documentation frame is taken on the ready state of the screen, never on its loading placeholder: the scenario waits for readiness before `sink.shot`, not with a blind `waitForTimeout`. A zero count of the loading indicator proves nothing. After the dictionary spinner `translator-dict-loading` goes away, the product may still render its plain fallback without furigana: the base text matches while the frame lies. Insist on a positive marker of the ready branch (visible `.token-word, .token-plain` tokens where the screen renders `TranslatorText`) inside the sentence's own container, after waiting the spinner out with a budget above the budget of the product (45 s against its 30 s, so an expired warm-up fails on the token gate). A `.catch` on the wait timeout lets the run continue blind and writes the placeholder as the frame: readiness waits fail loudly. The gates in `word-examples`, `lesson-example-recall`, `lesson-acquaintance-grammar` and `lesson-phrase-listen` are the pattern (origa#2836). The presentation gate of `lesson-acquaintance-grammar` waits for ruby in the first examples paragraph plus a settled ruby count (its slide is MarkdownText: no tokens, no spinner test id). Under load its 45 s waits can time out before any frame is written. That failure is loud by design; the remedy is a recapture on a quiet machine, not a wider blind pause. A second, deterministic timeout case: a pin whose card has no furigana-able text in that first paragraph fails the same wait with the assumption named in the error. That one is a re-pin problem, not load.

**Two-phase published links in a proof PR.** The proof anchors at the HEAD of the capture run (`captureCommit`), and `inventory.toml` plus its projection are capture inputs of every store slot. A published-link change committed after the anchor repaints every unchanged slot in the reproducibility diff, even when no pixel moved. The order is two phases. First the prologue: `drop-published` drops the stale published links of the frames that will change, and one commit carries `inventory.toml` with the regenerated projection, all before the anchor. Then the proof round without `--upload` on that HEAD, during which the inventory does not move. The capture refuses before any write when the working inventory differs from its blob at `captureCommit`, when the projection is out of sync with the inventory or differs from its own blob at `captureCommit`, or when the round would still rewrite the inventory (a stale link left in place, or `--upload` in proof mode). Each refusal names the frames and the cure. A plain capture after the proof anchor restores published links and breaks the anchor the same way: run it before the prologue, or not at all in a proof PR.

**Upload facts.** `capture` without `--upload` replaces a stale published link in `documentation/inventory.toml` (drops it) when the new pixels differ: the contour must not advertise a picture the repository no longer holds. `--upload` writes the frame, its link and the regenerated projection together as one `gen-inventory` step. In a proof PR the drop is the prologue above, performed by `drop-published` and committed before the anchor; the proof round never performs it mid-run.

**Short-height viewport (`mobile-short`, 390x400).** The `desktop`/`mobile` pair stays the default obligation of every inventory row (ADR-073). `mobile-short` is an opt-in third viewport for rows whose surface carries a short-height contract (the shared modal class; the feedback form was first). A row carrying the tag must hold a canonical frame for every one of its screens at that height in the documentation contour. The delivery gate (`proofFrames`/`checkDelivery` in `npm run test:unit` plus the documentation contract) goes red naming the row when a frame is missing. The tag never substitutes the pair: a narrowed set without `desktop` and `mobile` needs a `viewportsReason`. Capture only the short tag, so the frames of the pair keep their bytes:

```bash
npm run shots -- capture --scenario feedback-form --viewports mobile-short --label issue-2435
npm run shots -- store --out /tmp/opencode/shots/<checkout-slug>/issue-2435
```

`mobile-short` belongs to the phone class: touch emulation and a coarse primary pointer, like `mobile` (`shots/session.ts`). The height contract itself is guarded by the BDD short-screen probe (`pages/feedback.page.ts`).

**Forced recapture of named-tag frames.** A frame is in scope when its viewport sits outside `DEFAULT_VIEWPORTS` (desktop and mobile) and its inventory row carries that tag: today the `mobile-short` frames of `variation:feedback-form`. Capture stamps the digest of the row's carriers into the `origa-proof` chunk of the frame (`sourceDigest`, written by the sink for scoped frames only). The delivery gate in `npm run test:unit` recomputes the digest from the current tree and goes red naming row, tag and frame (fail-closed when the digest is missing) until the frame is recaptured with the standard capture. The digest travels inside the PNG stamp, so it survives a frame rename. The store gate cuts the proof chunk out of its pixel digest, so the field moves nothing there.

Carriers of a row (`shots/source-digest.ts`):

- `origa_ui/src/**/*.rs` files outside test classes that contain the `source` token of the row; the same files by the `marker:` tokens of the `sink.shot` calls of the row's scenario (prefix patterns via `matchesScreen`, a bare `*` via every shot), plus full screen names as auxiliary tokens.
- The directory trees of the found files, with the same test exclusions.
- The shared roots `origa_ui/src/ui_components/**` and `origa_ui/src/pages/shared/**`.
- Platform visual inputs by the store precedent: `origa_ui/**` outside `src`, `origa/**` outside test classes, per `is_visual_input`.
- The harness closure: the `SHARED_INPUTS` starts of the store contract plus the shots CLI, the scenario and its preset. Barrel leaves stay unexpanded, `*.test.ts` is excluded.

Inside a git tree the carrier set is intersected with versioned files (`git ls-files --cached --others --exclude-standard`). Ignored build artifacts that `origa_ui/build.rs` stages into `public/fonts/` are corpus content, not tree content: hashing them would make the digest depend on the machine. Declared remainder, not a completeness promise: the CDN corpus outside git (fonts, dictionaries), transitive Rust component use beyond the roots, the trees and the platform universe, and dynamic harness imports.

The guarantee is executor attestation in the sense of ADR-100. The gate catches a forgotten recapture; it does not distinguish a live capture from a formally stamped digest. Synthetic PNGs stay forbidden by discipline, not by mechanism. A red gate names its cure:

```bash
npm run shots -- capture --scenario <scenario> --viewports <tag> --label <label>
```

Adoption order after a scratch probe: scratch edit, red, rollback, recapture on the clean tree, green. A stamp taken against the scratch tree goes stale the moment the scratch is rolled back.

**A change to `end2end/scripts/shots.ts` is a capture input, even a help text.** An edit of the CLI that changes no behavior still has two consequences, and a PR plans both at once:

- The CLI is in the closure of every slot of `docs/store-screenshots/catalog.json` (`SHARED_INPUTS` plus `SHOTS_CLI`), so the PR needs a store-proof round (`docs/store-screenshots/README.md`, "Reproducibility from HEAD").
- The CLI is a carrier of the `sourceDigest` of the `mobile-short` frames of `variation:feedback-form` (`shots/source-closure.ts`, `shots/source-carriers.ts`), so those frames need a recapture, or a digest restamp by the word of the owner.

Precedents: origa#2835, origa#2808, origa#2728.

**Verification of a run.** `--run` reads the `origa-proof` stamp (commit and screen) from the PNG bytes and checks it against the HEAD of the checkout by ancestry, and across frames. The `commit` field of the manifest is informational. A frame without a stamp, with a diverging sha256, or with a negative record (an empty `file`, a marker that did not settle) is red. Every `sink.shot(name, { marker })` must name a test id, or a `css=` selector: the sink waits for the splash to detach and for the marker to be visible with a threshold of 0.8 × min(box, viewport), and captures with `animations: "disabled"`. The gate does not read the marker, only the negative record. The stamp does not protect against a re-stamped PNG. `--base-url` and dist mode stamp the HEAD of the checkout, not the bundle that was captured.

**Colour variables of an agent shell.** An agent session exports `NO_COLOR=1`. The pinned `trunk` 0.21.14 reads the variable as the value of its `--no-color` flag and accepts only `true` or `false`, so `trunk serve` and `trunk build` fail on the first line (`error: invalid value '1' for '--no-color'`). Both Playwright configs call `stripColorFlags` (`helpers/color-env.ts`) before the webServer starts: the harness is immune. A manual `trunk` command in such a shell goes through `env -u NO_COLOR trunk …`, including the warm-up command the preflight prints.

**Preflight.** `capture` checks the environment first (`shots/preflight.ts`). A missing `cdn/fonts/`, a poisoned `dist/`, baked `TRAILBASE_URL`/`ORIGA_CDN_BASE_URL` that disagree with the declared port trio, or an output directory inside the repository fail the run before a pixel is written. The capture repeats the baked-URL check against the served bundle (`shots/bundle.ts`) and writes the values it read into the manifest: an expected URL is never a substitute for the served one. Port matching is anchored at the digit boundary, including the edge of a 64 KB scan chunk, so a longer port cannot pass as a prefix.

Then the Playwright driver (`screenshots-spec/capture.spec.ts`) takes the screenshots, and the CLI writes the captures into the documentation contour (`end2end/documentation/features/<feature>/screenshots/`, with published links in `inventory.toml`) and prints the markdown block for a pull request body.

**Capture watch.** The CLI wraps the Playwright driver in a watch (`shots/driver-watch.ts`): stage lines with elapsed labels (`webServer/cold build`, then `scenarios` once the app port of the driver answers, then `manifest and publication` after the driver closes), a heartbeat line when the driver has been silent for 30 s, and an absolute budget. The budget defaults to `APP_SERVER_TIMEOUT` plus 15 minutes. It must not kill the cold build that the hour hang-guard allows: the heartbeat, not the budget, is the early warning. `--capture-timeout-ms <ms>` or `SHOT_CAPTURE_TIMEOUT_MS` overrides it (the flag wins); on a warm tree pass an explicit budget, for example `--capture-timeout-ms 900000`. The default does not scale with the number of scenarios: a full-catalog capture needs an explicit budget sized to the catalog. On expiry the watch names the stage, the elapsed time and the silence age, and stops only the process tree of the driver itself. SIGINT and SIGTERM to the CLI are forwarded to that tree, and the CLI exits with 130 or 143. When the watch itself initiated the kill, it resolves only once the process group of the driver no longer exists. The contract is group-scoped: processes that the driver tree launched `detached` (the Playwright webServer and browser, likewise the TrailBase fixture) are not in the group, and on the hard `SIGKILL` path they can be orphaned. On Windows the wait does not exist (`taskkill` is fire-and-forget); the win32 live tests below poll for tree death instead.

**win32 manual check (origa#2632).** The driver is spawned as node running the Playwright JS entry (`playwrightDriverCommand` in `shots/driver-watch.ts`), never as a direct `.bin/playwright.cmd` spawn: Node with the CVE-2024-27980 guard (18.20.2 / 20.12.2 / 21.7.3 / 22.0.0 and later) refuses the latter with a synchronous `EINVAL` on win32, so capture never started there. Two live tests in `shots/driver-watch.test.ts` are the win32 check: live on a Windows machine, skipped with a reason on every other platform:

- `win32 live: budget expiry kills the whole prod-form tree`
- `win32 live: forwarded SIGINT kills the whole prod-form tree to 130`

Run them with `node --test shots/driver-watch.test.ts` in `end2end/`, or isolated with `node --test --test-name-pattern "win32 live" shots/driver-watch.test.ts`. Tree death looks like this: the grandchild heartbeat file stops changing, its pid no longer exists, its port refuses connections and can be rebound. The CLI exit codes are 1 on budget expiry and 130 on SIGINT. To inspect a suspected orphaned tree use `tasklist /FI "PID eq <pid>"` and `Get-NetTCPConnection -LocalPort <port>`.

The proven boundary, stated plainly:

- The SIGINT test injects a `SignalSource` and proves the `watchDriver` contract, not a console Ctrl+C.
- Killing the CLI itself from outside (for example `TerminateProcess` through Task Manager) runs no handlers and orphans the tree as before.
- The committed tests prove a synthetic two-node tree (driver and heartbeat grandchild), not the real Playwright tree. The real-tree proof is a capture run interrupted on budget expiry on win32, checked by tree and port as above.

**Rule:** before repeating a capture, check `ps` for a live driver tree of the previous attempt. Repeating over a live tree is forbidden. A cold tree (no wasm32 debug artifacts) makes preflight warn with a warm-up command that carries the same env pair the webServer injects.

**Debug-WASM preset captures.** A build-mode capture whose selected scenarios carry an N4-import preset (`N4_PRESET_IDS` in `shots/presets/registry.ts`: `onboarded`, `due-corpus`, `due-words`, `due-hard-words`, `onboarded-history`, `onboarding-summary`, `phrase-listen`) can hang for over an hour on the `scenarios` stage: the N4 import does not finish in a debug WASM (incident origa#2729). Preflight warns before the build, naming only the selected presets of that class; the capture stays legal. Capture through a release dist instead (`SHOT_SERVE=dist`): build the release bundle under the derived ports of this checkout (the preflight prints them), then run the harness with the same variable set. The default mode stays `build` (`trunk serve`, hot reload); a human developing a screen keeps it, an agent capturing frames for a proof round does not:

```bash
cd origa_ui && env -u NO_COLOR TRAILBASE_URL=http://localhost:<tb> ORIGA_CDN_BASE_URL=http://localhost:<cdn> trunk build --release
cd ../end2end && SHOT_SERVE=dist npm run shots -- capture --scenario <id> --label <label>
```

Measured on 25.12.2026 on an idle machine: the release build took 236 s, then a full RU proof round (7 scenarios, 36 frames) took 136 s and the EN round 19 s. The same round from a cold debug tree spends a debug build first and hangs on the N4 presets.

**Agents capture through the release dist.** A proof round in an agent session starts with the two commands above. The first round pays the release build once per worktree; every later round in that worktree costs about three minutes.

**Push frames apart from code.** A push that changes only frames, the proof file and the inventory runs `Download CDN` and `Python tests` and no E2E leg (the `e2e` component excludes `end2end/documentation/**`). The same files pushed together with a change under `origa_ui/**` run the whole matrix. A recapture or a restamp after a review goes in its own push; if the round also changes the screen, code first, frames after.

The mismatch error prints the ready trio (`derived trio of this checkout: E2E_APP_PORT=… E2E_TRAILBASE_PORT=… E2E_CDN_PORT=…`, the path-derived trio, independent of `CI`) from both surfaces: preflight, and the repeated baked-URL check of the runner before the first frame.

**Do not write a new capture script.** A new screen is a new entry in the catalog:

- `documentation/inventory.toml`: the metadata of the screen (id, title, route, locale, data state, feature folder). The CLI reads the generated projection `shots/inventory.generated.ts` without loading the browser-side modules. Edit the TOML, then run `npm run shots -- gen-inventory`.
- `shots/scenarios/<id>.ts`: the steps that reach the screen. It spreads its inventory descriptor and adds a `run` step.
- `shots/presets/<id>.ts`: the data state the screen is shown in (a fresh profile, an imported corpus, a seeded ledger). The set is open by design.
- `shots/scenarios/index.ts`: the map of the implementations.
- `documentation/inventory.toml` `[[states]]`: one row per page, variation and surface. A new screen needs its row before CI is green; the gate reads the routes from `origa_ui/src/routes.rs`.
- `shots/examiner/model.json`: at least one examined screen per scenario (see Screen examiner). Add the entry in the same commit: `npm run test:unit` (seconds, no browser) fails on a missing entry, and local `npm test` does not run that suite.

The `screenshots-spec` files are thin wrappers around that inventory. They exist so a screen can also be captured by hand:

```bash
npx playwright test --config=playwright.screenshots.config.ts home-insights
```

Each wrapper takes the expected CDN from `SHOT_CDN_BASE_URL` or from the resolved corpus through `expectedCdnBaseUrl()` (`shots/config.ts`). An empty string would break the baked-URL check before the first frame.

The runner shares the BDD infrastructure. `global-setup.ts` starts TrailBase in `end2end/trailbase-fixture` and sets the admin password. The CDN is served on its derived port (8080 in CI, or the production CDN when there is no local corpus). The app runs on its derived port (1420 in CI; `trunk serve` locally, the built `origa_ui/dist` when `CI=true`). The specs log in as `admin@localhost`. The files land in `/tmp/opencode/shots/<checkout-slug>/<label>/`. `shots -- store` copies the whole run into `end2end/documentation/features/<feature>/screenshots/` and is a local one-off command only: a proof PR uses `capture --base`, which rewrites only the changed frames. Baseline PNGs are committed (ADR-089).

### Fixed lesson hands (`lessonSeed`)

Which view a lesson card gets is decided by the lesson randomizer of the product. A rare view (yesno is a few percent of the hand) is a lottery that no reroll budget can guarantee, so a scenario that needs a view orders the hand. Its inventory descriptor (`documentation/inventory.toml`, `[[scenarios]]`) carries

```ts
lessonSeed: {
  seed: <n>,
  expect: { kind: "<LessonKind>", withinCards: <n>, atCard?: <n> },
  note: "…",
}
```

and the scenario opens `/lesson?seed=<n>` (`pinnedLessonRoute`). The build runs on that seed, so desktop and mobile (different profiles) see the same sequence of views. The walk goes on until the order and the goals of the scenario are captured, never past `withinCards`. A hand that never dealt the order fails with `pinned lesson drifted: … re-pin`. There are no rerolls for a pinned scenario.

- **Presets of a pinned scenario** order the hand by data, not by stored-map order. `due-words` and `due-hard-words` pick the due slice by word text and give every due card its own review date (`DUE_DATE_STEP_MS`); `due-corpus` does the same by kanji. Equal dates fall back to card ids, which differ per profile.
- **Re-pin.** The error names the expected kind: the product changed what its lesson build draws. Pick a new seed on one profile and write it into `documentation/inventory.toml` (then `gen-inventory`).
  1. Open a session with the preset of the scenario and keep the profile snapshot (`readStoredUser`).
  2. For each candidate: restore the snapshot (`writeStoredUser`), open `/lesson?seed=<n>`, walk `within` cards and log the kinds (`detectKind` gives the shared vocabulary).
  3. The first seed that meets `expect` and the goals of the scenario is the new pin. An entry into `/lesson?seed=` costs about twenty seconds on a ready profile. Twenty candidates without a hit is a product change to look at, not a seed problem: report it on the task.
  4. `expect.atCard` is the measured 1-based number of the first card of the ordered kind, not a guess from the seed. Keep the number when the new seed deals the same position. Otherwise measure it again on both profiles and update `inventory.toml` plus the regenerated projection in the same commit.
- **What a seed fixes.** The hand of one knowledge set. Two profiles hold the same hand under one seed only when their cards differ in review dates (`due-words`, `due-hard-words` and `due-corpus` see to it). `phrase-listen` is no exception: its preset puts every corpus phrase outside the seeded pair into a future review state, so no new or due phrase enters the lesson tail from the loaded chunks of a profile. The pair is the only phrase hand the builder can deal. The scenario pins its position with `atCard`, and the answer frame proves the pair by the full text of one of its two phrases.
- **`LessonKind`** lives in `shots/pin.ts`. The markers are `QUESTION_MARKERS` of `scenarios/review-body.ts`. A `phrase-listen` card carries `quiz-option-*` buttons too, so the shared detector checks its player inside an already matched `quiz`.
- **One walk, no budgets.** A pinned scenario walks its hand with the shared `walkPinnedHand` (`scenarios/lesson-view-walk.ts`) or `captureReviewBody` (`scenarios/review-body.ts`). Both take the pin and the goals of the scenario, and both fail as a drift instead of rerolling. The scenario opens the route and, where the hand has one, completes the acquaintance hand. The walk waits out the boot splash, calls `visit` (the visit acts and frames, it never advances), checks the stop rule and advances the card itself. A card control list of its own (`phrase-dash-run` rates Good; the shared list clicks Again and re-queues the word) is passed as `advances`, not baked into a walk.
- **The window counts steps.** A step is the question side of a card together with its reveal and advance; the answer side takes no step. A screen without a kind but with an advance control takes a step and is not a drift, so the walk must get past it. That includes the result screen that the advance click of the walk itself produced (a multi quiz: submit unmounts the options, the result keeps `quiz-result-body` (the struck wrong picks above the answer block) and the next button), and an unavailable example card. A card that was still loading its sentence when the step entered names no kind (the example card renders its root alone). When it names itself during the visit, the walk re-reads the kind and takes that step by the controls of the card itself, never by the kindless pair. A writing card reveals by drawing strokes, has no advance control, and ends the walk. Scenarios that drive their own loop (`lesson-phrase-listen`, `lesson-example-recall`) count cards, not steps: there `atCard` is a 1-based card number.
- **Drift, not reroll.** Every frame that a pinned scenario promises is a goal. A frame whose marker does not settle leaves the goal open, and the run ends with `pinned lesson drifted: scenario goals […]` naming the procedure. A lost click or a missing control is never a reroll.
- **Acquaintance pins are seed-only.** The acquaintance hand has its own derived streams off the lesson seed (in `lesson_seed.rs`, domain-separated from the lesson stream, so the pins above do not shift): one stream for hand selection and training rotation, a second for the audio-front coin. A scenario that needs a fixed acquaintance card carries a seed-only pin: `expect` is absent, `acquaintance: { grammarCardId }` is present.

  ```ts
  lessonSeed: {
    seed: <n>,
    acquaintance: { grammarCardId: "<card id>" },
    note: "…",
  }
  ```

  The scenario asserts the pinned card on the stage containers (`data-card-id` of `acquaintance-slide` in the presentation, of `acquaintance-training` in the training) before any frame. A foreign card is a drift, never a silent substitution. The walks refuse seed-only pins loudly (`requiredExpect`, `shouldStopWalk`): acquaintance slides are not lesson kinds. Choosing the seed: the first seed from 1 up whose first grammar card in the presentation and in the training is the pinned card, on both profiles. The assert errors name the card that was actually dealt, so a miss reads the dealt card and either flips the pin to it (same seed, training check) or moves on to the next seed. Twenty candidates without a hit is a product change: report it on the task. A change of the stream domain constants in `lesson_seed.rs` re-pins every acquaintance scenario the same way.
- **The example audio mode is told by the DOM.** The text question side renders `span.furigana-text` (`ExampleRubyText`); the audio mode renders the listen copy alone. A locale copy is not a discriminator.

### Screen examiner (`--examine`, manual pre-release testing)

`capture --examine` sends every captured screen through a local d3 decision model (Ollama, `/v1/systemone`). The model answers typed yes/no questions about static visual defects (layout overlap, clipping, tofu glyphs, brand fonts, empty states) with probabilities. Behavior, hover and flow defects are out of scope: the examiner sees a still screenshot.

```bash
OLLAMA_URL=http://localhost:11434 npm run shots -- capture --scenario home --label rc-0.7.1 --examine
npm run shots -- capture --scenario home --label rc-0.7.1 --examine --upload --file-issues
npm run exam:canary                               # proves that the examiner catches defects on a live screen
npm run shots -- exam-static --canary-only        # static canary fixtures, no live page
```

The examiner is local-only. It was taken out of CI by order of the owner (uwuwu#2647: inference on CPU runners made the gate cost about four runner-hours per push). The entry points are the live `capture --examine` and the static exam `exam-static` (the committed documentation frames, verified against their sha256 pins first). Both are manual.

- `shots/examiner/model.json` is the test model: which screens get examined. It is committed (ADR-088). At runtime a screen absent from the model is skipped, not an error. The catalog invariant points the other way: every scenario of `documentation/inventory.toml` must name at least one examined screen. `model.test.ts` fails `npm run test:unit` on a new scenario without one, and the `e2e-matrix-guard` CI job goes red with it. A new scenario ships as an `inventory.toml` `[[scenarios]]` row (plus `gen-inventory`), `scenarios/<id>.ts` and the model entry, in one commit.
- `shots/examiner/questions.ts` is the defect checklist. Clear criteria matter: the model only answers what it is asked.
- Traces: `exam.<scenario>.jsonl` and `exam-report.md` next to the captures, outside the repository. A finding is a probability, not a verdict: every flag needs manual triage.
- `--file-issues` requires `--upload` (an issue needs public evidence). Dedup by the `fingerprint:` line, label `ai-manual-test`.
- A runtime failure of the model is recorded per screen and fails the run loudly. The captures themselves survive.
- The canary (`screenshots-spec/exam-canary.spec.ts`) injects synthetic defects into the live home screen and must catch each one in two consecutive passes, with the clean screen staying unflagged. It is not part of `npm test` or of the CI matrix: it needs the live app. The static canary fixtures (`shots/examiner/canary-fixtures/`, regenerated by their `generate.ts`) are its local counterpart.
- Tiers (`shots/examiner/tiers.ts`): hard means text overlap above the threshold plus the margin, unanswered questions, model errors. Broken state, tofu glyphs, Japanese on a card and choice mismatches are soft at any probability until a canary proves their sensitivity. The measured blind spots of the current d3 builds (clipping, misalignment, typeface) are documented in the header of the spec and in `questions.ts`. Those questions stay out of the committed model until a model or a formulation clears the canary.

## Test users

| User | Email | Password | Purpose |
| --- | --- | --- | --- |
| Admin | `admin@localhost` | `secret` | API operations, user management |
| Manual test | `uwuwu@uwuwu.net` | `uwuwu` | Manual UI testing (pre-created) |
| E2E, created per test | `e2e-<ts>-<rand>@origa.local` | `e2e-test-password-123` | Created and deleted by the test |

E2E tests use `setupTestUser()` (`helpers/auth.ts`): a fresh user through the admin API before each test, cleaned up after.

## Page Objects

Every test uses the Page Objects of `pages/` and selects by `[data-testid="..."]` only: never CSS classes, never text.

## BDD tests (Gherkin)

Multi-step user journeys are described in Russian Gherkin `.feature` files under `bdd/features/`. Step definitions live in `bdd/steps/` and reuse the Page Objects.

### When to use Gherkin

Everything lives in Gherkin. Native `.spec.ts` files were decommissioned: multi-step journeys, single-page DOM checks and technical regressions are all `.feature` scenarios. Technical mechanisms that do not read well as Gherkin (route gates, request aborts, bounded click loops) live in `helpers/` and are invoked from steps. The `*.spec.ts` files of the screenshot scenarios are the exception: they produce artifacts instead of asserting behavior.

### Pipeline

1. Write the `.feature` file in `bdd/features/` (Russian, `# language: ru`).
2. Write the step definitions in `bdd/steps/`, importing `{ Given, When, Then }` from `bdd/fixtures.ts`.
3. Run `npm run bdd:gen` to generate the Playwright tests into `.features-gen/`.
4. Run `npm run test:bdd` (or `npx playwright test --project=bdd`).

Before `npm test` (all projects) run `npm run bdd:gen`: the BDD project expects the generated files in `.features-gen/`. `npm test` runs `bddgen` itself through `pretest`.

### Conventions

- `.feature` language: Russian (`# language: ru`). Keywords: `Функция`, `Сценарий`, `Допустим` (Given), `Когда` (When), `Тогда` (Then), `И` (And).
- Domain terms in steps match `origa/docs/glossary.md`.
- Step definitions reuse the Page Objects. No raw selectors in steps.
- The BDD fixture (`bdd/fixtures.ts`) provides an authenticated `page` bound to the per-test `testUser` account (a fresh e2e user, auto-cleanup).
- When = action, Then = assertion. No assertions hidden in When steps: the reader of the `.feature` sees what is verified in the Then line.
- Migration fidelity: when a `.spec.ts` is converted to `.feature`, all original assertions are preserved. Check it against the source.
- Dead step detection: after a step is removed from a `.feature`, grep `bdd/steps/` for unconsumed definitions. `bddgen` and ESLint do not catch orphans.
- Shared logic lives in `helpers/`. Steps import from there: one source of truth.

### Red run of the «flake outside the delta» class

Order of operations before any analysis (uwuwu#3579):

1. Save the failed job's log into the task (`gh api repos/<owner>/<repo>/actions/jobs/<id>/logs`). GitHub serves job logs for a limited time; after a `410` there is nothing to analyse.
2. Only then `gh run rerun --failed <run>`. The rerun overwrites `blob-report-<group>`; the blob report of the failed leg survives as the artifact `e2e-failed-attempt-<attempt>-<group>` (30 days). Its `report.jsonl` carries `onStepBegin`/`onStepEnd` with step durations.
3. Do not close the analysis with «no data» while either of the two is still reachable.

## Rules

- Headless by default. `test:headed` and `test:ui` are for debugging.
- `async/await` everywhere: no raw Promises, no `.then()`.
- Web-first assertions: `await expect(locator).toBeVisible()`.
- Tags: `test('name @smoke @critical', ...)`.
- Run `npm run typecheck` before committing. ESLint does not catch undefined references in TypeScript; only `tsc --noEmit` catches missing imports.
- `page.evaluate` and `locator.evaluate` callbacks are serialized into the page: keep them self-contained and pass everything as an argument. A closure over module scope fails only at runtime (`ReferenceError`), while `tsc`, ESLint, qlty and the step unit tests stay silent. Working sample: `bundle_download.steps.ts` (`CDN_CACHE_NAME` as the second argument).
- `import type` for type-only imports in `shots/**` and `scripts/shots.ts`. The tool runs under the type stripping of Node as well as under Playwright, and type stripping does not remove a type-only import: it becomes a runtime "does not provide an export named" error that `tsc` stays silent about. ESLint enforces it in that zone.
- The scenarios of `shots/` select by `data-testid`, the same rule as the Page Objects. A raw CSS selector is allowed only where the markup has no marker (a tag inside a card, a checkbox of a drawer), with the reason in a comment next to it.
- Authenticated contexts are seeded, not logged in through the UI: fixtures and scenarios use `apiLogin` (`helpers/auth.ts`). `uiLogin` remains only where the login form itself is the tested behavior (auth.feature, the relay scenario of onboarding_scoring) and in the manual tools (shots). Grep the consumers before adding a new `uiLogin` call.
