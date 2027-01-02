import type { Page } from "@playwright/test";

import { waitForFontsReady } from "../../helpers/wait.ts";
import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";
import { captureSimplePage } from "./simple-page.ts";

/**
 * Stubs the backend connections JSON: the shots harness has no
 * origa-backend, and the frame must be the deterministic list arm.
 */
export async function stubConnections(
  page: Page,
  body: string,
  status = 200,
): Promise<void> {
  await page.route("**/oauth/connections", (route) =>
    route.fulfill({
      status,
      contentType: "application/json",
      headers: {
        "Access-Control-Allow-Origin": "*",
        "Access-Control-Allow-Headers": "*",
        "Access-Control-Allow-Methods": "GET, OPTIONS",
      },
      body,
    }),
  );
}

const LIST_BODY = JSON.stringify({
  connections: [
    {
      client_id: "shots-bot",
      client_name: "Shot Bot",
      scope: "read review",
      consent_id: "consent-1",
      granted_at: "2027-01-02",
    },
    {
      client_id: "shots-bot-2",
      client_name: "Второй бот с длинным именем для переноса строки",
      scope: "read review write",
      consent_id: "consent-2",
      granted_at: "2026-12-30",
    },
  ],
});

/** The connections screen with two granted connections (uwuwu#3581). */
export const accessConnectionsScenario: ShotScenario = {
  ...descriptors["access-connections"],
  async run({ page }, sink) {
    await stubConnections(page, LIST_BODY);
    await captureSimplePage(page, sink, {
      route: "/connections",
      marker: "access-connections-list",
      screen: "access-connections",
      beforeShot: () => waitForFontsReady(page),
    });
  },
};
