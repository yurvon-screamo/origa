// goal-e2e.ts — E2E goal-mode: goal-промпт → агент → судья → вердикт → файл
import { readFileSync, existsSync, unlinkSync } from "node:fs"
import { join } from "node:path"
import { homedir } from "node:os"
import { OpenCode } from "@opencode/client"

const reg = JSON.parse(readFileSync(join(homedir(), ".local/state/opencode/service.json"), "utf-8")) as {
  url?: string
  password?: string
}
const auth = "Basic " + Buffer.from(`opencode:${reg.password ?? ""}`).toString("base64")
const client = OpenCode.make({
  baseUrl: String(reg.url ?? "http://127.0.0.1:49374").replace("0.0.0.0", "127.0.0.1"),
  headers: { authorization: auth },
})

const FILE = "/tmp/opencode/goal-e2e.txt"
if (existsSync(FILE)) unlinkSync(FILE)

const s = await client.session.create({
  title: "goal-e2e",
  model: { providerID: "zai-coding-plan", id: "glm-5.3-flash" },
  location: { directory: "/tmp/opencode" },
})
console.log("session:", String(s.id))

await client.session.prompt({
  sessionID: s.id,
  text: "goal: создай файл /tmp/opencode/goal-e2e.txt с текстом E2E-OK и покажи его содержимое",
})
console.log("goal-промпт отправлен, наблюдаю до 7 минут…")

const start = Date.now()
let verdictSeen = false
while (Date.now() - start < 420_000) {
  await new Promise((r) => setTimeout(r, 10_000))
  const fileOk = existsSync(FILE)
  const content = fileOk ? readFileSync(FILE, "utf-8") : ""
  let goalMsgs = 0
  try {
    const r: unknown = await client.session.message({ sessionID: s.id })
    const msgs: unknown = (r as { data?: unknown }).data ?? r
    if (Array.isArray(msgs)) {
      goalMsgs = msgs.filter((m) => JSON.stringify(m).includes("[goal-mode]")).length
    }
  } catch {}
  console.log(
    new Date().toISOString().slice(11, 19),
    `file=${fileOk ? content.trim().slice(0, 12) : "нет"} goalVerdicts=${goalMsgs}`,
  )
  if (fileOk && content.includes("E2E-OK") && goalMsgs > 0) {
    verdictSeen = true
    break
  }
}
console.log(verdictSeen ? "E2E PASS" : "E2E FAIL: таймаут или судья не отметился")
