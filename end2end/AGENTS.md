# AGENTS.md — Origa E2E Tests (`end2end/`)

Playwright E2E tests for Origa. TypeScript + `@playwright/test`.

## npm Scripts

```bash
npm test                     # Playwright suite (headless; pretest runs bddgen)
npm run test:unit            # shots/ unit tests (node --test, no browser)
npm run test:ui              # Playwright UI mode
npm run test:headed          # Visible browser
npm run test:debug           # Debug mode
npm run report               # HTML report (0.0.0.0:9323)
npm run bdd:gen              # Generate Playwright tests from .feature files
npm run test:bdd             # bddgen + run BDD project only
npm run guard:matrix         # Verify the CI e2e matrix covers every scenario
npm run trailbase:start      # Start TrailBase on this checkout's derived port; writes .trailbase.pid
npm run trailbase:stop       # Stop only the TrailBase recorded in that pid file
npm run typecheck            # TypeScript type check (tsc --noEmit)
```

## Structure

```text
end2end/
├── .env                                    # admin creds (gitignored; template: .env.example)
├── config.ts                              # Reads .env, exports getTrailBaseUrl()
├── global-setup.ts                        # Starts TrailBase, sets admin password
├── global-teardown.ts                     # Kills TrailBase process
├── playwright.config.ts                   # Playwright config + webServer definitions
├── bdd/features/                          # Russian Gherkin .feature files
├── bdd/steps/                             # Step definitions (reuse Page Objects)
├── bdd/fixtures.ts                        # BDD test base: testUser/page fixtures
├── pages/ {base,login,...}.page.ts → index.ts
├── fixtures/                              # admin tokens, test data
├── helpers/                               # Navigation, auth, HTTP, cleanup, paths
├── shots/                                 # Screenshot tool: inventory projection, scenarios, presets
├── screenshots-spec/                      # Playwright entry points of the scenarios
├── scripts/shots.ts                       # Screenshot CLI, scripts/check-ci-matrix.mjs
```

## Local Infrastructure

Playwright auto-manages all infrastructure — no manual setup needed.

`shots/config.ts` resolves three ports from the checkout path: FNV-1a hash
of the absolute path, 500 slots, step 3. TrailBase = 4000 + slot × 3, CDN =
8080 + slot × 3, app = 1420 + slot × 3. CI keeps the canonical 4000 / 8080 /
1420 because its jobs bake those URLs into builds and runners are isolated.
These values are the canonical CI ports, not defaults on every machine.
An explicit `E2E_*_PORT` value wins over the derived port.

| Service | Canonical port (CI) | Managed by | Config |
|---------|---------------------|-----------|--------|
| TrailBase | 4000 | `global-setup.ts` | Spawns `trail run --dev` on the derived port |
| CDN (static files) | 8080 | `playwright.config.ts` webServer | `npx serve <resolved corpus dir>` (`ORIGA_CDN_CACHE_DIR` → `ORIGA_CDN_DIR` → `~/origa-cdn`) |
| App (trunk/wasm) | 1420 | `playwright.config.ts` webServer | `trunk serve` or `npx serve` |

**Port overrides** — shell env, not `.env` (the ports resolve at config load, before the dotenv bootstrap runs); single source `shots/config.ts`:

| Variable | Default | Purpose |
|----------|---------|---------|
| `E2E_TRAILBASE_PORT` | derived from checkout path | TrailBase fixture: spawn, healthcheck, stale-instance check |
| `E2E_CDN_PORT` | derived from checkout path | local corpus server (started only when a corpus exists) |
| `E2E_APP_PORT` | derived from checkout path | app under test (trunk serve / dist) |
| `E2E_APP_SERVER_TIMEOUT` | 3600000 | app webServer startup budget, ms (cold wasm build) |

Parallel checkouts usually get different trios from the path hash. Only 500
slots exist, so two checkouts can land in the same slot; the occupied-port
refusal then stops one run. There is no automatic shift to another slot.
Before a run, `global-setup.ts` stops a stale TrailBase only when the pid
file belongs to this checkout: Linux checks procfs cwd and argv, macOS
checks `ps` argv and `lsof` cwd, Windows checks the recorded pid plus the
exact address (`trail-kill.ts`). A stranger's TrailBase is never touched.

An occupied port stops the run before tests start. Both Playwright configs
set `reuseExistingServer: false`, so a listener on a CDN or app port is never
reused. Playwright starts the webServers before `globalSetup`, so an occupied
CDN or app port fails there — the CDN webServer may already be up. Then
`global-setup.ts` calls `waitForPortAvailable(TRAILBASE_PORT)`; an occupied
TrailBase port raises `PortInUseError` (`helpers/ports.ts`) after the
webServers have started. There is no fallback to another port — the app
bundle bakes service URLs at build time, so a silent shift would test a
bundle the suite does not know about.

**Production boundary (web contour):** local web development and e2e never talk to the production TrailBase (`app.origa.uwuwu.net`) — `trunk serve`, e2e and shots are in scope. The production CDN (`s3.origa.uwuwu.net`) is read-only and remains the documented local content source. `make serve-ui` / `make e2e` (root `Makefile`, `scripts/dev-guards.sh`) enforce this mechanically before servers start; the harness itself keeps the stack off production by construction (derived URLs, webServer env injection), and the manual `trunk serve` warning below covers a build started outside the harness. Incident uwuwu#1449: a manually started `trunk serve` without the env silently baked the production TrailBase into the bundle.

**Just run:** `npx playwright test` — everything starts automatically.

**Faster local boots:** not available through server reuse. Both Playwright
configs set `reuseExistingServer: false`, so the suite starts its own app
server. An occupied harness port stops the run before tests start; auto-pick
of another port is forbidden. Do not leave a manual `trunk serve` bound to a
harness port.

For a fixed trio, set all three ports explicitly and let the suite start the
services, for example
`E2E_TRAILBASE_PORT=14000 E2E_CDN_PORT=18080 E2E_APP_PORT=11420 npx playwright test ...`.
The suite starts TrailBase on 14000 and the app on 11420; it starts the CDN on
18080 only when a local corpus exists.

**Manual `trunk serve`:** use it for shots and inspection, not to speed up a
test run. Give it ports outside the harness trio and bake the endpoints you
actually run. The `wasm-dev` profile cuts the bundle ~410 MB → ~25 MB.
**The env pair is mandatory for a manual build**: without it the build bakes
the production URLs (`app.origa.uwuwu.net`), and a local run silently talks to
the production TrailBase — the config-level guard that keeps the harness off
production does not cover a manually started `trunk serve`. Do not run a
manual build and a harness build in one worktree — see "One trunk per
worktree" below.

**One trunk per worktree:** a manual `trunk serve` and a screenshots build (`trunk build` / the harness webServer) share `origa_ui/dist` (`Trunk.toml`, `[build] dist = "dist"`). A second build overwrites the WASM a running server hands out; the server stays up but serves the other build's ports. Do not run both in one worktree — use a separate worktree for the other build.

**Required `.env`** (gitignored; copy `.env.example`):

```ini
ORIGA_ADMIN_EMAIL=admin@localhost
ORIGA_ADMIN_PASSWORD=secret
```

That is the whole `.env` contract. The service URLs are derived, not
configured: the TrailBase/CDN/app addresses are built from the ports
above, and the app build receives its compile-time `TRAILBASE_URL` /
`ORIGA_CDN_BASE_URL` from the Playwright webServer — a `TRAILBASE_URL`
line in `.env` is read by nothing. Manual seed/patch scripts
(`scripts/*.mjs`) are the exception: they still take `TRAILBASE_URL`
(shell first, their own `../.env` parse as the fallback) to talk to a
running instance.

**Flow:**

1. `playwright.config.ts` webServer starts CDN and app on the derived ports (CI: 8080 and 1420)
2. `global-setup.ts` stops this checkout's stale TrailBase by pid file, sets admin password, starts fresh TrailBase on its derived port (CI: 4000)
3. Tests run against all three services
4. `global-teardown.ts` kills TrailBase process

## Lockfiles and the bun audit gate

`end2end/` keeps two official lockfiles for one dependency tree:
`package-lock.json` (what CI installs with `npm ci`) and `bun.lock`
(local bun builds). Keep them in sync: bump in `package.json`, regenerate
both lockfiles, commit both. Dependabot maintains `/end2end` for npm only
(`.github/dependabot.yml`), so `bun.lock` has no automatic owner — without a
mechanical check its pins silently rot below advisory fix versions (the #916
class, uwuwu#2457).

The guard (NFT-1, uwuwu#2457): the `bun audit` step in the
`e2e-matrix-guard` job of `.github/workflows/ci.yml` (fail-fast, right after
checkout, bun pinned in the workflow) goes red when a bun-tree pin sits below
a known fix version; current pins pass green. The audit judges by fix
version, not by lockfile identity. The step is fail-closed: no network to
the advisory database means a red job, never a silent pass.

Fixing a red step: run `bun audit fix` in `end2end/`. If it reports blocked
by a dependent's range (the consumers' ranges do not admit the fix version),
bump the direct consumers instead — the probe for uwuwu#2457 found that
raising `eslint` and `typescript-eslint` released `minimatch` to 11.x in
both managers, while nested npm `overrides` left `minimatch@10.2.5` in the
bun tree and the audit red. Then re-sync both lockfiles and commit.

Do not force `serve-handler` onto a modern `minimatch` with a global
override: `serve-handler` calls `require('minimatch')` as a function, and
`minimatch` 11.x CJS exports a non-callable object. Its pinned
`minimatch@3.1.5` sits outside the current advisory ranges and does not
block a green audit; forcing it would need a test case that actually
reaches the call in `sourceMatches` (a scratch `serve.json` rewrite), not
just a plain `serve` start.

Removal condition: if a future forcing mechanism (override or targeted pin)
is added here, remove it in a separate PR once upstream ranges admit the
fix version and the audit is green without it. The bun version lives only
in `ci.yml` (both audit steps share the pin) and is bumped manually,
together with a re-probe (green on current pins, red on a downgraded pin
in a scratch copy).

## Screenshot Tool

`end2end/shots/` owns every UI screenshot of the repository. The CLI is
the entry point:

```bash
npm run shots -- list                                    # the catalog of screens
npm run shots -- capture --scenario home --label issue-808 [--upload]
npm run shots -- gen-inventory                            # regenerate inventory.generated.ts from documentation/inventory.toml
npm run shots -- drop-published --frame <key>[,<key>...]  # proof prologue: drop stale published links before the anchor
npm run shots -- coverage                                # inventory rows: covered / gap / excluded
npm run shots -- coverage --run /tmp/opencode/shots/<checkout-slug>/<label>  # compare frames with the manifest

npm run shots -- store --out /tmp/opencode/shots/<checkout-slug>/<label>  # local one-off only; not in a proof PR
```

A PR that changes the interface captures against a base and writes a proof:
`npm run shots -- capture --scenario home,... --label store-refresh-<задача> --base origin/master --proof docs/store-screenshots/proofs/issue-<задача>.json`.
The harness pins `Date.prototype.getHours` and the displayed user name so the greeting does not vary between runs; the wall clock itself is untouched, so due dates still work. Pixels are compared with the tracked frames by their digest without the `origa-proof` chunk: only changed frames are rewritten in the documentation contour, the rest stay byte-for-byte. A second run with the same `--base`/`--proof` merges verdicts into one file. The gate contract lives in `docs/store-screenshots/README.md`.

**Screen readiness before a frame (готовность экрана).** A documentation
frame is taken on the ready state of the screen, never on its loading
placeholder (загрузка-заглушка): the scenario waits for readiness before
`sink.shot`, not a blind `waitForTimeout`. A zero count of the loading
indicator alone proves nothing — after the dictionary spinner (спиннер)
`translator-dict-loading` goes away, the product may still render its
plain fallback without furigana, and the base text matches while the
frame lies. Insist on a positive marker of the ready branch (visible
`.token-word, .token-plain` tokens where the screen renders
`TranslatorText`) inside the sentence's own container, after waiting
the spinner out with a budget above the product's (45 s against its
30 s, so an expired warm-up fails on the token gate). Readiness waits
fail loudly: a `.catch` on the wait timeout lets the run continue
blind and writes the placeholder as the frame. The gates in
`word-examples`, `lesson-example-recall`, `lesson-acquaintance-grammar`
and `lesson-phrase-listen` are the pattern (origa#2836). The
`lesson-acquaintance-grammar` presentation gate waits for ruby in
the first examples paragraph plus a settled ruby count (its slide
is MarkdownText — no tokens, no spinner test id); under load its
45 s waits can time out before any frame is written — that failure
is loud by design, and the remedy is a recapture on a quiet machine,
not a wider blind pause. A second, deterministic timeout case: a
pin whose card has no furigana-able text in that first paragraph
fails the same wait with the assumption named in the error — that
one is a re-pin problem, not load.

**Two-phase published links in a proof PR (uwuwu#2555).** The proof anchors
at the HEAD of the capture run (`captureCommit`), and `inventory.toml` plus
its projection are capture inputs of every store slot. A published-link
change committed after the anchor therefore repaints every unchanged slot
in the reproducibility diff, even when no pixel moved. The order is two
phases: first the prologue — `drop-published` drops the stale published
links of the frames that will change, and one commit carries
`inventory.toml` with the regenerated projection, all before the anchor;
then the proof round without `--upload` on that HEAD, during which the
inventory does not move. The capture itself refuses before any write when
the working inventory differs from its blob at `captureCommit`, when the
projection is out of sync with the inventory or differs from its own blob
at `captureCommit`, or when the round would
still rewrite the inventory (a stale link left in place, or `--upload` in
proof mode); each refusal names the frames and the cure. A plain capture
after the proof anchor restores published links and breaks the anchor the
same way: run it before the prologue, or not at all in a proof PR.

**Short-height viewport (`mobile-short`, 390x400).** The `desktop`/`mobile`
pair stays the default obligation of every inventory row (ADR-073); the
`mobile-short` tag is an opt-in third viewport for rows whose surface
carries a short-height contract — the shared modal class (uwuwu#2435, the
feedback form first). A row carrying the tag must hold a canonical frame
for every one of its screens at that height in the documentation contour,
and the delivery gate (`proofFrames`/`checkDelivery` in `npm run test:unit`
plus the documentation contract) goes red naming the row when a frame is
missing. The tag never substitutes the pair: a narrowed set without
`desktop` **and** `mobile` needs a `viewportsReason`. Capture only the
short tag so the pair's frames keep their bytes:

```bash
npm run shots -- capture --scenario feedback-form --viewports mobile-short --label issue-2435
npm run shots -- store --out /tmp/opencode/shots/<checkout-slug>/issue-2435
```

`mobile-short` belongs to the phone class: touch emulation and a coarse
primary pointer, like `mobile` (`shots/session.ts`). The height contract
itself is guarded by the BDD short-screen probe
(`pages/feedback.page.ts`); the delivery gate guards the integrity of the
canonical record and, for frames carrying a named tag outside the pair,
also forces a re-capture after a product change (next paragraph).

**Forced recapture of named-tag frames (uwuwu#2501).** A frame is in scope
when its viewport sits outside `DEFAULT_VIEWPORTS` (desktop+mobile) and
its inventory row carries that tag — today only the five `mobile-short`
frames of `variation:feedback-form`. Capture stamps the digest of the
row's carriers into the frame's `origa-proof` chunk (`sourceDigest`,
written by the sink for scoped frames only); the delivery gate in
`npm run test:unit` recomputes it from the current tree and goes red
naming row, tag and frame — fail-closed when the digest is missing —
until the frame is recaptured with the standard capture. The digest
travels inside the PNG stamp, so it survives the frame rename of the
documentation migration (uwuwu#1844); the store gate cuts the proof chunk
out of its pixel digest, so the field moves nothing there.

Carriers of a row (`shots/source-digest.ts`): `origa_ui/src/**/*.rs` files
outside test classes containing the row's `source` token; the same files
by the `marker:` tokens of the row's `sink.shot` calls in its scenario
(prefix patterns via `matchesScreen`, a bare `*` via every shot) plus full
screen names as auxiliary tokens; the directory trees of the found files
(with the same test exclusions inside); the shared roots
`origa_ui/src/ui_components/**` and `origa_ui/src/pages/shared/**`;
platform visual inputs by the store precedent (`origa_ui/**` outside
`src`, `origa/**` outside test classes, per `is_visual_input`); and the
harness closure — the store contract's `SHARED_INPUTS` starts plus the
shots CLI, the scenario and its preset, barrel leaves unexpanded,
`*.test.ts` excluded. Inside a git tree the carrier set is intersected
with versioned files (`git ls-files --cached --others
--exclude-standard`): ignored build artifacts staged by
`origa_ui/build.rs` into `public/fonts/` are corpus content, not tree
content, and hashing them would make the digest environment-dependent.
Declared remainder, not a completeness promise: the
CDN corpus outside git (fonts, dictionaries — the store gate's remainder
too), transitive Rust component use beyond the roots, trees and platform
universe, and dynamic harness imports.

The guarantee is executor attestation in the ADR-100 sense: the gate
catches a forgotten recapture, it does not distinguish a live capture
from a formally stamped digest. Synthetic PNGs stay forbidden by
discipline, not by mechanism. A red gate names its cure:

```bash
npm run shots -- capture --scenario <scenario> --viewports <tag> --label <label>
```

Adoption order after a scratch probe: scratch edit → red → rollback →
recapture on the clean tree → green (a stamp taken against the scratch
tree goes stale the moment the scratch is rolled back).

Upload facts follow one rule: `capture` without `--upload` replaces a stale
published link in `documentation/inventory.toml` (drops it) when the new
pixels differ — the contour must not advertise a picture the repository no
longer holds. Publishing (`--upload`) writes the frame, its link and the
regenerated projection together as one `gen-inventory` step. In a proof PR
that drop is the prologue above, performed by `drop-published` and committed
before the anchor; the proof round never performs it mid-run, and plain
captures in the same PR restore the links only before the prologue.

`--run` читает печать `origa-proof` (commit/screen) из байтов PNG и сверяет её с HEAD чекаута по родству и между кадрами; поле `commit` манифеста информационное. Кадр без печати, с расходящимся sha256 или отрицательная запись (пустой `file`, маркер не установился) красный. Каждый `sink.shot(name, { marker })` обязан назвать test-id (или `css=`-селектор): синк ждёт сплеш detached и маркер видимым с порогом 0.8×min(бокс, вьюпорт), снимает с `animations: "disabled"`. Гейт не читает маркер напрямую — только отрицательную запись. Печать не защищает от перепечатки PNG; `--base-url`/dist печатают HEAD чекаута, а не снятый бандл.

`capture` checks the environment first (`shots/preflight.ts`): a missing
`cdn/fonts/`, a poisoned `dist/`, baked `TRAILBASE_URL`/`ORIGA_CDN_BASE_URL`
that disagree with the declared port trio, or an output directory inside the
repository fail the run before a pixel is written. The capture repeats the
baked-URL check against the served bundle (`shots/bundle.ts`) and writes the
values it read into the manifest — an expected URL is never a substitute for
the served one. Port matching is anchored at the digit boundary, including
the edge of a 64 KB scan chunk, so a longer port cannot pass as a prefix.
Then the Playwright
driver (`screenshots-spec/capture.spec.ts`) takes the screenshots, and the
CLI writes the captures into the documentation contour
(`end2end/documentation/features/<feature>/screenshots/`, with published
links in `inventory.toml`) and prints the markdown block for a pull
request body.

**Capture watch (uwuwu#2556).** The CLI wraps the Playwright driver in a
watch (`shots/driver-watch.ts`): stage lines with elapsed labels
(`[shots] стадия «webServer/холодная сборка»` → `«сценарии»` once the
driver's app port answers → `«манифест и публикация»` after the driver
closes), a heartbeat line when the driver has been silent for 30 s
(repeated at most every 30 s, naming elapsed time and silence age), and
an absolute budget. The budget defaults to `APP_SERVER_TIMEOUT` + 15 min
(it must not kill the cold build the hour hang-guard deliberately
allows; the heartbeat, not the budget, is the early warning) and is
overridable by `--capture-timeout-ms <ms>` or `SHOT_CAPTURE_TIMEOUT_MS`
(flag wins) — on a warm tree pass an explicit budget, e.g.
`--capture-timeout-ms 900000`. The default is absolute for the whole
driver run and does not scale with the scenario count (each scenario
carries its own hour ceiling inside the driver): a full-catalog
capture needs an explicit budget sized to the catalog. On expiry the watch names the stage,
elapsed time and silence age and stops only the driver's own process
tree (process group / `taskkill /PID … /T`); SIGINT/SIGTERM to the CLI
are forwarded to that tree the same way and the CLI exits 130/143.
When the watch itself initiated the kill (budget expiry or a
forwarded signal), it resolves only once the driver's process
group no longer exists — bounded by the grace plus 2 s, then a
loud line and onward (uwuwu#2807). The contract is group-scoped:
processes the driver tree launched `detached` (Playwright's
webServer and browser, each a leader of its own group; the
TrailBase fixture likewise) are not in the group, so neither the
group kill nor the wait reaches them — on the polite path they
die with their own groups around the driver close, on the hard
SIGKILL path they can be orphaned as before. On Windows the wait
does not exist (`taskkill` is fire-and-forget); the win32 live tests
below poll for tree death instead (origa#2632).
**Rule:** before repeating a capture, check `ps` for a live driver tree
from the previous attempt — repeating over a live tree is forbidden
(the #1865 wiki rule, now backed by the tool). A cold tree (no wasm32
debug artifacts) makes preflight warn with a warm-up command carrying
the same env pair the webServer injects.

**win32 manual check (origa#2632).** The driver is spawned as node
running the Playwright JS entry (`playwrightDriverCommand` in
`shots/driver-watch.ts`), never as a direct `.bin/playwright.cmd`
spawn — Node with the CVE-2024-27980 guard (18.20.2 / 20.12.2 /
21.7.3 / 22.0.0 and later) refuses the latter with a synchronous
`EINVAL` on win32, so capture never started there. Two live
tests in `shots/driver-watch.test.ts` are the win32 check: live on a
Windows machine, skipped there with a reason on every other
platform:
`win32 live: budget expiry kills the whole prod-form tree` and
`win32 live: forwarded SIGINT kills the whole prod-form tree to 130`.
Run them with `node --test shots/driver-watch.test.ts` in `end2end/`,
or isolated with
`node --test --test-name-pattern "win32 live" shots/driver-watch.test.ts`.
Tree death looks like: the grandchild heartbeat file stops changing,
its pid no longer exists, its port refuses connections and can be
rebound; the CLI codes are 1 on budget expiry and 130 on SIGINT. To
inspect a suspected orphaned tree use
`tasklist /FI "PID eq <pid>"` and
`Get-NetTCPConnection -LocalPort <port>`. Proven boundary, named
plainly: the SIGINT test injects a `SignalSource` and proves the
`watchDriver` contract, not a console Ctrl+C; killing the CLI itself
from outside (e.g. `TerminateProcess` via Task Manager) runs no
handlers and orphans the tree as before; and the committed tests
prove a synthetic two-node tree (driver + heartbeat grandchild), not
the real Playwright tree — the real-tree proof is a capture run
interrupted on budget expiry on win32, checked by tree and port as
above.

**Debug-WASM preset captures (origa#2808).** A build-mode capture
whose selected scenarios carry an N4-import preset (`onboarded`,
`due-corpus`, `due-words`, `due-hard-words`, `onboarded-history`,
`onboarding-summary`, `phrase-listen` — `N4_PRESET_IDS` in
`shots/presets/registry.ts`)
can hang for over an hour on the «сценарии» stage: the N4 import does
not finish in a debug WASM (incident origa#2729, preset `due-corpus`).
Preflight warns before the build, naming only the selected presets of
that class; the capture stays legal. Locally, capture preset scenarios
through release-dist instead: build the release bundle under this
checkout's derived ports, then run the harness in dist mode with that
same trio explicit (under `CI=true` the harness otherwise resolves
the canonical 1420/4000/8080 and the bundle check fails):

```bash
cd origa_ui && TRAILBASE_URL=http://localhost:<tb> ORIGA_CDN_BASE_URL=http://localhost:<cdn> trunk build --release
cd ../end2end && CI=true E2E_APP_PORT=<app> E2E_TRAILBASE_PORT=<tb> E2E_CDN_PORT=<cdn> npm run shots -- capture --scenario <id> --label <label>
```

The mismatch error itself prints the ready trio, signed
`derived-тройка этого чекаута: E2E_APP_PORT=… E2E_TRAILBASE_PORT=… E2E_CDN_PORT=…`
(the path-derived trio of this checkout, independent of `CI`), from
both surfaces: preflight and the runner's repeated baked-URL check
before the first frame.

**Do not write a new capture script.** A new screen is a new entry in the
catalog:

- `documentation/inventory.toml` — the metadata of the screen (id, title,
  route, locale, data state, feature folder). The CLI reads the generated
  projection `shots/inventory.generated.ts` without loading the browser-side
  modules; edit the TOML, then `npm run shots -- gen-inventory`.
- `shots/scenarios/<id>.ts` — the steps that reach the screen. It
  spreads its inventory descriptor and adds a `run` step.
- `shots/presets/<id>.ts` — the data state the screen is shown in (a
  fresh profile, an imported corpus, a seeded ledger). The set is open by
  design.
- `shots/scenarios/index.ts` — the map of the implementations.
- `documentation/inventory.toml` `[[states]]` — one row per page, variation and surface; a new screen needs a row before CI is green. The gate reads routes from `origa_ui/src/routes.rs`.
- `shots/examiner/model.json` — at least one examined screen per
  scenario (the Screen examiner below). Add the entry in the same
  commit: `npm run test:unit` (seconds, no browser) fails on a
  missing entry, and local `npm test` does not run that suite — the
  CI `e2e-matrix-guard` job does.

The screenshots-spec files are thin wrappers around that inventory: they
exist so a screen can also be captured by hand. Each wrapper takes the
expected CDN from `SHOT_CDN_BASE_URL` or the resolved corpus via
`expectedCdnBaseUrl()` (`shots/config.ts`) — an empty string would break the
baked-URL check before the first frame.

```bash
npx playwright test --config=playwright.screenshots.config.ts home-insights
```

The runner shares the BDD infrastructure: `global-setup.ts` starts
TrailBase in `end2end/trailbase-fixture` and sets the admin password, the
CDN is served on its derived port (8080 in CI, or the production CDN when
there is no local corpus), the app on its derived port (1420 in CI;
`trunk serve` locally, the built `origa_ui/dist` when `CI=true`). The files land in
`/tmp/opencode/shots/<checkout-slug>/<label>/`; `shots -- store` copies the whole run into
`end2end/documentation/features/<feature>/screenshots/` and is a local one-off command only — a proof PR
uses `capture --base` instead, which rewrites only changed frames. Baseline
PNGs stay in git (owner's word 26.11, uwuwu#1671 — supersedes issue #797).

The suite is run by hand for now: its infrastructure no longer depends
on the developer's machine, but the onboarding flow of a fresh profile is
not verified in a pipeline yet (ADR-066, "Not Done Here"; ADR-067). The
weekly job follows that work.

### Fixed lesson hands (`lessonSeed`)

Which view a lesson card gets is the product's lesson randomizer, and a
rare view (yesno is a few percent of the hand) is a lottery no reroll
budget can guarantee. A scenario that needs a view orders the hand: its
inventory descriptor (`documentation/inventory.toml` `[[scenarios]]`) carries

```ts
lessonSeed: {
  seed: <n>,
  expect: { kind: "<LessonKind>", withinCards: <n>, atCard?: <n> },
  note: "…",
}
```

and the scenario opens `/lesson?seed=<n>` (`pinnedLessonRoute`) — the
build runs on that seed, so desktop and mobile (different profiles) see
the same sequence of views. The walk goes on until the order and the
scenario's goals are captured, never past `withinCards`; a hand that
never dealt the order fails with `pinned lesson drifted: … re-pin` —
there are no rerolls for a pinned scenario.

- **Presets of a pinned scenario** must order the hand by data, not by
  stored-map order: `due-words`/`due-hard-words` pick the due slice by
  word text and give every due card its own review date
  (`DUE_DATE_STEP_MS`); `due-corpus` does the same by kanji. Equal dates
  fall back to card ids, which differ per profile.
- **Re-pin.** The error names the expected kind. The product changed
  what its lesson build draws; pick a new seed on one profile and write
  it into `documentation/inventory.toml` (then `gen-inventory`): open a session with the scenario's preset, keep
  the profile snapshot (`readStoredUser`), and for each candidate
  restore the snapshot (`writeStoredUser`), open `/lesson?seed=<n>` and
  walk `within` cards, logging kinds (`detectKind` gives the shared
  vocabulary). The first seed that meets `expect` and the scenario's
  goals is the new pin. An entry in `/lesson?seed=` costs about twenty
  seconds on a ready profile. Twenty candidates without a hit is a
  product change to look at, not a seed problem — report it on the task.
  `expect.atCard` is the measured 1-based number of the first card of the
  ordered kind, not a guess from the seed: keep that number when the new
  seed deals the same position, otherwise measure it again on both
  profiles and update `inventory.toml` + regenerate (`gen-inventory`) in
  the same commit.
- **What a seed fixes.** The hand of one knowledge set. Two profiles
  hold the same hand under one seed only when their cards differ in
  review dates (`due-words`, `due-hard-words`, `due-corpus` see to it).
  `phrase-listen` has no exception: its preset puts every corpus phrase
  outside the seeded pair into a future review state, so no new or due
  phrase enters the lesson tail from a profile's loaded chunks. The pair
  is the only phrase hand the builder can deal, and the scenario pins its
  position with `atCard`; the answer frame proves the pair by the full
  text of one of its two phrases.
- **`LessonKind`** lives in `shots/pin.ts`; the markers are
  `QUESTION_MARKERS` of `scenarios/review-body.ts`. A `phrase-listen`
  card carries `quiz-option-*` buttons too, so the shared detector checks
  its player inside an already matched `quiz`.

- **One walk, no budgets.** A pinned scenario walks its hand with the
  shared `walkPinnedHand` (`scenarios/lesson-view-walk.ts`) or
  `captureReviewBody` (`scenarios/review-body.ts`): both take the pin and
  the scenario's goals, and both fail as a drift instead of rerolling.
  The scenario opens the route and, where the hand has one, completes the
  acquaintance hand; the walk waits out the boot splash, calls `visit`
  (the visit acts and frames, it never advances), checks the stop rule
  and advances the card itself. A card control list of its own
  (`phrase-dash-run` rates Good, the shared list clicks Again and
  re-queues the word) is passed as `advances`, not baked into a walk.
- **The window counts steps.** A step is the question side of a card
  together with its reveal and advance; the answer side takes no step. A
  screen without a kind but with an advance control takes a step and is
  not a drift — the walk must get past it. That includes the result screen
  the walk's own advance click produced (a multi quiz: submit unmounts the
  options, the result keeps `quiz-feedback-strip` and the next button) and
  an unavailable example card. A card that was still loading its sentence
  when the step entered names no kind (the example card renders its root
  alone), and when it names itself during the visit the walk re-reads the
  kind and takes that step by the card's own controls — never by the
  kindless pair. A writing card reveals by drawing strokes,
  has no advance control, and ends the walk. Scenarios that drive their own
  loop (`lesson-phrase-listen`, `lesson-example-recall`) count cards, not
  steps: `atCard` is a 1-based card number.
- **Drift, not reroll.** Every frame a pinned scenario promises is a goal:
  a frame whose marker does not settle leaves the goal open, and the run
  ends with `pinned lesson drifted: scenario goals […]` naming the
  procedure. A lost click or a missing control is never a reroll.
- **Acquaintance pins are seed-only.** The acquaintance hand has its
  own derived streams off the lesson seed (in `lesson_seed.rs`,
  domain-separated from the lesson stream so the pins above do not
  shift): one stream for hand selection and training rotation, a
  second for the audio-front coin. A scenario that needs a fixed
  acquaintance card carries a seed-only pin — `expect` absent,
  `acquaintance: { grammarCardId }` present:

  ```ts
  lessonSeed: {
    seed: <n>,
    acquaintance: { grammarCardId: "<card id>" },
    note: "…",
  }
  ```

  The scenario asserts the pinned card on the stage containers
  (`data-card-id` of `acquaintance-slide` in the presentation, of
  `acquaintance-training` in the training) before any frame — a
  foreign card is a drift, never a silent substitution. The walks
  refuse seed-only pins loudly (`requiredExpect`, `shouldStopWalk`):
  acquaintance slides are not lesson kinds. Choosing the seed: the
  first seed from 1 up whose FIRST grammar card in the presentation
  and in the training is the pinned card, on both profiles — the
  assert errors name the card actually dealt, so a miss reads the
  dealt card and either flips the pin to it (same seed, training
  check) or moves to the next seed. Twenty candidates without a hit
  is a product change — report it on the task. Changing the stream
  domain constants in `lesson_seed.rs` re-pins every acquaintance
  scenario the same way.

- **The example audio mode is told by the DOM**: the text question side
  renders `span.furigana-text` (`ExampleRubyText`), the audio mode renders
  the listen copy alone. A locale copy is not a discriminator.

### Screen examiner (`--examine`, pre-release manual testing)

`capture --examine` sends every captured screen through a local d3
decision model (Ollama, `/v1/systemone`): the model answers typed
yes/no questions about static visual defects (layout overlap, clipping,
tofu glyphs, brand fonts, empty states) with probabilities. Behavior,
hover and flow defects are out of scope — the examiner sees a still
screenshot.

```bash
cd end2end
OLLAMA_URL=http://localhost:11434 npm run shots -- capture --scenario home --label rc-0.7.1 --examine
npm run shots -- capture --scenario home --label rc-0.7.1 --examine --upload --file-issues
npm run exam:canary   # proves the examiner catches defects on a live screen (manual only)
npm run shots -- exam-static --canary-only   # static canary fixtures, no live page
```

**Static contour** (`exam-static`, task #2097; local/manual since 2026-12-17 — removed from CI by owner order, uwuwu#2647): the committed documentation
frames (`end2end/documentation/`) are examined without a live page — the
sha256 pin of each frame entry is verified against the PNG bytes first, the
model state carries route/locale/viewport instead of a DOM snapshot, and
the same `questionsForScreen`/`askD3`/`mapVerdicts` contracts produce the
same records (`shots/examiner/static.ts`, tiers in `shots/examiner/tiers.ts`:
hard = text-overlap at threshold + margin (0.15), unanswered questions,
model errors; broken-state/tofu-glyphs/card-has-japanese and choice
mismatches are soft-only at any p until a canary proves their sensitivity
— slice-0 calibration, task #2097). The canary fallback asserts the
fixture manifest expectations (mutation flagged by its question, clean
control unflagged), never the tier predicate. The examiner is LOCAL-ONLY since 2026-12-17: the owner ordered it out
of CI (PR job in `ci.yml` and `examiner-nightly.yml` removed, uwuwu#2647 —
CPU-runner inference time-outs made the gate cost ~4 runner-hours per
push). Entry points now: the live `capture --examine` and the static
exam (`exam-static`, incl. the canary fixtures in
`shots/examiner/canary-fixtures/`, regenerated by its `generate.ts`) —
both manual, unchanged. The `model.test.ts` catalog invariant still
runs in `test:unit` (e2e-matrix-guard), so a new scenario without an
examined screen still reds CI — as a unit test, not a model call.

- `shots/examiner/model.json` — the test model (which screens get
  examined). Committed: the knowledge is versioned next to the code
  (ADR-088). At runtime (`--examine`) a screen absent from the model
  is skipped, not an error. The catalog-level invariant points the
  other way: every scenario of `documentation/inventory.toml` must name at least
  one examined screen. `model.test.ts` fails the unit suite
  (`npm run test:unit`) on a new scenario without one — the
  `e2e-matrix-guard` CI job goes red and the CI Gate fails with it.
  A new scenario therefore ships as an `inventory.toml` `[[scenarios]]` row (+ `gen-inventory`) +
  `scenarios/<id>.ts` + the model entry, in one commit.
- `shots/examiner/questions.ts` — the defect checklist (clear distinct
  criteria matter: the model only answers what it is asked).
- Traces: `exam.<scenario>.jsonl` + `exam-report.md` next to the
  captures (outside the repo). A finding is a probability, not a
  verdict — every flag needs manual triage.
- `--file-issues` requires `--upload` (an issue needs public evidence);
  dedup by `fingerprint:` line, label `ai-manual-test`.
- Runtime failures of the model are recorded per screen and fail the
  run loudly; the captures themselves survive.
- The canary (`screenshots-spec/exam-canary.spec.ts`) injects synthetic
  defects into the live home screen and must catch each one in two
  consecutive passes, with the clean screen staying unflagged. The
  measured blind spots of the current d3 builds (clipping, misalignment,
  typeface) are documented in the spec header and in
  `questions.ts` — those questions stay out of the committed screen
  model until a model or formulation clears its canary. It is NOT part
  of `npm test` or the CI matrix — it needs the live app; the static
  canary fixtures above are its local counterpart.

## Test Users

| User | Email | Password | Purpose |
|------|-------|----------|---------|
| Admin | `admin@localhost` | `secret` | API operations, user management |
| Manual test | `uwuwu@uwuwu.net` | `uwuwu` | Manual UI testing (pre-created) |
| E2E auto-created | `e2e-<ts>-<rand>@origa.local` | `e2e-test-password-123` | Created/deleted per test |

E2E tests use `setupTestUser()` (in `helpers/auth.ts`) which creates a fresh user via admin API before each test and cleans up after.

## Page Object Pattern

All tests **must** use Page Objects from `pages/`. Select via `[data-testid="..."]` only — never CSS classes or text.

```typescript
import { Page } from '@playwright/test';
import { TestUser } from '../config';
export class LoginPage {
  constructor(private page: Page) {}
  async login(user: TestUser) {
    await this.page.fill('[data-testid="username"]', user.username);
    await this.page.fill('[data-testid="password"]', user.password);
    await this.page.click('[data-testid="login-button"]');
  }
}
```

## BDD Tests (Gherkin)

Complex multi-step user journeys can be described in Russian Gherkin `.feature` files under `bdd/features/`. Step definitions live in `bdd/steps/` and reuse Page Objects.

### When to use Gherkin vs native Playwright

**Everything lives in Gherkin.** Native `.spec.ts` files were decommissioned
(the last three were migrated in the #445 cleanup): multi-step journeys,
single-page DOM checks and technical regressions are all `.feature` scenarios.
Technical mechanisms that don't read well as Gherkin (route gates, request
aborts, bounded click loops) live in `helpers/` and are invoked from steps.

### Pipeline

1. Write `.feature` file in `bdd/features/` (Russian, `# language: ru`).
2. Write step definitions in `bdd/steps/` — import `{ Given, When, Then }` from `bdd/fixtures.ts`.
3. Run `npm run bdd:gen` to generate Playwright tests into `.features-gen/`.
4. Run `npm run test:bdd` (or `npx playwright test --project=bdd`).

**Before `npm test` (all projects)**: run `npm run bdd:gen` first — the BDD project expects generated files in `.features-gen/`.

### Conventions

- `.feature` language: Russian (`# language: ru`). Keywords: `Функция`, `Сценарий`, `Допустим` (Given), `Когда` (When), `Тогда` (Then), `И` (And).
- Domain terms in steps must match [`origa/docs/glossary.md`](../origa/docs/glossary.md).
- Step definitions reuse Page Objects from `pages/`. Do not use raw selectors in steps.
- The BDD fixture (`bdd/fixtures.ts`) provides an authenticated `page` bound to the per-test `testUser` account (fresh e2e user, auto-cleanup).
- **When = action, Then = assertion.** Don't hide assertions in When steps. The `.feature` reader sees what's verified in the Then line.
- **Migration fidelity.** When converting `.spec.ts` → `.feature`, ALL original assertions must be preserved. Self-check against source.
- **Dead step detection.** After removing a step from `.feature`, grep for unconsumed definitions in `bdd/steps/`. `bddgen`/ESLint do NOT catch orphans.
- **Shared helpers.** Reusable test logic lives in `helpers/`. Both `.spec.ts` and `bdd/steps/*.ts` import from there — single source of truth.

## Rules

- Headless by default; use `:headed` / `:ui` scripts for debugging
- `async/await` everywhere — no raw Promises or `.then()`
- Web-first assertions: `await expect(locator).toBeVisible()`
- Tags: `test('name @smoke @critical', ...)`
- Run `npm run typecheck` before committing — ESLint does NOT catch undefined references in TypeScript. Only `tsc --noEmit` catches missing imports.
- `page.evaluate` / `locator.evaluate` callbacks are serialized into the page: keep them self-contained and pass everything as an argument. A closure over module scope fails only at runtime (`ReferenceError`) — `tsc`, ESLint, `qlty` and the step unit tests stay silent. Working sample: `bundle_download.steps.ts` (`CDN_CACHE_NAME` as the second argument).
- `import type` for type-only imports in `shots/**` and `scripts/shots.ts` — the tool runs under Node's type stripping as well as under Playwright, and type stripping does NOT remove a type-only import (it becomes a runtime "does not provide an export named" error that `tsc` stays silent about). ESLint enforces it in that zone.
- Native `*.spec.ts` files are the norm for the screenshot scenarios: they produce artifacts instead of asserting behaviour, so the "everything lives in Gherkin" rule of the BDD suite does not apply to them.
- The scenarios of `shots/` select by `data-testid` — the same rule as the page objects. A raw CSS selector is allowed only where the markup has no marker (a tag inside a card, a checkbox of a drawer), and the reason is a comment next to it.
- Authenticated contexts are seeded, not logged in through the UI: fixtures and scenarios use `apiLogin` (`helpers/auth.ts`). `uiLogin` remains only where the login form itself is the tested behaviour (auth.feature, the relay scenario of onboarding_scoring) and in the manual tools (shots) — grep the consumers before adding a new `uiLogin` call.
