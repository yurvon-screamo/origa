import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";
import { captureSimplePage } from "./simple-page.ts";

/** The empty word list of a fresh profile. */
export const listsEmptyScenario: ShotScenario = {
  ...descriptors["lists-empty"],
  async run({ page }, sink) {
    await captureSimplePage(page, sink, {
      route: "/words",
      marker: "words-empty-state",
      screen: "words-empty",
    });
  },
};
