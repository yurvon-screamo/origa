import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";
import { captureSimplePage } from "./simple-page.ts";
import { waitForFontsReady } from "../../helpers/wait.ts";

/** The consent screen without query parameters: the bad-request arm. */
export const accessConsentErrorScenario: ShotScenario = {
  ...descriptors["access-consent-error"],
  async run({ page }, sink) {
    await captureSimplePage(page, sink, {
      route: "/consent",
      marker: "access-consent-error",
      screen: "access-consent-error",
      beforeShot: () => waitForFontsReady(page),
    });
  },
};
