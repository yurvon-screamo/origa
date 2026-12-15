// daemon.test.ts — тесты чистых функций хаба (bun test)
import { test, expect } from "bun:test"
import { toTelegramHTML } from "md-to-telegram"
import { renderRun, mentionsIn, plainChunks, type Name } from "./daemon.ts"

const roster: Name[] = ["mk", "pm", "se", "vn", "gt"]

test("renderRun: финал = последнее сообщение прогона, нереции отбрасываются", () => {
  const segs = new Map([
    ["aaa:0", "Стартую. Читаю источники."],
    ["bbb:0", "Теперь HF-карточки."],
    ["ccc:0", "Итог часть 1."],
    ["ccc:1", "Итог часть 2. @lead"],
  ])
  expect(renderRun(segs)).toBe("Итог часть 1.\nИтог часть 2. @lead")
})

test("renderRun: ординалы одного сообщения сортируются численно (2 < 10)", () => {
  const segs = new Map([
    ["m:2", "C"],
    ["m:10", "D"],
    ["m:0", "A"],
    ["m:1", "B"],
  ])
  expect(renderRun(segs)).toBe("A\nB\nC\nD")
})

test("renderRun: err-фолбэк, когда регулярных сегментов нет", () => {
  expect(renderRun(new Map([["err", "⚠️ упал"]]))).toBe("⚠️ упал")
})

test("renderRun: префиксы messageID не коллидируют (msg1 vs msg12)", () => {
  const segs = new Map([
    ["msg1:0", "старое"],
    ["msg12:0", "новое"],
  ])
  expect(renderRun(segs)).toBe("новое")
})

test("renderRun: пустой прогон", () => {
  expect(renderRun(new Map())).toBe("")
})

test("mentionsIn: короткие алиасы ростера (включая se/vn) с границей слова", () => {
  const un = new Map<string, Name>()
  expect(mentionsIn("привет @se глянь и @vn тоже", un, roster)).toEqual(["se", "vn"])
  expect(mentionsIn("@gt решай", un, roster)).toEqual(["gt"])
  expect(mentionsIn("без упоминаний", un, roster)).toEqual([])
  expect(mentionsIn("курсоры@mk внутри слова не будят", un, roster)).toEqual([])
})

test("mentionsIn: полные username ботов матчатся, лже-подстроки нет", () => {
  const un = new Map<string, Name>([["origa_marketing_main_bot", "mk"]])
  expect(mentionsIn("@origa_marketing_main_bot го", un, roster)).toEqual(["mk"])
  expect(mentionsIn("@ORIGA_MARKETING_MAIN_BOT го", un, roster)).toEqual(["mk"])
  expect(mentionsIn("@origa_marketing_main_bot_extra го", un, roster)).toEqual([])
})

test("mentionsIn: алиас и username одного агента не дублируют", () => {
  const un = new Map<string, Name>([["origa_marketing_main_bot", "mk"]])
  expect(mentionsIn("@mk и @origa_marketing_main_bot — это один", un, roster)).toEqual(["mk"])
})

test("plainChunks: жёсткая нарезка — текст без пробелов длиннее лимита не теряет префикс", () => {
  const blob = "x".repeat(9000)
  const chunks = plainChunks(blob)
  expect(chunks.length).toBe(3)
  expect(chunks[0].length).toBe(3800)
  expect(chunks.join("")).toBe(blob) // ничего не потеряно и не задвоено
})

test("plainChunks: короткий текст — один чанк целиком", () => {
  expect(plainChunks("привет")).toEqual(["привет"])
})

test("plainChunks: суррогатная пара на границе не рвётся", () => {
  // 3799 обычных + emoji (суррогатная пара, кодпоинты 2) на границе 3800
  const s = "x".repeat(3799) + "🐱" + "y".repeat(50)
  const chunks = plainChunks(s)
  expect(chunks[0].endsWith("🐱")).toBe(true) // пара целиком в первом чанке
  expect(chunks.join("")).toBe(s)
  for (const c of chunks) {
    for (let i = 0; i < c.length; i++) {
      const code = c.charCodeAt(i)
      const isHigh = code >= 0xd800 && code <= 0xdbff
      const isLow = code >= 0xdc00 && code <= 0xdfff
      if (isHigh) expect(c.charCodeAt(i + 1) >= 0xdc00).toBe(true) // за старшим — младший
      if (isLow) expect(c.charCodeAt(i - 1) <= 0xdbff).toBe(true)  // перед младшим — старший
    }
  }
})

// Контрактный пин зависимости (не чистых функций хаба и не гейта NFT-1):
// katex форсится overrides в package.json хаба (>=0.18.2 <0.19, GHSA-238p-pmpm-9mq7)
// поверх диапазона micromark-extension-math; тесты ниже фиксируют, что
// md-to-telegram на форсированной версии по-прежнему вырезает математику,
// а не бросает. Поведение самого хаба при броске — фолбэк на plain-отправку
// (daemon.ts, try/catch вокруг toTelegramHTML); защиту гейта от возврата
// advisory держит контрактный тест в end2end, этот пин её не заменяет.
test("md-to-telegram: инлайн-математика вырезается в removed, окружающий текст сохранён", () => {
  const result = toTelegramHTML("before $x^2 + y^2 = z^2$ after")
  expect(result.text).toBe("before  after")
  expect(result.removed).toEqual([
    expect.objectContaining({ kind: "math", value: "x^2 + y^2 = z^2" }),
  ])
})

test("md-to-telegram: display-математика $$...$$ вырезается в removed, окружающий текст сохранён", () => {
  const result = toTelegramHTML("before $$x^2 + y^2 = z^2$$ after")
  expect(result.text).toBe("before  after")
  expect(result.removed).toEqual([
    expect.objectContaining({ kind: "math", value: "x^2 + y^2 = z^2" }),
  ])
})

test("mentionsIn: имена агентов с regex-метасимволами не ломают матчинг", () => {
  const un = new Map<string, Name>()
  const r: Name[] = ["a.b", "c+d"]
  expect(mentionsIn("зов @a.b и @c+d", un, r)).toEqual(["a.b", "c+d"])
  expect(mentionsIn("@axb — не матч (точка экранирована)", un, r)).toEqual([])
})
