# AGENTS.md: `origa_landing`

SSR landing site for Origa: Leptos 0.8 on Axum. General repo rules, the build-time environment variables and the release rules are in the root `AGENTS.md`.

## Layout

```text
origa_landing/
├── src/            app, pages, components, content loaders, Axum server, docs, blog
├── content/blog/   markdown blog posts
├── content/docs/   the /docs pages: en, ru, ko, vi, ja
├── style/          landing.css and input.css (sources), landing.processed.css (build artifact)
├── tests/          integration tests, most of them behind the feature `ssr`
├── build.rs        compile-time config, CSS freshness check, CSS version hash
└── Justfile        css, css-watch, run, build
```

## `style/landing.processed.css` is a committed build artifact

`landing.processed.css` is the tailwind output of `style/landing.css`. It is committed, and the Docker image and production serve the committed file. `build.rs` rebuilds it only when a source is newer; in a fresh clone the mtimes match and the rebuild is skipped. The stylesheet is served as `immutable` with a cache-busting `?v=` tag (`LANDING_CSS_VERSION`, an FNV hash of the artifact computed in `build.rs`), so a stale artifact means browsers keep the old CSS.

After editing `style/landing.css`, `style/input.css` or `tailwind.config.js`, rebuild and commit the artifact in the same PR:

```sh
cd origa_landing
npm ci            # or: bun install --frozen-lockfile
just css          # npx tailwindcss --input style/landing.css --output style/landing.processed.css --minify
git add style/landing.processed.css
git diff --exit-code -- style/landing.processed.css   # no output: the artifact is fresh
```

CI gate: the job `landing-test` (`Test (landing SSR)` in `ci.yml`) runs `npm ci && npm run build:css` and fails on `git diff --exit-code` when the committed artifact differs from the sources.

## Dependencies and the bun audit gate

`tailwindcss` is on the v3 line (`^3.4.0` in `package.json`). Two lockfiles pin the exact version: `package-lock.json` (CI installs with `npm ci`) and `bun.lock` (local bun builds). Keep them in sync: bump in `package.json`, regenerate both, commit both.

Dependabot maintains only `package-lock.json` for this directory, so `bun.lock` has no automatic owner. The job `Test (landing SSR)` therefore runs `bun audit` right after checkout (fail-fast; the bun version is pinned in `ci.yml`). The step goes red when a pin of the bun tree sits below a known fix version. The audit judges by fix version, not by lockfile identity. To fix a red step: `bun audit fix` in `origa_landing/` or a targeted bump, then resync both lockfiles. When tailwind is affected, rebuild and commit `landing.processed.css`.

## Local build

`build.rs` panics without the app URL. Set the variables, then start the server through the guarded make target:

```bash
export ORIGA_CDN_BASE_URL="https://s3.origa.uwuwu.net"
export ORIGA_APP_BASE_URL="https://app.origa.uwuwu.net"   # or the CI pair: ORIGA_BASE_URI + ORIGA_APP_URI_PREFIX
export ORIGA_LANDING_BASE_URL="https://origa.uwuwu.net"   # optional: this is the default
make serve-landing                                       # from the repo root
```

## Tests

The integration tests need the feature `ssr`; `cargo test --workspace` does not build them.

```bash
export ORIGA_APP_BASE_URL="https://app.origa.uwuwu.net"
export ORIGA_LANDING_BASE_URL="https://origa.uwuwu.net"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
cargo test -p origa_landing --features ssr
```

`CARGO_PROFILE_*_DEBUG=0` is required. The crate embeds the markdown of the blog and the docs with `include_str!`; with debug information the linker fails ("relocation out of range", "section too large"). Without it the crate links in seconds.

Adding a locale touches several points at once; the recipe is in the uwuwu wiki runbook «Ранбуки/Adding a Locale to the Landing - Multi-Point Recipe and Env Gotchas».
