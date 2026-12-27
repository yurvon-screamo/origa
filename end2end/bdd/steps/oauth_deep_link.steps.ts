import { expect } from "@playwright/test";
import type { BrowserContext, Page } from "@playwright/test";
import { After, Given, Then, When } from "../fixtures";
import {
  assertNoUnknownInvokes,
  dispatchDeepLink,
  installTauriMock,
  rejectDeferredInvoke,
  waitForInvoke,
} from "../../helpers/tauri-mock";
import { getAppBaseUrl } from "../../config";

/**
 * OAuth deep-link routing (#1482). The scenarios boot the app inside a
 * `window.__TAURI__` transport mock (helpers/tauri-mock.ts, shape from
 * core/tauri.rs) as an unauthenticated user on /login — the exact state of
 * the bug: a foreign deep-link URL (selftest probe, word-adding shortcut)
 * used to fall into process_oauth_url's error branch, producing an error-level
 * console line (tracing-wasm emits it via console.log) and a false
 * «unsupported callback» alert on /login.
 *
 * The positive control observes the happy path at the network boundary:
 * a real `origa://auth/callback?code=…` must fire the token-exchange POST
 * (debug logs are invisible in the release dist CI runs against, but the
 * fetch is not).
 */

/** Settle window for the async spawn_local processing after an event. */
const SETTLE_MS = 1500;

/**
 * Error-branch log messages of the #1482 bug. tracing-wasm emits EVERY
 * tracing level through console.log (the crate ships no console.error
 * binding), so the console capture is type-agnostic and pins by substring:
 * `error!` stays visible in both build profiles (max level DEBUG in dev,
 * INFO in release — origa_ui/src/lib.rs), so a regression that routes
 * foreign URLs back into process_oauth_url trips here on console.log lines.
 */
const PINNED_OAUTH_ERROR_LOGS = [
  "URL has no 'code' param and no fragment",
  "OAuth callback error",
  "invalid deep-link event format",
];

interface OAuthTauriSession {
  page: Page | null;
  context: BrowserContext | null;
  tokenRequests: string[];
}

async function bootMockedTauriApp(
  browser: import("@playwright/test").Browser,
  session: OAuthTauriSession,
  consoleLogs: string[],
  opts: { currentDeepLink?: string; locale?: string; platform?: string } = {},
): Promise<void> {
  const context = await browser.newContext(
    opts.locale
      ? { baseURL: getAppBaseUrl(), locale: opts.locale }
      : { baseURL: getAppBaseUrl() },
  );
  // Register for teardown before anything can fail: if boot dies below
  // (e.g. the settle marker times out), the After hook still closes the
  // context instead of leaking it.
  session.context = context;
  await installTauriMock(context, {
    currentDeepLink: opts.currentDeepLink ?? "",
    pkceVerifier: "e2e-pkce-verifier",
    platform: opts.platform,
  });
  const page = await context.newPage();
  session.page = page;
  // All console types: the pinned error-branch messages arrive as
  // console.log (tracing-wasm), app panics as console.error — pinning is
  // by substring, the type prefix keeps failure output diagnosable.
  page.on("console", (msg) => {
    consoleLogs.push(`[${msg.type()}] ${msg.text()}`);
  });
  page.on("request", (req) => {
    if (req.url().includes("/api/auth/v1/token"))
      session.tokenRequests.push(req.url());
  });
  await page.goto(`${getAppBaseUrl()}/login`, {
    waitUntil: "domcontentloaded",
  });
  // Settle marker: the login card mounted means the app booted and the
  // global oauth listener (app.rs) had its chance to register + cold-poll.
  await expect(page.getByTestId("login-card")).toBeVisible({ timeout: 60_000 });
  session.page = page;
}

Given(
  "приложение запущено в моке Tauri без сессии",
  async ({ browser, oauthTauriSession, oauthConsoleLogs }) => {
    await bootMockedTauriApp(browser, oauthTauriSession, oauthConsoleLogs);
  },
);

Given(
  "приложение запущено в моке Tauri без сессии с текущим deep-link {string}",
  async ({ browser, oauthTauriSession, oauthConsoleLogs }, url: string) => {
    await bootMockedTauriApp(browser, oauthTauriSession, oauthConsoleLogs, {
      currentDeepLink: url,
    });
  },
);

/** A boot with a pinned UI locale, for scenarios that read a phrase. */
Given(
  "приложение запущено в моке Tauri без сессии на русском",
  async ({ browser, oauthTauriSession, oauthConsoleLogs }) => {
    await bootMockedTauriApp(browser, oauthTauriSession, oauthConsoleLogs, {
      locale: "ru-RU",
    });
  },
);

/** The page of a booted session. Every step runs after a boot step, so one
 * guard here replaces a `page!` per step. */
function pageOf(session: OAuthTauriSession): Page {
  const { page, context } = session;
  expect(context, "boot step must have run").not.toBeNull();
  return page!;
}

/** uwuwu#3181 OE-3181-3, OE-3181-2: an Apple host (navigator.platform
 * "MacIntel" makes `tauri::is_apple()` true), so the Apple button takes
 * the native sheet (`uses_native_apple_sign_in`). The aswebauth plugin
 * invoke stays pending in the mock until the scenario rejects it. */
Given(
  "приложение запущено в моке Tauri без сессии на русском на устройстве Apple",
  async ({ browser, oauthTauriSession, oauthConsoleLogs }) => {
    await bootMockedTauriApp(browser, oauthTauriSession, oauthConsoleLogs, {
      locale: "ru-RU",
      platform: "MacIntel",
    });
  },
);

const APPLE_SIGN_IN_INVOKE = "plugin:aswebauth|sign_in_with_apple";

/** The user taps «Войти через Apple»; the native sheet is the plugin
 * invoke, which the mock keeps pending. The step waits for that invoke
 * so the next step rejects a sheet the app has really opened. */
When("пользователь нажимает кнопку Apple", async ({ oauthTauriSession }) => {
  const page = pageOf(oauthTauriSession);
  await page.getByTestId("oauth-apple").click();
  await waitForInvoke(page, APPLE_SIGN_IN_INVOKE);
});

/** The plugin rejects with `reason`: the sheet refused or was dismissed. */
When(
  "окно входа Apple отвечает ошибкой {string}",
  async ({ oauthTauriSession }, reason: string) => {
    await rejectDeferredInvoke(
      pageOf(oauthTauriSession),
      APPLE_SIGN_IN_INVOKE,
      reason,
    );
  },
);

/** The flow is over: the login overlay (its spinner is the marker the
 * `LoadingOverlay` of app.rs carries) is gone from the screen. */
Then("экран входа снова доступен", async ({ oauthTauriSession }) => {
  await expect(
    pageOf(oauthTauriSession).getByTestId("loading-spinner"),
  ).toHaveCount(0, {
    timeout: 15_000,
  });
});

/** The token-exchange endpoint of the TrailBase fixture (oauth_listeners.rs). */
const TOKEN_EXCHANGE_URL = "**/api/auth/v1/token";

const TOKEN_EXCHANGE_CORS_HEADERS = {
  "Access-Control-Allow-Origin": "*",
  "Access-Control-Allow-Headers": "*",
  "Access-Control-Allow-Methods": "POST, OPTIONS",
};

/** uwuwu#3181: the exchange answers with a refusal; the body carries the
 * server's reason phrase the user must not see. */
Given(
  "обмен кода отвечает статусом {int} с текстом {string}",
  async ({ oauthTauriSession }, status: number, body: string) => {
    await pageOf(oauthTauriSession).route(TOKEN_EXCHANGE_URL, (route) =>
      route.fulfill({
        status,
        contentType: "text/plain",
        headers: TOKEN_EXCHANGE_CORS_HEADERS,
        body,
      }),
    );
  },
);

/** uwuwu#3181: the exchange never reaches the server (offline, DNS). */
Given("обмен кода обрывается по сети", async ({ oauthTauriSession }) => {
  await pageOf(oauthTauriSession).route(TOKEN_EXCHANGE_URL, (route) =>
    route.abort("connectionfailed"),
  );
});

/** uwuwu#3181: the alert carries the locale phrase for the reason and
 * neither the server's text nor the library's error prefix. */
Then(
  "блок ошибки входа показывает фразу {string} без текста {string}",
  async ({ oauthTauriSession }, phrase: string, raw: string) => {
    const alert = pageOf(oauthTauriSession).getByTestId("oauth-error");
    await expect(alert).toBeVisible({ timeout: 15_000 });
    await expect(alert).toContainText(phrase);
    await expect(alert).not.toContainText(raw);
    await expect(alert).not.toContainText("API error");
  },
);

/** uwuwu#3181 OE-3181-2: once the flow has settled (a preceding step
 * waited for its end signal), the login screen carries no OAuth alert. */
Then("блок ошибки входа не показан", async ({ oauthTauriSession }) => {
  await expect(
    pageOf(oauthTauriSession).getByTestId("oauth-error"),
  ).toHaveCount(0);
});

/** uwuwu#3181 OE-3181-2: the provider's `access_denied` is a cancellation:
 * the listener classifies it as `Cancelled` (tracing-wasm line), so
 * `oauth_failure_message` returns `None` and no alert is rendered. */
Then(
  "отказ входа распознан как отмена пользователя",
  async ({ oauthConsoleLogs }) => {
    // The classification line is written by the listener right before it
    // clears the alert: it is the end signal of the cancelled flow.
    await expect
      .poll(
        () =>
          oauthConsoleLogs.some((text) => text.includes("failure=Cancelled")),
        { timeout: 5_000 },
      )
      .toBe(true);
    const failures = oauthConsoleLogs.filter((text) =>
      text.includes("failure="),
    );
    expect(failures, "one callback, one classification line").toHaveLength(1);
  },
);

When(
  "приходит deep-link {string}",
  async ({ oauthTauriSession }, url: string) => {
    const { context } = oauthTauriSession;
    expect(context, "boot step must have run").not.toBeNull();
    await dispatchDeepLink(context!, url);
  },
);

Then(
  "ошибки oauth на странице входа нет",
  async ({ oauthTauriSession, oauthConsoleLogs }) => {
    const { page } = oauthTauriSession;
    expect(page, "boot step must have run").not.toBeNull();
    await page!.waitForTimeout(SETTLE_MS);
    // The user-visible symptom: false «unsupported callback» alert on /login.
    await expect(page!.getByTestId("oauth-error")).toHaveCount(0);
    // The console-noise source: the error branch of the oauth listener must
    // not log at error level for foreign URLs. The capture is type-agnostic
    // (see PINNED_OAUTH_ERROR_LOGS) — the pin reads console.log lines too.
    const pinned = oauthConsoleLogs.filter((text) =>
      PINNED_OAUTH_ERROR_LOGS.some((p) => text.includes(p)),
    );
    expect(
      pinned,
      `oauth listener must stay silent for foreign deep-links, got pinned console lines: ${pinned.join(" | ")}`,
    ).toEqual([]);
  },
);

Then("запрос обмена кода уходит в TrailBase", async ({ oauthTauriSession }) => {
  const { tokenRequests } = oauthTauriSession;
  await expect
    .poll(() => tokenRequests.length, { timeout: 15_000 })
    .toBeGreaterThan(0);
});

After(async ({ oauthTauriSession }) => {
  const { page, context } = oauthTauriSession;
  try {
    if (page !== null && !page.isClosed()) {
      try {
        await assertNoUnknownInvokes(page);
      } catch (error) {
        // A crashed page must report its original failure, not be
        // replaced by "page closed" from this diagnostic check.
        if (!page.isClosed()) throw error;
      }
    }
  } finally {
    // A failure above must not leak the browser context.
    await context?.close();
  }
});
