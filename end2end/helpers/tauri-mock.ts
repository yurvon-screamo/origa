import type { BrowserContext, Page } from "@playwright/test";

/**
 * Transport mock for the Tauri WebView boundary, built to the exact surface
 * `origa_ui/src/core/tauri.rs` reads:
 *
 * - `__TAURI__.event.listen(name, handler)` — oauth listener registers on the
 *   host re-emit channel `deep-link-received` (plain string payload);
 * - `__TAURI__.core.invoke(cmd, args)` — the explicit command table below
 *   (oauth store, deep link, updater and share-intake probes);
 * - `__TAURI__.opener.openUrl(url)` — external browser hand-off (OAuth start).
 *
 * The app boots in "Tauri mode" inside a plain chromium with no session and
 * no auth — the exact state the #1482 bug needs (unauthenticated user on
 * /login).
 *
 * An invoke outside the table is a harness failure, not a silent `null`: it
 * rejects with `unknown invoke: <cmd>` and is recorded on the mock handle so
 * `assertNoUnknownInvokes` fails the run with the command name. A new app
 * command must be added here explicitly — otherwise a frame would show a
 * state no user has (a command that silently returned `null`).
 */
export interface TauriMockWindow {
  __tauriMock: {
    currentDeepLink: string;
    store: Map<string, string>;
    events: Map<string, Array<(event: { payload: unknown }) => void>>;
    openedUrls: string[];
    unknownInvokes: string[];
  };
}

/** The complete invoke surface this mock stands in for. */
export const KNOWN_INVOKES = [
  "get_current_deep_link",
  "auth_store_get",
  "auth_store_set",
  "auth_store_delete",
  // Updater and share-intake probe on every boot (app.rs, share_intake.rs).
  // `null` is their real "nothing pending" value, not a missing mock.
  "is_store_build",
  "check_for_update",
  "share_listener_ready",
  "get_pending_share",
  // JNI selftest probe (uwuwu#2461): the selftest listener mounts on
  // Android only, so e2e never fires it — modeled so a stray probe invoke
  // resolves with the native ok-payload instead of rejecting in the bridge.
  "jni_selftest_probe",
] as const;

export interface TauriMockOptions {
  /** Value the plugin reports through `get_current_deep_link` (cold-poll input). */
  currentDeepLink?: string;
  /** Seed the PKCE verifier so a real auth-callback reaches the token exchange. */
  pkceVerifier?: string;
}

export async function installTauriMock(
  context: BrowserContext,
  options: TauriMockOptions = {},
): Promise<void> {
  await context.addInitScript(
    ({ currentDeepLink, pkceVerifier, knownInvokes }) => {
      const mock = {
        currentDeepLink,
        store: new Map<string, string>(),
        events: new Map<string, Array<(event: { payload: unknown }) => void>>(),
        openedUrls: [] as string[],
        unknownInvokes: [] as string[],
      };
      if (pkceVerifier !== undefined) {
        // Key mirrors PKCE_VERIFIER_KEY in origa_ui/src/repository/session.rs.
        mock.store.set("pkce_verifier", pkceVerifier);
      }
      (window as unknown as { __tauriMock: unknown }).__tauriMock = mock;
      // One handler per command: adding a name to KNOWN_INVOKES without a
      // handler is an unknown invoke, never an implicit `null` fall-through.
      const handlers: Record<
        string,
        (args?: { key?: string; value?: string }) => unknown
      > = {
        get_current_deep_link: () => mock.currentDeepLink,
        auth_store_get: (args) => mock.store.get(args?.key ?? "") ?? null,
        auth_store_set: (args) => {
          mock.store.set(args?.key ?? "", args?.value ?? "");
          return null;
        },
        auth_store_delete: (args) => {
          mock.store.delete(args?.key ?? "");
          return null;
        },
        // A plain chromium is not a Store WebView (updater.rs).
        is_store_build: () => false,
        // No update, no share, listener ack: the real clean-boot values.
        check_for_update: () => null,
        get_pending_share: () => null,
        share_listener_ready: () => null,
        // Native ok-payload grammar (selftest_marker.rs jni_payload):
        // both reflective classes resolved, share buffer empty.
        jni_selftest_probe: () => "SecureAuthKv=ok ShareBuffer=empty",
      };
      (window as unknown as { __TAURI__: unknown }).__TAURI__ = {
        core: {
          invoke: (cmd: string, args?: { key?: string; value?: string }) => {
            const handler = knownInvokes.includes(cmd)
              ? handlers[cmd]
              : undefined;
            if (handler === undefined) {
              mock.unknownInvokes.push(cmd);
              return Promise.reject(new Error(`unknown invoke: ${cmd}`));
            }
            return Promise.resolve(handler(args));
          },
        },
        event: {
          listen: (
            name: string,
            handler: (event: { payload: unknown }) => void,
          ) => {
            if (!mock.events.has(name)) mock.events.set(name, []);
            mock.events.get(name)!.push(handler);
            return Promise.resolve(() => {});
          },
        },
        opener: {
          openUrl: (url: string) => {
            mock.openedUrls.push(url);
            return Promise.resolve();
          },
        },
      };
    },
    {
      currentDeepLink: options.currentDeepLink ?? "",
      pkceVerifier: options.pkceVerifier,
      knownInvokes: KNOWN_INVOKES as readonly string[],
    },
  );
}

/**
 * Dispatches a fake `deep-link-received` event to every registered handler.
 *
 * The guard keeps «event dispatched into zero handlers» from looking
 * identical to the silence the scenarios assert: if the oauth listener is
 * not mounted (or the channel name changed), a warm-path scenario would
 * pass with no alert and no pinned console lines. Not «exactly one» — the
 * precise consumer count is a pin on production topology; every `listen`
 * call adds a handler and the WASM side never removes one.
 */
export async function dispatchDeepLink(
  context: BrowserContext,
  url: string,
): Promise<void> {
  const pages = context.pages();
  await pages[0].evaluate((u) => {
    const mock = (window as unknown as TauriMockWindow).__tauriMock;
    if (!mock) {
      throw new Error(
        "tauri-mock is not installed: run installTauriMock(context) before dispatchDeepLink",
      );
    }
    const handlers = mock.events.get("deep-link-received");
    if (!handlers || handlers.length === 0) {
      throw new Error(
        'no listeners registered on "deep-link-received": the oauth listener is not mounted (app.rs) or the channel name changed',
      );
    }
    for (const handler of handlers) {
      handler({ payload: u });
    }
  }, url);
}

/**
 * Fails the run when the app invoked a command the mock does not model.
 *
 * The rejection alone only shows up as an app-side error string in the
 * console; a scenario could still pass with a command that silently
 * returned a value no user ever sees. Calling this at the end of a mocked
 * session turns the recorded command into a loud run failure.
 */
export async function assertNoUnknownInvokes(page: Page): Promise<void> {
  const unknown = await page.evaluate(() => {
    const mock = (window as unknown as TauriMockWindow).__tauriMock;
    return mock?.unknownInvokes ?? [];
  });
  if (unknown.length > 0) {
    throw new Error(`unknown invoke: ${unknown.join(", ")}`);
  }
}
