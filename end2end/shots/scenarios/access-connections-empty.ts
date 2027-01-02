import { waitForFontsReady } from "../../helpers/wait.ts";
import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";
import { stubConnections } from "./access-connections.ts";
import { captureSimplePage } from "./simple-page.ts";

/** The connections screen with nothing granted yet. */
export const accessConnectionsEmptyScenario: ShotScenario = {
  ...descriptors["access-connections-empty"],
  async run({ page }, sink) {
    await stubConnections(page, JSON.stringify({ connections: [] }));
    await captureSimplePage(page, sink, {
      route: "/connections",
      marker: "access-connections-empty",
      screen: "access-connections-empty",
      beforeShot: () => waitForFontsReady(page),
    });
  },
};
