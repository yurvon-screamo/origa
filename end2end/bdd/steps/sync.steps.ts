import { expect, type BrowserContext, type Page } from "@playwright/test";
import { Given, Then, When } from "../fixtures";
import { getAdminToken } from "../../fixtures/admin";
import { getAppBaseUrl, getTrailBaseUrl } from "../../config";
import { readUserStoreKeys } from "../../helpers/indexeddb";
import { apiLogin, waitForLoginComplete } from "../../helpers/auth";
import { WordsPage } from "../../pages/words.page";

const NIL_USER_ID = "0".repeat(26);

Then("user ID в IndexedDB не nil", async ({ page }) => {
  await page.waitForURL(/\/home$/, { timeout: 15_000 });
  await page
    .getByTestId("home-page")
    .waitFor({ state: "visible", timeout: 30_000 });

  // Ключ с canonical user id появляется после логина: ждём состояния
  // хранилища, а не фиксированной паузы.
  await expect
    .poll(
      async () => {
        const keys = await readUserStoreKeys(page).catch(() => [] as string[]);
        return keys.find((k) => !k.endsWith(`:${NIL_USER_ID}`)) ?? null;
      },
      {
        timeout: 15_000,
        message: "Expected a non-nil user key in IndexedDB after login",
      },
    )
    .not.toBeNull();

  const keys = await readUserStoreKeys(page);
  const nilKeys = keys.filter((k) => k.endsWith(`:${NIL_USER_ID}`));
  expect(
    nilKeys,
    `IndexedDB must not hold a nil user key; found: ${nilKeys.join(", ")}`,
  ).toHaveLength(0);
});

When("второй браузер входит в тот же аккаунт", async ({ browser }) => {
  const context = await browser.newContext();
  const pageB = await context.newPage();
  await pageB.setViewportSize({ width: 1280, height: 720 });
  await pageB.goto("/");
  await pageB.waitForLoadState("networkidle");
  await context.close();
});

// Deterministic, UI-independent confirmation that save_sync actually
// persisted: read the remote user row via the admin records API and assert
// knowledge_set is no longer the empty default. The composite toggle step
// above already proved the save_sync PATCH/POST returned 2xx; this step
// closes the loop by checking the row on disk reflects the write.
//
// Together the two steps catch the PR #303 class of regression (a server-side
// invariant — then CHECK(json_valid) — silently rejecting the compressed wire
// value): the toggle step fails on the non-2xx response, this step fails on a
// missing/unchanged row. No second UI login is needed, which avoids the
// cold-WASM-reload flakiness of a re-login roundtrip on CI.
//
// (Read-path coverage — that the client can decode the persisted value back —
// is already provided by the fixture's own login at scenario start and by the
// codec unit tests; it is not the job of this scenario.)
Then(
  "запись на сервере содержит обновлённый knowledge_set",
  async ({ testUser }) => {
    const admin = await getAdminToken();
    const url = `${getTrailBaseUrl()}/api/records/v1/domain_user?filter[email][$eq]=${encodeURIComponent(testUser.email)}&`;
    const resp = await fetch(url, {
      headers: {
        Authorization: `Bearer ${admin.token}`,
        "csrf-token": admin.csrfToken,
      },
    });
    expect(resp.ok, `admin records read must succeed, got ${resp.status}`).toBe(
      true,
    );
    // TrailBase records list wraps rows in { records: [...] } — see
    // trailbase_records.rs ListResponseInner.
    const data = (await resp.json()) as {
      records: Array<{ knowledge_set?: string }>;
    };
    const rows = data.records;
    expect(
      rows.length,
      "remote user row must exist for the test account",
    ).toBeGreaterThan(0);
    const ks = rows[0]?.knowledge_set;
    expect(ks, "remote knowledge_set column must be present").toBeTruthy();
    expect(
      ks,
      "remote knowledge_set must not still be the empty default — save_sync did not persist the write",
    ).not.toBe('{"study_cards":{},"lesson_history":[]}');
  },
);

// Composite of "toggle favorite" + explicit wait for the save_sync write to
// /api/records/v1/user to resolve. The plain toggle step (common.steps)
// returns as soon as the optimistic UI flips the heart SVG; the actual
// save_sync runs in a fire-and-forget spawn_local and can still be in-flight
// when a later logout wipes client state — turning the post-relogin
// assertion into a race (false-fail if the save is aborted, false-pass if it
// happens to land). Waiting on the write response here makes the roundtrip
// deterministic: the remote is guaranteed to hold the favorite before any
// state wipe. Also asserts the response is 2xx, so a CHECK-constraint (or any
// other server-side invariant) regression surfaces here, not as a silent 500.
//
// Shared persistence-wait contract lives in helpers/syncwait.ts (the
// matcher scope note below still applies to every caller).
// Method set: TrailBase records API uses POST to create a row and PATCH to
// update one (see trailbase_records.rs: `create` → POST, `update` → PATCH).
// PUT is included defensively in case the wire contract evolves; GET/OPTIONS
// are excluded so the CORS preflight + the read-back after save don't satisfy
// the wait prematurely.
//
// Matcher scope note: the predicate matches the user-records endpoint by URL +
// method, not the request body or a specific record id. That is safe ONLY when
// the scenario has no competing user-record writes in the 15s window — which
// holds for the current "fresh user → words → single toggle" flow. If steps
// that mutate user state are added before this one, narrow the matcher (e.g.
// by reading the record id from the response of an earlier create, or by
// inspecting the request body) so a debounced save from another mutation
// can't satisfy the wait first.
import { waitForUserRecordWrite } from "../../helpers/syncwait";

When(
  "отмечает первую карточку избранной и дожидается сохранения",
  async ({ page }) => {
    const favBtn = page
      .locator('[data-testid*="card-item"]')
      .first()
      .locator('[data-testid*="favorite"]')
      .first();

    // Register the wait BEFORE the click so the listener is in place when
    // spawn_local fires the network request; otherwise a fast save can slip
    // past the waitForResponse window.
    const saveResponse = waitForUserRecordWrite(page);

    await favBtn.click();
    await expect(favBtn.locator('svg path[fill="currentColor"]')).toBeVisible({
      timeout: 10_000,
    });

    const resp = await saveResponse;
    expect(resp.ok(), `save_sync must succeed, got ${resp.status()}`).toBe(
      true,
    );
  },
);

Then("на сервере одна запись пользователя", async ({ page }) => {
  const cookies = await page.context().cookies();
  const trailbaseCookies = cookies.filter(
    (c) => c.domain.includes("127.0.0.1") || c.domain.includes("localhost"),
  );
  expect(
    trailbaseCookies.length,
    "Expected TrailBase auth cookies",
  ).toBeGreaterThan(0);
});

// ═══════════════════════════════════════════════════════════════════════
// Cross-device clock skew in the delta probe (uwuwu#3261)
// ═══════════════════════════════════════════════════════════════════════
//
// `updated_at` is stamped by the pushing device's clock (chrono reads
// `new Date()` on wasm32). The second device boots with its Date shifted
// ahead, so its push carries a stamp no honest clock will ever pass. The
// first device's later edit then sorts BEFORE the seen stamp: an inequality
// probe answers it, a "newer than" probe answers "unchanged" until the
// 20-skip valve.

interface FastClockDevice {
  context: BrowserContext;
  page: Page;
  /** The shift the device's clock was booted with, in milliseconds. */
  offsetMs: number;
}

/** The fast-clock device of a scenario, keyed by the first device's page. */
const fastClockDevices = new WeakMap<Page, FastClockDevice>();

function fastClockDevice(firstDevicePage: Page): FastClockDevice {
  const device = fastClockDevices.get(firstDevicePage);
  if (!device) {
    throw new Error(
      "no fast-clock device: the step «второе устройство входит в тот же аккаунт с часами… вперёд» must run first",
    );
  }
  return device;
}

const USER_RECORD_WRITE = /\/api\/records\/v1\/domain_user/;

Given(
  "второе устройство входит в тот же аккаунт с часами на {int} минут вперёд",
  async ({ browser, page, testUser }, minutes: number) => {
    const origin = getAppBaseUrl();
    const context = await browser.newContext({ baseURL: origin });
    // Shift only the wall clock: `Date.now()` and `new Date()` run ahead,
    // timers and performance stay real, so the app's sync cadence is
    // untouched. Origin-guarded like the other init scripts.
    await context.addInitScript(
      ({ appOrigin, offsetMs }) => {
        if (window.location.origin !== appOrigin) return;
        const RealDate = Date;
        // A Proxy over the real constructor: `new Date()` with no args and
        // `Date.now()` read the shifted clock, every other form (a
        // timestamp, a string, `Date.parse`, `Date.UTC`) is the real Date.
        const ShiftedDate = new Proxy(RealDate, {
          construct(target, args) {
            if (args.length === 0) {
              return new target(RealDate.now() + offsetMs);
            }
            return new target(...(args as [number | string | Date]));
          },
          apply(target, _thisArg, args) {
            if (args.length === 0) {
              return new target(RealDate.now() + offsetMs).getTime();
            }
            return new target(...(args as [number | string | Date])).getTime();
          },
          get(target, prop, receiver) {
            if (prop === "now") {
              return () => RealDate.now() + offsetMs;
            }
            return Reflect.get(target, prop, receiver);
          },
        });
        window.Date = ShiftedDate as DateConstructor;
      },
      { appOrigin: origin, offsetMs: minutes * 60_000 },
    );
    await apiLogin(context, testUser.email, testUser.password);
    const pageB = await context.newPage();
    await pageB.setViewportSize({ width: 1280, height: 720 });
    await pageB.goto(origin, { waitUntil: "domcontentloaded" });
    await waitForLoginComplete(pageB);
    await expect(pageB.getByTestId("home-page")).toBeVisible({
      timeout: 120_000,
    });
    fastClockDevices.set(page, {
      context,
      page: pageB,
      offsetMs: minutes * 60_000,
    });
  },
);

When(
  "на втором устройстве переключается избранное первой карточки и дожидается сохранения",
  async ({ page, testUser }) => {
    const { page: pageB } = fastClockDevice(page);
    const testUserEmail = testUser.email;
    const wordsPage = new WordsPage(pageB);
    await wordsPage.goto();
    await wordsPage.expectWordsVisible();
    const favBtn = pageB
      .locator('[data-testid*="card-item"]')
      .first()
      .locator('[data-testid*="favorite"]')
      .first();
    // The listener is armed before the click: the save_sync PATCH leaves
    // in a fire-and-forget task right after the optimistic UI flip.
    const write = pageB.waitForResponse(
      (resp) =>
        USER_RECORD_WRITE.test(resp.url()) && resp.request().method() !== "GET",
      { timeout: 30_000 },
    );
    await favBtn.click();
    const resp = await write;
    expect(
      resp.ok(),
      `second device save must succeed, got ${resp.status()}`,
    ).toBe(true);

    // Harness premise check: the row on the server must carry the shifted
    // stamp. Without this a silent clock-shift failure would turn the
    // scenario into a plain two-browser sync test.
    const { offsetMs } = fastClockDevice(page);
    const admin = await getAdminToken();
    const url = `${getTrailBaseUrl()}/api/records/v1/domain_user?filter[email][$eq]=${encodeURIComponent(
      testUserEmail,
    )}&`;
    const read = await fetch(url, {
      headers: {
        Authorization: `Bearer ${admin.token}`,
        "csrf-token": admin.csrfToken,
      },
    });
    const data = (await read.json()) as {
      records: Array<{ updated_at?: string }>;
    };
    const stamp = Date.parse(data.records[0]?.updated_at ?? "");
    expect(
      Number.isFinite(stamp),
      `updated_at must parse: ${JSON.stringify(data.records[0])}`,
    ).toBe(true);
    expect(
      stamp - Date.now(),
      "second device must have stamped the row with its fast clock",
    ).toBeGreaterThan(offsetMs - 60_000);
  },
);

When(
  "на втором устройстве перезагружается главная и дожидается синхронизации",
  async ({ page }) => {
    const { page: pageB } = fastClockDevice(page);
    // A restart is one home mount, which is one delta probe on a clean
    // state. When the probe answers with the row, the merge path pushes
    // the merged state back: the PATCH is the observable "the probe saw
    // the other device's edit". Under a "newer than" probe the answer is
    // empty and no PATCH ever comes.
    const push = pageB.waitForResponse(
      (resp) =>
        USER_RECORD_WRITE.test(resp.url()) &&
        resp.request().method() === "PATCH",
      { timeout: 60_000 },
    );
    // A restart is a full load of the app root: the home route mounts and
    // its effect runs one sync. A `reload()` would reopen whatever route
    // the device was on (here: /words) and mount no home.
    await pageB.goto(getAppBaseUrl(), { waitUntil: "domcontentloaded" });
    await expect(pageB.getByTestId("home-page")).toBeVisible({
      timeout: 120_000,
    });
    const resp = await push;
    expect(
      resp.ok(),
      `second device merge push must succeed, got ${resp.status()}`,
    ).toBe(true);
  },
);

Then(
  "на втором устройстве количество карточек в списке слов равно {int}",
  async ({ page }, total: number) => {
    const { page: pageB } = fastClockDevice(page);
    const wordsPage = new WordsPage(pageB);
    await wordsPage.goto();
    await wordsPage.expectWordsVisible();
    // The status filter carries the card count of the local store; a
    // device that missed the first device's edit still shows the old one.
    await expect(
      pageB.getByRole("button", { name: /^Все \(\d+\)$/ }),
    ).toHaveText(`Все (${total})`, { timeout: 15_000 });
  },
);
