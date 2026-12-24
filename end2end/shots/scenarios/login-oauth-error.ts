import { createServer, type Server } from "node:http";

import { expect } from "@playwright/test";

import { waitForFontsReady } from "../../helpers/wait.ts";
import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";
import { waitForAppReady } from "./simple-page.ts";

/** The token exchange route the login callback calls (oauth_listeners.rs). */
const TOKEN_EXCHANGE_URL = "**/api/auth/v1/token";

/** The unbreakable run of the message: longer than any phone width. */
const UNBREAKABLE_RUN = `com.apple.AuthenticationServices.AuthorizationError.${"x".repeat(200)}`;

/**
 * The login screen with a raw OAuth failure in the error alert (uwuwu#3081).
 * The callback URL carries a code; the exchange answers with a 400 whose
 * reason phrase is one unbreakable token. The app shows the phrase verbatim
 * (`API error: Token exchange failed: <reason>`). `route.fulfill` cannot set
 * a reason phrase, so the intercepted request is redirected to a one-request
 * local server that sends it. The alert must wrap the token inside its border.
 */
export const loginOauthErrorScenario: ShotScenario = {
  ...descriptors["login-oauth-error"],
  async run({ page }, sink) {
    const corsHeaders = {
      "Access-Control-Allow-Origin": "*",
      "Access-Control-Allow-Headers": "*",
      "Access-Control-Allow-Methods": "POST, OPTIONS",
    };
    const reasonServer = createServer((req, res) => {
      if (req.method === "OPTIONS") {
        res.writeHead(204, corsHeaders);
        res.end();
        return;
      }
      res.writeHead(
        400,
        `Token exchange failed: ${UNBREAKABLE_RUN}`,
        corsHeaders,
      );
      res.end();
    });
    const port = await new Promise<number>((resolve) => {
      reasonServer.listen(0, "127.0.0.1", () => resolve(portOf(reasonServer)));
    });
    try {
      await page.route(TOKEN_EXCHANGE_URL, (route) =>
        route.continue({
          url: `http://127.0.0.1:${port}/api/auth/v1/token`,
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
      await expect(page.getByTestId("oauth-error")).toBeVisible({
        timeout: 60_000,
      });
      await expect(page.getByTestId("oauth-error")).toContainText(
        UNBREAKABLE_RUN,
        {
          timeout: 60_000,
        },
      );
      await waitForAppReady(page);
      await waitForFontsReady(page);
      await sink.shot("login-oauth-error", { marker: "oauth-error" });
    } finally {
      reasonServer.close();
    }
  },
};

/** The port a listening IPv4 server bound to. */
function portOf(server: Server): number {
  const address = server.address();
  if (address === null || typeof address === "string") {
    throw new Error("the reason-phrase server is not listening on a TCP port");
  }
  return address.port;
}
