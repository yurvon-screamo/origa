import { waitForFontsReady } from "../../helpers/wait.ts";
import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";
import { stubConnections } from "./access-connections.ts";
import { captureSimplePage } from "./simple-page.ts";

/** The connections screen when the backend refuses the pair (401). */
export const accessConnectionsErrorScenario: ShotScenario = {
  ...descriptors["access-connections-error"],
  async run({ page }, sink) {
    await stubConnections(page, JSON.stringify({ error: "unauthorized" }), 401);
    await captureSimplePage(page, sink, {
      route: "/connections",
      marker: "access-connections-error",
      screen: "access-connections-error",
      beforeShot: () => waitForFontsReady(page),
    });
  },
};
