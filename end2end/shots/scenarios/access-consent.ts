import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";
import { captureSimplePage } from "./simple-page.ts";
import { waitForFontsReady } from "../../helpers/wait.ts";

/**
 * The application consent screen (uwuwu#3581): a chat bot asks for
 * access; the screen renders the client, the three scopes and the
 * three decisions. The backend answer is not exercised here — the
 * frame is the screen a reconnecting user sees.
 */
export const accessConsentScenario: ShotScenario = {
  ...descriptors["access-consent"],
  async run({ page }, sink) {
    await captureSimplePage(page, sink, {
      route:
        "/consent?client_id=shots-bot&client_name=Shot%20Bot&scope=read%20review%20write&return_to=%2Fauthorize%3Fresponse_type%3Dcode",
      marker: "access-consent-deny",
      screen: "access-consent",
      beforeShot: () => waitForFontsReady(page),
    });
  },
};
