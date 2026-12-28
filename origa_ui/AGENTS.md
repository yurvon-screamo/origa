# AGENTS.md: `origa_ui` crate

Leptos 0.8 CSR frontend of Origa, compiled to WASM with trunk. Rust 2024 edition. The design system is `DESIGN.md` at the repo root.

## Running and building

- Full app on Linux: `make tauri-dev` from the repo root (it supplies a loopback `TRAILBASE_URL`). On Windows and macOS set `TRAILBASE_URL`, then run `cd tauri && cargo tauri dev`.
- Frontend only: `make serve-ui` from the repo root. It runs the environment guards before `trunk serve`. The e2e dist build is `make dist`.
- A direct `trunk serve` needs both `ORIGA_CDN_BASE_URL` and a loopback `TRAILBASE_URL`. Without them `build.rs` bakes the production endpoints (ADR-020, ADR-023).

The environment variables are listed in the root `AGENTS.md`.

## Structure

```text
origa_ui/src/
├── app.rs, lib.rs, main.rs, routes.rs, i18n.rs
├── core/              config, capabilities, platform, device AI, analytics, selftest
├── ui_components/     shared components: button, card, modal, sidebar, furigana, audio player, ...
├── pages/             home, login, onboarding, lesson, profile, words, kanji, grammar,
│                      phrases, sets, counters, examples, shared
├── feedback/          user feedback form: context, sink, types
├── hooks/             phrase_checker, keyboard_shortcuts, audio_unlock
├── loaders/           async data init: dictionaries, models, kanji, vocabulary, grammar, phrases
├── repository/        HybridUserRepository (TrailBase + IndexedDB), CDN provider, dictionary cache
├── store/             AuthStore, connectivity, lesson handoff, offline bundle
├── utils/             fetch, files (OPFS), time, drag and drop, scroll lock
└── test_support.rs    test doubles and the task panic detector
origa_ui/locales/      en, ko, ru, vi (leptos_i18n)
```

## Key dependencies

| Purpose | Crate |
| --- | --- |
| UI framework | Leptos 0.8 (CSR) |
| Routing | leptos_router 0.8 |
| Reactive utilities | leptos-use 0.19 |
| i18n | leptos_i18n 0.6 |
| Client storage | `idb` (IndexedDB), OPFS |
| WASM utilities | `gloo` (timers, storage, net), `web-sys`, `wasm-bindgen` 0.2 |
| Build tool | trunk |

## Leptos 0.8 patterns

```rust
// Signals: the core of reactivity
let count = RwSignal::new(0);
let derived: Signal<i32> = Signal::derive(move || count.get() * 2);

// Effects: side reactions
Effect::new(move |_| { tracing::info!("Count: {}", count.get()); });

// Async tasks
spawn_local(async move { /* async operations */ });

// Components: every interactive component accepts test_id
#[component]
pub fn MyComponent(
    #[prop(optional, into)] test_id: Signal<String>,
    children: ChildrenFn,
) -> impl IntoView {
    view! {
        <div data-testid=move || test_id.get()>
            {children()}
        </div>
    }
}

// Context: global state
let auth = use_context::<AuthStore>().expect("AuthStore not provided");
```

## Conventions

### Props

- Optional props: `#[prop(optional, into)]`. Reactive props: `Signal<T>` or `RwSignal<T>`.

### Async data

- `spawn_local` for fire-and-forget async; `create_resource` for reactive data fetching.
- Loader functions in `loaders/` handle async data initialization.

### Disposed-signal reads (Sentry family RUST-4/5/6)

A read of a disposed reactive value panics on wasm32 (`RefCell already borrowed`, then `RuntimeError: unreachable`). Six rules keep the class closed.

1. **First poll of a detached task.** Read the inputs of `spawn_local` synchronously in the component body, while the owner is alive, and move the values into the task. A signal read as the first statement inside the task panics when the poll lands after the dispose. Precedents: `translator.rs` (`lang`, `get_untracked()` in the body), `word_example_line.rs` (`word_for_load`).
2. **Hooks of owner-less registries.** `on_stop` hooks of shared registries (the thread-local `CURRENT_AUDIO`, filled through `register_audio` in `word_audio.rs`) outlive the dispose of the component. No reactive reads inside them: capture the values and the elements at registration (a clone of the `HtmlAudioElement`; pausing a detached element is harmless). Precedent: `audio_player.rs`.
3. **Guard invariant after `await`.** After every `await`, check the disposed guard (`!disposed.is_disposed()`) before the first signal read. Between the guard and the next `await` the reads are free. Precedent: `word_detail.rs`.
4. **Triage by event signature.** RUST-5 (a reactive read, `reactive_graph` `Get::get`), then RUST-6 (`js-sys` `Task::run`), then RUST-1A (`unreachable`). RUST-6 needs a second poll of the same task, so the crashed task was an `Effect` or `RenderEffect` (or a hook it calls), or it read after `await`. A bare `spawn_local` with a read before its first `await` gives RUST-5 and RUST-1A without RUST-6. The panicking line names the read method (`reactive_graph-0.2.15/src/traits.rs`): 394 is `Get::get`, 732 is `WithValue::with_value`, 767 is `StoredValue::get_value` — grep the method the line names, not `.get()` by habit.
5. **Test and hunt.** A test that pins a disposed read arms the task panic detector: `test_support::arm_task_panic_detector().await` in the test itself (check that it returns `true`) and `assert_no_task_panic(context)` at the end, after the cleanup. Without the detector the panic of a detached task is invisible in the dev profile, and the probe is falsely green. Hunt from the event signature (raw breadcrumbs, the millisecond link to "Card rated"), not from a code sweep.

6. **Stored-value reads in closures that outlive the owner.** `with_value` and `get_value` panic on a disposed `StoredValue` exactly like `get` (line 732 and 767). Inside callbacks, registry hooks and detached tasks that can run after the owner is disposed, capture the value at registration instead of reading the `StoredValue` later. Reads during the owning render (view closures, `For` children, derived signals created in the body) are safe: disposal removes the registration with them. Precedent: `drawer.rs`/`modal.rs` children are read by view closures under `<Show>`, never by a detached task.

The platform contract is in the header of `panic_family_wasm_tests.rs`. The full canon (fix selection for `spawn_local` tasks, the `reactive_graph` and `js-sys` sources): the uwuwu wiki article `Experience/frontend/Leptos 0.8 Disposed Signals and Tauri Plugin Pitfalls`.

### Границы слоёв

Правило домена (`origa/AGENTS.md`) имеет встречную часть для UI. Логика, решающая, что пишется в память пользователя и в SRS и что считается изученным, живёт в `origa`; UI вызывает её и показывает результат.

Запрещено в `origa_ui/src` вне тестов:

- выбирать `RateMode` (домен: `LessonCard::rate_mode`);
- переводить ответ в `Rating` (домен: `Rating::from_outcome`);
- вызывать `mark_card_as_known`, `set_daily_load`, `mark_set_as_imported` на `User` вне юскейса;
- считать статус и прогресс карточки (домен: `StudyCard::status`, `CounterCard::binding_progress`, `KnowledgeSet::studied_today`, `is_all_studied`);
- собирать id доменных сущностей строкой.

Разрешено: состояние показа, вызовы юскейсов, проекция доменного ответа в строку через общий хелпер (`pages/shared/card_answer_helper.rs`).

Логика, оставленная в UI по решению, сопровождается комментарием с причиной у места. Проверка правила — юнит-тест в `origa`; в UI остаётся вызов.

### State management

- `AuthStore`: auth state, dictionary loading status, the repository reference.
- `RwSignal<T>` for read-write state, `Signal<T>` for derived state, `provide_context`/`use_context` for dependency injection.

### i18n

```rust
let i18n = crate::i18n::use_i18n();
let text = i18n.get_keys().ui().loading_animation().inner().to_string();
```

Translations are compiled at build time by `leptos_i18n_build`. The locale files are `origa_ui/locales/*.json`.

### Logging

- Always `tracing::info!("Card loaded: {id}");`
- Never `web_sys::console::log_1` or `console_log!`.

### Styling

- `DESIGN.md` is the complete design system.
- No `border-radius` on components. No `box-shadow` with blur: hard offset shadows only.
- Fonts by role: Cormorant Garamond (headings), Noto Sans (body and UI text), IBM Plex Mono (code and technical data). Animation classes carry the prefix `anima-`.

## Routing

Routes live in `routes.rs`: `/` and `/home`, `/login`, `/onboarding`, `/profile`, `/words`, `/words/:word`, `/grammar`, `/grammar/:id`, `/phrases`, `/kanji`, `/kanji/:id`, `/lesson`, `/sets`, `/counters`, `/counters/:id`, `/examples`. `ProtectedRoute` wraps the authenticated pages: it redirects to Login and starts the dictionary loading.

## Build system

`build.rs` handles at build time: the i18n catalogs, the well-known set metadata and the environment variables. `ORIGA_CDN_BASE_URL` and `TRAILBASE_URL` are required for local builds (the `make` targets check or inject them); without them `build.rs` bakes the production default (ADR-020). The tokenizer dictionary is not built here: `build.rs` only checks that the pre-built SudachiDict files exist in the local corpus, and warns when they do not.

### `recursion_limit`

`lib.rs` and `main.rs` carry `#![recursion_limit = "512"]`. The overflow ("queries overflow the depth limit!") is solved; the guardrails stay, because the depth pressure is real:

- tachys encodes the attributes and classes of every element as nested generic tuples. Piling new attributes onto deep components grows compile times toward the limit.
- Prefer changing the class **string** of an existing element (type-neutral: `Class<&str>` stays `Class<&str>`) over adding a new attribute.
- A component **prop** (such as the `test_id` of `Card`) is type-neutral too: it is packed into the Props struct.
- The structural fix for a deep view is a split into sub-components.

Cases: ADR-027 §B3, ADR-029.

## Development

```bash
export ORIGA_CDN_BASE_URL="https://s3.origa.uwuwu.net"
export TRAILBASE_URL="http://127.0.0.1:4000"        # loopback only
make serve-ui                                        # from the repo root
```

### `trunk serve` mutates `dist/`: rebuild before serving it statically

`trunk serve` rewrites `dist/index.html` on disk with its live-reload bridge (a WebSocket script to `.well-known/trunk/ws` whose reconnect handler calls `window.location.reload()`). `trunk build` does not embed it.

- A `dist/` that was served from is poisoned. `npx serve dist -s` (the CI topology) then serves the reload bridge, and on every reconnect the page force-reloads: WASM loads abort, Playwright navigations are interrupted, long restores restart.
- Before any static serving of `dist/` (local e2e against a release build, artifact inspection) run `make dist` from the repo root: the guarded `trunk build --release` overwrites the poisoned `index.html` and refuses to bake the production TrailBase.

### Browserslist warning (`caniuse-lite is outdated`)

`Trunk.toml` pins `[tools] tailwindcss = "3.3.5"` on purpose. Trunk 0.22 and later bundle Tailwind v4, which does not read the v3-style config of this crate (`@tailwind base` plus `tailwind.config.js`) and silently drops classes, the responsive grid variants among them. The v3 standalone binary embeds a browserslist database frozen at its build time, so every local build prints:

```text
Browserslist: caniuse-lite is outdated. Please run:
  npx update-browserslist-db@latest ...
```

The warning is harmless: the generated CSS is complete. `npx update-browserslist-db@latest` is a no-op here, because the data lives inside the binary, not in `node_modules`. Silence it with a runtime variable of the tailwindcss CLI:

```bash
export BROWSERSLIST_IGNORE_OLD_DATA=1    # ~/.bashrc on WSL
```

```powershell
$env:BROWSERSLIST_IGNORE_OLD_DATA = "1"  # $PROFILE on Windows
```

Do not install tailwindcss globally outside Docker: PATH precedence silently switches the compiler of local builds.

## Testing

```bash
cargo test -p origa_ui
cargo test -p origa_ui -- --nocapture
```

Parameterized tests use `rstest` in native tests. Under the wasm-bindgen-test runner a `#[rstest]` case is not collected: the crate compiles, the case never appears in the run and the suite stays green without it (checked in uwuwu#3182: a two-case `#[rstest]` next to a plain test ran as `1 passed`). Write parameterized cases under WASM as plain `#[wasm_bindgen_test]` functions (one per case, or a loop over the inputs) in a module gated `#[cfg(all(target_arch = "wasm32", test))]`; the pattern is `ui_components::alert::long_message_wasm_tests`.

### WASM component tests (full suite)

The runner budget is pinned in the root `.cargo/config.toml`: `WASM_BINDGEN_TEST_TIMEOUT = 180` seconds. The toolchain default of 20 seconds cuts a full suite short on a slow runner. Cargo passes `[env]` to the runner it spawns; no manual export is needed.

Start the hermetic CDN mirror first, with the canonical corpus path (`$ORIGA_CDN_DIR`, else `~/origa-cdn`):

```bash
nohup python3 .github/scripts/serve-cdn-cors.py ~/origa-cdn 8080 > /tmp/cdn-mirror-access.log 2>&1 &
curl -fsS -o /dev/null http://127.0.0.1:8080/manifest.json   # the mirror is ready
TRAILBASE_URL=http://127.0.0.1:4000 ORIGA_CDN_BASE_URL=http://localhost:8080 \
  wasm-pack test --headless --chrome origa_ui --features csr
```

- Both env values are required. Without them the build bakes the production defaults (ADR-020, ADR-023) and the run is not hermetic.
- No TrailBase listener may run at the baked address. A live e2e harness on that port makes the remote-write tests fail by design: it switches the use-case branch and hides the completion mutant (ADR-092). Stop the harness, or bake another loopback port that has no listener.
- CI does not run the suite in one session. The `wasm-test` job runs sequential groups by test-path filter (`pages::lesson`, the rest of `pages::`, `ui_components::` by family, everything else): a single full session does not finish on a CI runner. Reproduce one group locally by appending its filter, for example `... --features csr -- pages::lesson`. A single full-session run is a valid local check, not the CI contract.
- On a corpus without example clips `example_recall_autoplay_announces_with_generated_clip` fails deterministically (no `examples/audio/000000.opus`), with an unstable cascade of one or two more failed tests. The CI mirror carries the clip (`end2end/cdn-manifest.txt`, the download list of `cdn-download`); a hand-seeded local corpus must carry it too.
- A test that pins a disposed read arms the task panic detector, see Disposed-signal reads.
- Resource limits: the run starts a headless Chrome. Do not put it under `ulimit -v` (a virtual-memory ceiling): Chrome fails to start with `driver failed to bind port`, which reads as a harness failure. Bound the run with `timeout <seconds>` and `CARGO_BUILD_JOBS=<n>` instead; `ulimit -v` stays for runs without a browser.
- A test that pins computed styles or geometry (widths, overflow, `display`) calls `crate::test_support::inject_app_stylesheet()` before mounting: the harness page is bare HTML without the built stylesheet. The guard attribute `style[data-app-css]` keeps a full suite from installing the sheet twice. The sheet is the raw `input.css`: the browser skips the `@tailwind` directives, so only hand-written rules apply and utility-class layout is not pinned here.
- Guard the stylesheet in such a test with an assert on a known property of the target class, for example `assert_eq!(computed(&alert, "display"), "flex", "stylesheet not applied")`. Without the guard a missing sheet reads as a real layout failure.
