// Part of `counter.steps.ts`, extracted without behavior change (uwuwu#3493).
import { When, Then, Given } from "../fixtures";

export function attachPageDiagnostics(
  page: import("@playwright/test").Page,
  label: string,
) {
  const logs: string[] = [];
  page.on("console", (msg) => logs.push(`[${msg.type()}] ${msg.text()}`));
  page.on("pageerror", (err) => logs.push(`[pageerror] ${err.message}`));
  return () => {
    const text = logs.join("\n") || "(no console output)";
    console.info(`[counter-diagnostics:${label}]\n${text}`);
    return text;
  };
}

Given("связки счётного суффикса готовы к показу", async ({ page }) => {
  await page.evaluate(async () => {
    const past = "2020-01-01T00:00:00Z";
    const state = {
      stability: { value: 3.0 },
      difficulty: { value: 5.0 },
      next_review_date: past,
      card_state: "Review",
    };
    const db = await new Promise<IDBDatabase>((res) => {
      const r = indexedDB.open("origa");
      r.onsuccess = () => res(r.result);
    });
    await new Promise<void>((res) => {
      const tx = db.transaction("users", "readwrite");
      const cur = tx.objectStore("users").openCursor();
      cur.onsuccess = () => {
        const c = cur.result;
        if (!c) return;
        const v = c.value;
        if (typeof v === "string" && v.includes('"email"')) {
          try {
            const u = JSON.parse(v);
            // Оставляем ТОЛЬКО counter-карты: слово-новичок (一)
            // открыл бы руку знакомства раньше основного урока.
            const keep: Record<string, unknown> = {};
            for (const [id, card] of Object.entries(
              u.knowledge_set?.study_cards ?? {},
            ) as [string, Record<string, unknown>][]) {
              if ((card as { card?: { Counter?: unknown } }).card?.Counter) {
                card.memory_history = {
                  current_state: state,
                  reps: 1,
                  lapses: 0,
                  easy_count: 0,
                  good_count: 1,
                  last_review_date: past,
                  last_rating: "Good",
                  consecutive_again: 0,
                };
                keep[id] = card;
              }
            }
            u.knowledge_set.study_cards = keep;
            c.update(JSON.stringify(u));
          } catch {
            /* skip */
          }
        }
        c.continue();
      };
      tx.oncomplete = () => {
        db.close();
        res();
      };
    });
  });
});
