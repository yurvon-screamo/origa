// Part of `kbd_hints.steps.ts`, extracted without behavior change (uwuwu#3493).
import { test, Then, When } from "../fixtures";

When("эмулируется coarse-указатель как primary", async ({ page }) => {
  const session = await page.context().newCDPSession(page);
  await session.send("Emulation.setEmulatedMedia", {
    features: [{ name: "pointer", value: "coarse" }],
  });
  await session.send("Emulation.setTouchEmulationEnabled", {
    enabled: true,
    maxTouchPoints: 1,
  });
});
