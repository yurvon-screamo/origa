# AGENTS.md: Origa

Origa is a Japanese learning app: FSRS scheduling, OCR, speech-to-text, tokenization. Repository: <https://github.com/yurvon-screamo/origa>.

Read this file first. Each crate directory adds its own rules in its `AGENTS.md`: `origa/`, `origa_ui/`, `origa_landing/`, `end2end/`.

## Stack

| Layer | Technology |
| --- | --- |
| Workspace | Rust 2024 edition, app id `net.uwuwu.origa` |
| Core | `origa/`: domain, use cases, traits |
| Frontend | `origa_ui/`: Leptos 0.8, CSR, WASM, built with trunk |
| Landing | `origa_landing/`: Leptos 0.8 SSR on Axum |
| Desktop and mobile | `tauri/`: Tauri v2 (Windows, Linux, macOS, Android, iOS) |
| E2E and screenshots | `end2end/`: Playwright, TypeScript |
| Client storage | IndexedDB and OPFS (`idb`); `rusqlite` for the Anki import |
| CDN | Tigris (S3-compatible): production bucket `origa-content` on `s3.origa.jp`, dev bucket `dev-origa-content` at its default Tigris address (agents + CI); the old bucket `origa` behind CloudFront for `s3.origa.uwuwu.net` |

Key dependencies: `rs-fsrs`, `lindera` with SudachiDict, `ort` with NDLOCR-Lite (OCR) and Whisper (STT), `serde`/`bincode`/`rkyv`, `leptos_router`, `leptos-use`, `leptos_i18n`, `sha2`/`hmac` (TrailBase auth), `tracing`.

## Repository layout

```text
origa/                  core: domain, use cases, traits, OCR, STT, dictionaries
origa_ui/               Leptos CSR frontend (WASM)
origa_landing/          SSR landing site (Leptos + Axum)
tauri/                  Tauri desktop and mobile app
tauri-plugin-aswebauth/ vendored Tauri plugin
end2end/                Playwright E2E, screenshot tool, documentation contour
utils/                  Rust CLI for corpus and CDN data
scripts/                Python: CDN deploy, corpus processing, dev guards, contracts
translator/             local translation inference (Python)
tts/                    TTS audio generation and ASR gate scripts (Python)
docs/                   ADRs (a subset), marketing, media registry, store screenshots
marketing/              marketing agent workspace; its docs are in docs/marketing/
infra/                  CloudFront distributions, Bunny DNS script
trailbase-fixture/      TrailBase app fixture for the local backend
```

## Local corpus

The CDN content (dictionaries, grammar, kanji art, the OCR model, phrases, pitch accents, the well-known set, fonts) is machine-local state outside the repository.

- **Resolution**, one contract in `origa/src/corpus.rs`: `$ORIGA_CDN_DIR`, else `~/origa-cdn`. `origa_ui/build.rs`, the `utils` CLI, `scripts/deploy_cdn.py` and the e2e harness repeat the rule: keep them in sync.
- **Seed once per machine.** Move the corpus from an old checkout (`mv <checkout>/cdn ~/origa-cdn`) or seed it with the materializer: `python scripts/materialize_cdn_corpus.py --dry-run` prints the drift against the **dev** manifest (the default target since uwuwu #3578; a production snapshot is `ORIGA_CDN_TARGET=prod python scripts/materialize_cdn_corpus.py`) and verifies every versioned file by sha256; without `--dry-run` the same command fetches what is missing or different. Every checkout and worktree on the machine shares the corpus.
- **Drift check.** The materializer is the drift tool (against the dev manifest by default). `deploy_cdn.py --dry-run` does not download the target manifest, so its plan lists every versioned file as changed; that count is the corpus size, not a drift.
- **Without the corpus** the tests that need it exit early with `[skip] ... local corpus not found at <path>` (one line per process, visible with `--nocapture`). A present but unreadable file panics.
- **In CI** the corpus is the `cdn-download` artifact, resolved through the workflow env `ORIGA_CDN_DIR`. A missing corpus or a drifted pin fails the build (`origa::corpus::corpus_available`, `corpus_pin_matches`): green means checked. An empty `CI` variable counts as unset (ADR-024).
- `origa_ui/build.rs` builds without the fonts: an empty font registry and a `cargo:warning`.

## Local dev

The local contour never talks to the production TrailBase (`app.origa.uwuwu.net`). The production CDN (`s3.origa.jp`; `s3.origa.uwuwu.net` is the soft fallback for older releases) is read-only and remains the runtime content source baked into local builds; the corpus materializer and all deploy scripts default to the **dev** bucket (see CDN / S3).

Set before any build:

```bash
export ORIGA_CDN_BASE_URL="https://s3.origa.jp"   # required
export TRAILBASE_URL="http://127.0.0.1:4000"             # required for local builds
```

Without `TRAILBASE_URL` the build scripts bake the production backend into the binary (ADR-020, ADR-023). For `origa_landing` also set `ORIGA_APP_BASE_URL="https://app.origa.uwuwu.net"` (see `origa_landing/AGENTS.md`).

Canonical commands on Linux. The `make` targets run the fail-closed environment guards of `scripts/dev-guards.sh` first.

```bash
make env-check          # environment report with remedies
make check              # guards, cargo fmt --check, cargo clippy
make test               # guards and cargo test --workspace
make serve-ui           # trunk serve for origa_ui
make serve-landing      # cargo run --bin origa_landing
make dist               # guarded trunk build --release (the e2e dist build)
make tauri-dev          # desktop app with a loopback TrailBase
make e2e ARGS="..."     # cd end2end && npm test -- <args>
make shots ARGS="..."   # cd end2end && npm run shots -- <args>
make css-landing        # just css in origa_landing
```

On Windows and macOS set `TRAILBASE_URL` yourself, then run `cd tauri && cargo tauri dev`. A direct `trunk serve`, `trunk build --release` or `cargo tauri dev` without the env bakes production silently: use the `make` targets.

Plain Rust commands:

Agent sessions export `NO_COLOR=1`. The pinned `trunk` 0.21.14 reads it as the value of `--no-color` and accepts only `true` or `false`, so `trunk serve` and `trunk build` fail on the first line. Run them as `env -u NO_COLOR trunk …`. The E2E and screenshot harness removes the variable itself.

```bash
cargo test --workspace
cargo test -p origa -- --nocapture
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p origa_ui --target wasm32-unknown-unknown --all-targets --features csr -- -D warnings
cargo clippy -p origa_landing --features ssr --all-targets -- -D warnings
cargo fmt --check && cargo fmt
```

CI runs clippy in these three contours: the workspace default, the `wasm32`
build of `origa_ui` with the `csr` feature, and the `ssr` build of
`origa_landing`. Run all three before a commit; the default contour alone is
not the `Lint` job.

Tests use `rstest` for parameterized cases. Lint configuration: `.rustfmt.toml` (`max_width = 100`), `clippy.toml` (`cognitive-complexity-threshold = 25`), `.cargo/config.toml` (wasm32 flags, test runner budget).

### Python tests

```bash
uv sync --frozen --project scripts
uv run --project scripts pytest scripts/tests
```

`uv run --frozen --project scripts pytest scripts/tests` does the same in one line: it syncs the environment from the lock file and never touches `uv.lock`.

The dependencies (`pytest`, `xlrd`, `boto3` and the rest) are declared in `scripts/pyproject.toml` and locked in `scripts/uv.lock`. The system python has no `pytest`, and `uv run --with pytest` without the project fails at collection because the other dependencies are missing.

`scripts/tests` covers the tooling of `scripts/` and the guards of `.github/scripts/`. The CI job `run_python_tests` runs the same command and adds one more module (`translator/scripts/test_judge_calibration.py`); the test list is in `.github/workflows/ci.yml`.

### Backend tests with a database (origa_backend)

CI does not run them. `ci.yml` has no Postgres service and no `ORIGA_TEST_DATABASE_URL`, so every `origa_backend` test that needs the database exits with `[skip]` there. A `[skip]` in CI is not a check.

Before a report that claims the backend is tested, run these tests locally against a fresh Postgres and name the result (command and outcome):

```bash
docker run -d --name origa-backend-pg -p 54329:5432 -e POSTGRES_USER=origa -e POSTGRES_PASSWORD=origa -e POSTGRES_DB=origa postgres:16
export ORIGA_TEST_DATABASE_URL=postgres://origa:origa@127.0.0.1:54329/origa
cargo test -p origa_backend
```

A fresh database for the run: drop and recreate the container, or the database, so an earlier run cannot vouch for this one. `cargo test --workspace` alone proves nothing about the backend store, the OAuth flow or the MCP tools over a database.

### Android dev (emulator)

The debug WASM bundle is too large for the Android WebView heap (`OutOfMemoryError` in `RustWebViewClient.shouldInterceptRequest`, tauri-apps/tauri#13554). Always use the `wasm-dev` profile (root `Cargo.toml`: debug symbols stripped, `opt-level = 1`).

```bash
export ORIGA_CDN_BASE_URL="https://s3.origa.jp"
export TRUNK_BUILD_CARGO_PROFILE=wasm-dev
cd tauri && cargo tauri android dev
```

- The emulator host `10.0.2.2` does not pass the loopback guard: a debug APK without `TRAILBASE_URL` bakes production.
- **JNI context (ADR-063).** `JNI_OnLoad` in `tauri/src/android_context.rs` only captures the JavaVM and never publishes into `ndk-context` at load time. Publication has exactly one owner per tao generation: the tao ≥ 0.37 glue publishes in its `ndk_glue::onCreate`; `ensure_initialized()` (first call in `run()`) is the fallback for glue that does not publish and calls `initialize_android_context` only when a probe shows nobody has published yet. Do not read `ndk_context` before `ensure_initialized()` and do not add a second publisher: `ndk-context` panics on a repeated publication.
- Smoke test of an APK: `tauri/scripts/android_smoke.sh <apk>` (the CI job `android-smoke` runs it; success markers are in logcat).

## Build-time environment variables

The `build.rs` of each crate reads them and bakes them into the binary. An empty value counts as unset (ADR-024).

| Variable | Crates | Meaning |
| --- | --- | --- |
| `ORIGA_CDN_BASE_URL` | `origa_ui`, `tauri` | CDN origin. Required. |
| `TRAILBASE_URL` | `origa_ui`, `tauri` | API origin. Required for local builds; the default is production. |
| `ORIGA_APP_BASE_URL` | `origa_landing` | Links to the app. Required: `build.rs` panics without it. |
| `ORIGA_LANDING_BASE_URL` | `origa_landing`, `tauri` | Landing origin. Default `https://origa.jp`. |
| `ORIGA_CDN_DIR` | `origa`, `origa_ui` | Local corpus root, see Local corpus. |
| `ORIGA_CDN_TARGET` | scripts | `dev` (default) or `prod` target bucket for the CDN scripts; `prod` reads are explicit, `prod` writes also need `ORIGA_CDN_PROD_OK=1`. |
| `ORIGA_CDN_BUCKET` | scripts | Explicit bucket override; wins over `ORIGA_CDN_TARGET`. `origa` is the old-account bucket. |
| `ORIGA_CDN_PROFILE` | scripts, shots | AWS profile fallback (owner laptop); no profile is assumed when unset. |
| `ORIGA_VERSION`, `ORIGA_COMMIT`, `ORIGA_BUILD_DATE` | `origa_ui`, `origa_landing`, `tauri` | Version stamp. |
| `ORIGA_CDN_REGION`, `ORIGA_PUBLIC_BASE_URL` | `origa_ui` | Optional overrides. |
| `ORIGA_APP_STORE` | `tauri` | `1` for a store build: the updater is compiled out. |
| `TAURI_CONFIG`, `TAURI_SIGNING_PRIVATE_KEY` | `tauri` | Tauri build configuration and updater signing key. |
| `SENTRY_DSN`, `SENTRY_ENVIRONMENT` | `origa_ui`, `tauri` | Sentry (ADR-036). An empty DSN disables it. |
| `UMAMI_WEBSITE_ID`, `UMAMI_DISABLED` | `origa_ui` | Analytics (ADR-054). `UMAMI_DISABLED=1` compiles the tracker out. |

## CDN / S3

Content is deployed to Tigris (S3-compatible, endpoint `https://t3.storage.dev`) across two buckets (uwuwu #3578). **Production** `origa-content` is served at `https://s3.origa.jp` through its own Tigris custom domain and certificate (2026-12-30; no CloudFront, no ACM) and is written **only** by the CI promotion job (`scripts/promote_cdn.py` via `.github/workflows/_promote-cdn.yml`) on stable/prerelease tags. **Dev** `dev-origa-content` is served at its default Tigris address `https://dev-origa-content.t3.tigrisbucket.io` (no custom DNS, no Bunny geo-split) and is the default target of every agent-facing script (`deploy_cdn.py`, `publish_media.py`, `refresh_cache_control.py`, `tts/deploy_counter_audio.py`, the corpus materializer, the shots upload): `ORIGA_CDN_TARGET=dev|prod` selects, `ORIGA_CDN_BUCKET` overrides, and a production *write* additionally refuses to run without `ORIGA_CDN_TARGET=prod` plus `ORIGA_CDN_PROD_OK=1`. CI (PR runs, seeding, weekly quality) reads the dev bucket via `vars.ORIGA_CDN_DEV_BASE_URL`; release builds keep baking production via `vars.ORIGA_CDN_BASE_URL`. The bucket `origa` of the lost Tigris account keeps the old name `https://s3.origa.uwuwu.net` behind CloudFront (ADR-058) for older releases and stays reachable only through the explicit `ORIGA_CDN_BUCKET=origa`. Dev bucket CORS + public-read configuration lives in `infra/tigris-dev/` (apply/probe: `scripts/apply_dev_bucket_config.py`). `build.rs` bakes the URL, the main name is `s3.origa.jp`. Trait: `origa/src/traits/cdn_provider.rs`. Implementation: `origa_ui/src/repository/cdn_provider.rs`.

**Promotion and rollback.** On a tag, before any artifact build, the promotion job verifies the tag's three lists against dev (client manifest keys+hashes, the `sync-manifest.json` a full deploy wrote to dev, the media registry), copies what production lacks, archives the client manifest as `manifests/<tag>.json` and writes `manifest.json` last; a mismatch reddens the release before artifacts and leaves production untouched. An **rc tag promotes content to production for all users**, not only testers. Rollback: dispatch `_promote-cdn.yml` with `rollback_tag` (an archive tag, `pre-cutover` for the first release).

**Credentials.** Agents authenticate with the dev key from the uwuwu secrets (project `origa`: `export AWS_ACCESS_KEY_ID=$TIGRIS_ACCESS_KEY_ID AWS_SECRET_ACCESS_KEY=$TIGRIS_SECRET_ACCESS_KEY` for one deploy); `ORIGA_CDN_PROFILE=<profile>` in `~/.aws/credentials` is the owner-laptop fallback, and with neither route the scripts fail loud (there is no default profile). Production keys exist only as the GitHub secrets `CDN_PROD_ACCESS_KEY_ID` / `CDN_PROD_SECRET_ACCESS_KEY`, used solely by the promotion job. The `origa` profile belongs to the retired Railway bucket: do not use it.

**Cache policy** (`scripts/_cdn_cache.py`, applied by `deploy_cdn.py`):

| Class | `Cache-Control` | Content |
| --- | --- | --- |
| Truly static | `public, max-age=31536000, immutable` | ML models, kanji art, recorded audio, the lindera dictionary, fonts |
| Release-updated | `public, max-age=300, must-revalidate` | Content JSON: grammar, phrases, dictionary chunks, pitch accents, the well-known set |
| Always fresh | `no-cache` | `manifest.json`, `sync-manifest.json` |

`immutable` is for truly static files only. Content JSON changes every release; a year-long edge cache on it keeps the old data until someone flushes the cache by hand (the PR #182 class). A path that matches no rule gets release-updated.

**Pre-parsed blobs.** `dictionaries/JmdictFurigana.rkyv` and `dictionary/vocabulary.rkyv` are built by `cargo run -p utils -- build-cdn-rkyv`. `deploy_cdn.py` regenerates them (step 0.5) and fails when a blob is older than its source. `manifest.json` carries the SHA-256 hashes of the versioned files; the client uses it to detect updates.

**Release order: deploy to dev from a master checkout before tagging (owner control), then the tag's promotion job carries the content to production before the artifacts.** E2E in CI downloads the blobs from dev (`end2end/cdn-manifest.txt`); the clients tolerate a short mismatch in either direction. Price of the dev corpus: a branch deploy to dev reddens other PRs on the corpus pins until that branch merges (rerun after the merge).

### Corpus tests and the deploy window

`near_miss_coverage`, `grammar_regression_checks` and `grammar_migration::merge_twins` compare the production `grammar_v3.json` with pins in the code, so a corpus deploy is followed by a fixture PR.

- Grammar pin: `origa/tests/fixtures/cdn_grammar_v3.sha256` (sha256sum format). Locally a drift prints `[skip] ... corpus drift`; in CI it fails with the seen and the expected hash. The fixture PR bumps the pin together with the content pins.
- Word key pin: `origa/tests/fixtures/word_identity_corpus.sha256` (the `dictionary/` chunks, `kanji.json`, JmdictFurigana, SudachiDict). Without the bump the contract test `word_identity_table_contract` skips locally and fails in CI.
- After rebuilding both blobs and bumping the pin, run `cargo test -p utils --test grammar_precompute_readings -- --nocapture` and confirm that `delivered_grammar_blob_renders_anchor_readings_in_hiragana` ran without a `[skip]` marker. Before the bump the drift guard skips the blob asserts, so a green run proves nothing.
- When the anchor readings disagree, flip `ANCHORS` and the delivered-blob expectation in the same PR (the comment above `assert_anchor_readings` in `utils/tests/grammar_precompute_readings.rs` names the shared constant).

Background: the wiki doc «Origa: пин-гейт корпус-тестов грамматики» and ADR-080, ADR-098.

**Rebuilding the word alias table** `origa/src/domain/knowledge/word_identity_aliases.rs` (manual procedure):

1. Bump `word_identity_corpus.sha256` to the new production snapshot.
2. Print the table: `WORD_ALIASES_PRINT=1 cargo test -p utils --test word_identity_table_contract -- --nocapture`. The output has paste-ready lines `("variant", "canonical"),` and a candidate list `"variant",`.
3. Check the verdicts against the corpus glosses, write both lists (the stop list and the curated exceptions) into the source header, and print again: the blocks must match the source.
4. Confirm the contract test ran without `[skip]`. Green with the marker means the table was not checked.

The admission rules (`#1759`, `A`, `B`, `T`, `R`) and the curated exceptions are documented in the header of the table file; the numbers are in ADR-095.

### CDN operations

```bash
python scripts/deploy_cdn.py --dry-run      # plan: the uploads and the Cache-Control of each file
python scripts/deploy_cdn.py                # manifest and incremental deploy
python scripts/deploy_cdn.py --paths <prefix-or-key>   # upload a subset with its Cache-Control class, no manifest publish
python scripts/deploy_cdn.py --expect-only <prefixes>  # refuse when the changed set escapes the listed prefixes
python scripts/refresh_cache_control.py --dry-run   # dev bucket by default; ORIGA_CDN_TARGET=prod for production
python scripts/refresh_cache_control.py     # rewrites Cache-Control on existing objects; idempotent
python scripts/promote_cdn.py                 # verify dev against the tag lists (read-only)
python scripts/promote_cdn.py --apply --tag vX.Y.Z   # promote (CI promotion job; needs CDN_PROD_* secrets)
python scripts/promote_cdn.py --rollback <tag>       # republish manifests/<tag>.json (dispatch in CI)
python scripts/apply_dev_bucket_config.py --probe    # anonymous CORS/read probe of the dev bucket
```

Runbooks in the uwuwu wiki: «Ранбуки/CDN S3∕Tigris Operations», «Ранбуки/CDN Deploy from Non-Origin Machine». DNS and the RF delivery branch: «Деплоймент», ADR-046, ADR-061, ADR-072.

### Store and marketing media

Store screenshots, Play feature graphics and ad creatives live in the CDN under `media/**`, not in the repository. Registry: `docs/media/store-assets.json` (key, hash, origin, `personalData` flag). Zone map: `docs/media/README.md`. Decision: ADR-068.

```bash
python scripts/publish_media.py --dry-run      # plan: keys, sizes, flags
python scripts/publish_media.py                # upload and registry update
python scripts/publish_media.py --verify       # registry against the CDN, no credentials
python scripts/publish_media.py --source store-assets/<dir> --prefix media/<channel> --kind <kind> --channel <channel>
```

A binary never goes into git: put a new asset into `store-assets/` (gitignored) and publish it. Keys are content-addressed, so the same bytes keep the same URL.

### Microsoft Store (MSIX)

Store distribution is an MSIX package that the Store signs and hosts (ADR-042). `tauri/scripts/build-msix.ps1` is the single build source: the store build with `ORIGA_APP_STORE=1`, staging, MakeAppx and a temporary self-signed certificate. CI builds it in the job `build-windows-store` (`.github/workflows/_build-windows-store.yml`) on stable tags and through `workflow_dispatch` with `force_store_msix`.

Local smoke build and install:

```powershell
cd tauri; ./scripts/build-msix.ps1 -Version 0.7.0
# import target/msix/Origa.msix.pfx into Cert:\CurrentUser\Trusted People (password in .password.txt)
Add-AppxPackage -Path target/msix/Origa_0.7.0_x64.msix
```

A resubmit needs a version bump. Details: ADR-042 and the wiki runbook «Ранбуки/Release Runbook».

## UI screenshots

An agent captures through a release dist: build it under the derived ports of the checkout, then `SHOT_SERVE=dist npm run shots -- capture …` (the debug `trunk serve` build hangs for over an hour on the N4-import presets). Frames go in a push of their own: a push of only frames, the proof and the inventory runs no E2E leg.

A change in a capture input is a screenshot change too, and the PR needs a proof file. Capture inputs are wider than `origa/src/**`:

- `origa/**` and `origa_ui/**`, minus the non-visual exceptions (paths with `/tests/`, test fixtures, docs, Docker and lint configs) — the lists live in `scripts/_store_screenshots_contract.py` and `end2end/shots/source-carriers.ts`;
- the harness: `end2end/shots/**`, `end2end/pages/**`, `end2end/helpers/**`, the scenario, preset and inventory files.

Such a change moves the source digest of the `feedback-form mobile-short` frames. Of the harness files only `SHARED_INPUTS` of `scripts/_store_screenshots_contract.py` move every store slot; the other harness files (`end2end/pages/**`, `end2end/helpers/**`, scenarios, presets) move only the slots that import them — take the slot list from the shots report. The plan of such a task carries a proof round and the recapture; the line «no screenshots» is false for it. Edits made after a proof round (Low fixes, a merge of master) start a new round: batch them into one proof where you can.

One tool takes every UI screenshot: `end2end/shots/` (ADR-067). Do not write a capture script of your own: a new screen is a row in `end2end/documentation/inventory.toml` plus a scenario, a preset and an examiner entry. The commands, the proof rounds of a PR and the pinning rules are in `end2end/AGENTS.md`. The store gate contract is in `docs/store-screenshots/README.md`. Baseline PNGs are committed under `end2end/documentation/features/<feature>/screenshots/`.

## CI/CD

Workflows: `ci.yml` (lint, tests, e2e, builds, the required `CI Gate` check), `docker.yml` (two images to GHCR, Railway deploy), `tauri.yml` (desktop and mobile release builds, store uploads), `codeql.yml`, `documentation.yml`, `weekly-quality.yml`, `cleanup-cache.yml`, `seed-cache.yml`, and the reusable `_build-*.yml` and `_upload-*.yml`.

- **Pull requests are filtered by component.** The `changes` job turns the changed paths into `run_*` flags; a job runs when its flag is true. The invariants of that filtering are written in the header of `ci.yml`; the scripts in `.github/scripts/` (`check_lightweight_delta.py`, `check_gate_completeness.py`, `check_filtered_needs.py`) enforce them mechanically. Read the header before you add a job.
- **`docs-hygiene` runs on every PR** and rejects process artifacts in the tree: worklogs, plans, handoffs, audit dumps, stale backups, dated one-off snapshots. Their home is the task body and the wiki.
- **Every push to master runs the full matrix.**
- **Release:** a `v*.*.*` tag on master (channels: ADR-025). Targets: Windows x86_64 (NSIS, MSIX), Linux x86_64 (`.deb`, `.rpm`), macOS, Android (AAB), iOS.

## Boundaries

### ALWAYS

- `cargo clippy` in all three CI contours (see «Plain Rust commands»), `cargo fmt` and `cargo test --workspace` before a commit.
- `ORIGA_CDN_BASE_URL` set before any build; `TRAILBASE_URL` set before a local build.
- Commits in English. Branch `master`. Tags `v*.*.*` for releases.

### ASK FIRST

- `Cargo.toml` workspace dependencies, `.github/workflows/`, `origa/src/domain/`, linter configs.

### NEVER

- A commit without tests. `unwrap()` or `expect()` in production, enforced by the workspace `clippy::unwrap_used` / `clippy::expect_used` deny lints (`clippy.toml` exempts only `#[test]` bodies; helpers outside them carry a reasoned module-level `allow`). `#[async_trait]`. `#[allow(dead_code)]`.
- `println!` or `console.log` in production. Removing tests.
- Fonts other than Cormorant Garamond (headings), Noto Sans (body), IBM Plex Mono (code and technical data). Roles: `DESIGN.md`.
- `border-radius` on the main UI. `box-shadow` with blur: hard offset shadows only.
- Process artifacts in the repository: worklogs, plans, handoffs, audit dumps, stale backups, one-off snapshots. Their home is the task body and the wiki (gate `docs-hygiene` in `ci.yml`).

## Browser compatibility

Target: Baseline Widely available (a feature is interoperable in all engines for 30 months or longer). The Tauri webviews (WKWebView, WebView2, webkitgtk) share the frame. A new Web API or CSS feature needs a fallback or a clean degradation on engines outside the target. Reference: <https://web.dev/baseline>.

## Marketing and SEO (`docs/marketing/`)

Entry point: `docs/marketing/README.md`. Demand by locale: `docs/marketing/research/2026-09-16-keyword-research.md`. Master strategy: `docs/marketing/strategies/origa-seo.md`.

Research files are named `YYYY-MM-DD-topic.md`. An outdated file is not deleted: it gets a `⚠️ Superseded` banner and a link to its successor. Keys and credentials never go into the repository (the Bing Webmaster key is in the uwuwu wiki).

## Landing documentation (`/docs/*`)

The `/docs` section of the landing is markdown-driven, like the blog. Content: `origa_landing/content/docs/<locale>/*.md` for the locales `en`, `ru`, `ko`, `vi`, `ja`. The landing is the only LLM-facing surface of Origa (crawler bots do not read GitHub for Japanese queries), so accuracy matters.

Tone rules:

- No pricing, open source, license or BSL. No superlatives. No humor. Direct address ("you", «вы»).
- No comparisons with competitors: `/compare` covers them. A doc explains how a feature works and how to use it.
- No numbers that change between releases (cards per day, FSRS parameters, corpus sizes, latency): qualitative wording instead. Stable numbers are allowed: JLPT levels N5 to N1, file formats, model versions.
- When a release changes the behavior of a feature named in `/docs/*`, the doc page is updated in the same PR.

## Releases and CHANGELOG

- Before pushing a stable tag `v*.*.*`, fill the version section of the root `CHANGELOG.md` (format in the file header: Russian bullets, 500 characters or fewer). The `upload-rustore` job reads it; a missing or empty section fails the job.
- Run `desloper --lang ru --json CHANGELOG.md`: findings of level p0, p1 and p2 must be zero. Fix real findings; do not bend the text to silence a false positive.
- Store uploads are automatic on tags. Contracts and recovery: the header of `CHANGELOG.md` (RuStore), `.github/workflows/_upload-google-play.yml` and `.github/scripts/compute-android-versioncode.sh` (Google Play closed testing), `.github/workflows/_build-windows-store.yml` (MSIX).
- A tag already delivered to Google Play cannot be pushed again: Play does not reuse a versionCode. Recover by bumping the rc suffix or the patch version.
- Release mechanics: the wiki runbooks «Ранбуки/Release Runbook» and «Ранбуки/CI Auto-Merge and Release Mechanics».

## Where the knowledge lives

- Requirements, architecture and stack: the Design Spec in the uwuwu wiki (`Projects/origa/Design Spec`). Decisions: ADRs in `Projects/origa/ADR/` (a few of them also in `docs/decisions/`).
- Procedures: runbooks in `Projects/origa/Ранбуки/`. Infrastructure and credentials: `Projects/origa/Деплоймент`.
- This file holds commands, contracts and boundaries. An incident story, a date or a current state belongs in the task, an ADR or a runbook, not here.
