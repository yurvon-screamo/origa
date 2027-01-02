import { expect, type Page } from "@playwright/test";
import { Given, Then } from "../fixtures";
import { readStoredUser, writeStoredUser } from "../../shots/seed.ts";

// uwuwu#3135: the Home «Обзор дня» card and the new-cards horizon. The
// steps seed the stored user record with the domain's own JSON shapes
// (DailyHistoryItem, MemoryHistory, GhostState) and read the rendered
// Home back — the production path is the real bundle.

/** Real corpus words: the deck's new cards. */
const WORDS = [
  "食べる",
  "飲む",
  "行く",
  "来る",
  "見る",
  "聞く",
  "話す",
  "読む",
  "書く",
  "学ぶ",
  "遊ぶ",
  "買う",
  "売る",
  "作る",
  "待つ",
  "会う",
  "住む",
  "働く",
  "休む",
  "起きる",
  "寝る",
  "笑う",
  "泣く",
  "走る",
  "歩く",
  "開ける",
  "閉める",
  "教える",
  "覚える",
  "忘れる",
  "考える",
  "分かる",
  "持つ",
  "取る",
  "使う",
  "入る",
  "出る",
  "帰る",
  "切る",
  "煮る",
];

const KNOWN_WORDS = [
  "日本",
  "人",
  "時間",
  "今日",
  "明日",
  "昨日",
  "学校",
  "先生",
  "学生",
  "友達",
  "言葉",
  "本",
  "水",
  "火",
  "空",
  "山",
  "川",
  "電車",
  "駅",
  "電話",
];

function rfc3339(date: Date): string {
  return date.toISOString().replace(/\.\d{3}Z$/, "Z");
}

/** Start of the browser's study day: local 04:00 (uwuwu#3568). */
function todayStart(now: Date): Date {
  const date = new Date(now.getTime());
  date.setHours(0, 0, 0, 0);
  const start = new Date(date.getTime() + 4 * 3_600_000);
  return now.getTime() < start.getTime()
    ? new Date(start.getTime() - 24 * 3_600_000)
    : start;
}

/** A 26-character Crockford base32 ULID-shaped key: 23 fixed chars + the index. */
function cardId(index: number): string {
  const alphabet = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
  const tail = [400, 20, 1]
    .map((weight) => alphabet[Math.floor(index / weight) % 32])
    .join("");
  return `01K00000000000000000000${tail}`;
}

interface MemorySeed {
  stability: number;
  difficulty: number;
  nextReview: Date;
  reps: number;
  goodCount: number;
  ghost?: Record<string, unknown>;
}

function vocabularyCard(id: string, word: string, memory: MemorySeed | null) {
  return {
    card_id: id,
    card: { Vocabulary: { word: { text: word }, reverse_side: null } },
    memory_history: {
      current_state:
        memory === null
          ? null
          : {
              stability: { value: memory.stability },
              difficulty: { value: memory.difficulty },
              next_review_date: rfc3339(memory.nextReview),
              card_state: "Review",
            },
      reps: memory?.reps ?? 0,
      lapses: 0,
      easy_count: 0,
      good_count: memory?.goodCount ?? 0,
      last_review_date:
        memory === null
          ? null
          : rfc3339(new Date(memory.nextReview.getTime() - 86_400_000)),
      last_rating: memory === null ? null : "Good",
      consecutive_again: 0,
      ghost: memory?.ghost ?? null,
      marked_known_at: null,
    },
    is_favorite: false,
    perfect_streak_since_known: 0,
    favorite_changed_at: null,
  };
}

function historyItem(
  timestamp: Date,
  counts: [number, number, number, number],
) {
  const [newWords, knownWords, inProgress, highDifficulty] = counts;
  return {
    timestamp: rfc3339(timestamp),
    avg_stability: 12.4,
    avg_difficulty: 4.6,
    total_words: newWords + knownWords + inProgress + highDifficulty,
    new_words: newWords,
    known_words: knownWords,
    in_progress_words: inProgress,
    high_difficulty_words: highDifficulty,
    new_cards_studied_today: 0,
    phrase_cards_studied_today: 0,
    lessons_completed: 1,
    positive_ratings: 10,
    negative_ratings: 2,
    total_ratings: 12,
  };
}

const YESTERDAY_COUNTS: [number, number, number, number] = [10, 5, 3, 2];
const TODAY_COUNTS: [number, number, number, number] = [7, 14, 3, 2];

type HistoryDays = "позавчера и сегодня" | "вчера и сегодня";

interface HomeSeed {
  historyDays?: HistoryDays;
  newCards?: number;
  knownOverdue?: number;
  ghostClosedOverdue?: number;
  ghostOpenOverdue?: number;
}

async function seedHome(page: Page, seed: HomeSeed): Promise<void> {
  const stored = await readStoredUser(page);
  const user = JSON.parse(stored.value) as Record<string, unknown>;
  const knowledgeSet = (user.knowledge_set ??= {}) as Record<string, unknown>;
  // One instant seeds the day bounds, the records and the page clock:
  // a run crossing midnight cannot move the «today» record into yesterday.
  // It stays the wall clock on purpose: a page clock ahead of the real
  // time makes the sync merge overwrite the «today» record with live counts.
  const now = new Date();
  const start = todayStart(now);
  // In the first hour of the day start + 1 h is later than «now»; the
  // earlier record of today is squeezed between the day start and «now»
  // so that it never becomes the latest record of the day.
  const earlierToday = new Date(
    Math.max(
      start.getTime(),
      Math.min(start.getTime() + 3_600_000, now.getTime() - 60_000),
    ),
  );
  const yesterday = new Date(start.getTime() - 3_600_000);
  const dayBefore = new Date(start.getTime() - 25 * 3_600_000);
  knowledgeSet.lesson_history =
    seed.historyDays === "вчера и сегодня"
      ? // Unsorted on purpose, with an earlier record of today: the
        // latest record of each day must win.
        [
          historyItem(yesterday, YESTERDAY_COUNTS),
          historyItem(earlierToday, [40, 1, 1, 1]),
          historyItem(now, TODAY_COUNTS),
        ]
      : seed.historyDays === "позавчера и сегодня"
        ? [
            historyItem(dayBefore, YESTERDAY_COUNTS),
            historyItem(now, TODAY_COUNTS),
          ]
        : [];

  const overdue = new Date(now.getTime() - 3_600_000);
  const inProgress: MemorySeed = {
    stability: 3,
    difficulty: 5,
    nextReview: overdue,
    reps: 1,
    goodCount: 1,
  };
  const known: MemorySeed = {
    ...inProgress,
    stability: 30,
    reps: 5,
    goodCount: 5,
  };
  const cards: Record<string, unknown> = {};
  let index = 0;
  const put = (word: string, memory: MemorySeed | null) => {
    const id = cardId(index);
    cards[id] = vocabularyCard(id, word, memory);
    index += 1;
  };
  for (const word of WORDS.slice(0, seed.newCards ?? 0)) put(word, null);
  const ghost = (hours: number) => ({
    Active: {
      rung: "First",
      due_at: rfc3339(new Date(now.getTime() + hours * 3_600_000)),
      last_transition_at: rfc3339(new Date(now.getTime() - 7_200_000)),
    },
  });
  for (const word of KNOWN_WORDS.slice(0, seed.knownOverdue ?? 0))
    put(word, known);
  for (const word of KNOWN_WORDS.slice(0, seed.ghostClosedOverdue ?? 0)) {
    put(word, { ...inProgress, ghost: ghost(12) });
  }
  for (const word of KNOWN_WORDS.slice(0, seed.ghostOpenOverdue ?? 0)) {
    put(word, { ...inProgress, ghost: ghost(-1) });
  }
  knowledgeSet.study_cards = cards;

  await writeStoredUser(page, stored.key, JSON.stringify(user));
  await page.clock.setFixedTime(now);
  await page.reload({ waitUntil: "domcontentloaded" });
  await expect(page.getByTestId("home-page")).toBeVisible({ timeout: 30_000 });
}

Given(
  "у пользователя записи истории за {string}",
  async ({ page }, days: HistoryDays) => {
    await seedHome(page, { historyDays: days, newCards: 10 });
  },
);

Given(
  "у пользователя {int} новых карт и {int} просроченных известных карт",
  async ({ page }, newCards: number, knownOverdue: number) => {
    await seedHome(page, { newCards, knownOverdue });
  },
);

Given(
  "у пользователя {int} новых карт и {int} карт на добивании с {string} окном",
  async (
    { page },
    newCards: number,
    ghostCards: number,
    window: "закрытым" | "открытым",
  ) => {
    await seedHome(page, {
      newCards,
      ghostClosedOverdue: window === "закрытым" ? ghostCards : 0,
      ghostOpenOverdue: window === "открытым" ? ghostCards : 0,
    });
  },
);

Then("карточки статуса на главной без дельт", async ({ page }) => {
  await expect(page.locator(".status-delta")).toHaveCount(0);
  await shot(page, "deltas-no-yesterday");
});

/** The four status cards in DOM order: new, learned, in progress, difficult. */
const STATUS_CARDS = ["new", "learned", "in-progress", "difficult"];

function deltaText(delta: number): string {
  if (delta === 0) return "0";
  return delta > 0 ? `▲ +${delta}` : `▼ ${delta}`;
}

async function shot(page: Page, name: string): Promise<void> {
  const dir = process.env.E2E_SHOT_DIR;
  if (!dir) return;
  await page
    .getByTestId("home-today-overview")
    .screenshot({ path: `${dir}/${name}.png` });
}

Then("дельты карточек статуса сравнивают сегодня с вчера", async ({ page }) => {
  const deltas = page.locator(".status-delta");
  await expect(deltas).toHaveCount(4);
  // Seeded records: yesterday 10 new / 5 known / 3 in progress / 2
  // difficult, today 7 / 14 / 3 / 2 — the gap of the production case
  // (uwuwu#3135) in miniature.
  const expected = TODAY_COUNTS.map((count, index) =>
    deltaText(count - YESTERDAY_COUNTS[index]),
  );
  expect(expected).toHaveLength(4);
  for (const [index, card] of STATUS_CARDS.entries()) {
    await expect(
      page.locator(`.status-card--${card} .status-delta`),
    ).toHaveText(expected[index] ?? "");
  }
  await shot(page, "deltas-yesterday");
});

Then(
  "подпись новых карт на главной: {string}",
  async ({ page }, text: string) => {
    await expect(page.getByTestId("home-today-overview-new-cards")).toHaveText(
      text,
    );
  },
);
