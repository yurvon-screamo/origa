import { expect } from "@playwright/test";

import { waitForFontsReady } from "../../helpers/wait.ts";
import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";
import { waitForAppReady } from "./simple-page.ts";

/** The token exchange route the login callback calls (oauth_listeners.rs). */
const TOKEN_EXCHANGE_URL = "**/api/auth/v1/token";

/** The ru phrase of `login.oauth_exchange_failed` (origa_ui/locales/ru.json). */
const EXCHANGE_FAILED_PHRASE = "Вход не завершился";

/**
 * The login screen with the OAuth failure alert (uwuwu#3181, uwuwu#3081).
 * The callback URL carries a code; the exchange answers with a 400. The
 * alert shows the phrase for a refused exchange, never the server's reason
 * phrase (the raw error goes to `tracing`).
 */
export const loginOauthErrorScenario: ShotScenario = {
  ...descriptors["login-oauth-error"],
  async run({ page }, sink) {
    await page.route(TOKEN_EXCHANGE_URL, (route) =>
      route.fulfill({
        status: 400,
        contentType: "text/plain",
        headers: {
          "Access-Control-Allow-Origin": "*",
          "Access-Control-Allow-Headers": "*",
          "Access-Control-Allow-Methods": "POST, OPTIONS",
        },
        body: "Token exchange failed: Bad Request",
      }),
    );
    // The callback spends the PKCE verifier the OAuth start left behind
    // (`pkce_verifier` in localStorage on the web build); without one the
    // listener returns before the exchange.
    await page.goto("/login");
    await page.evaluate((verifier) => {
      localStorage.setItem("pkce_verifier", JSON.stringify(verifier));
    }, "shots-pkce-verifier");
    await page.goto("/login?code=shots-oauth-error");
    const alert = page.getByTestId("oauth-error");
    await expect(alert).toBeVisible({ timeout: 60_000 });
    await expect(alert).toContainText(EXCHANGE_FAILED_PHRASE, {
      timeout: 60_000,
    });
    await expect(alert).not.toContainText("Bad Request");
    await waitForAppReady(page);
    await waitForFontsReady(page);
    await sink.shot("login-oauth-error", { marker: "oauth-error" });
  },
};
