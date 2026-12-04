// daemon.ts — Telegram-хаб маркетингового агента Origa.
// Standalone-демон на @opencode/client: находит фоновый сервис опенкода,
// держит вечную сессию агента (~/origa/marketing), читает ТГ-группу
// gateway-ботом, отвечает от его имени. Ростер агентов берётся из hub.json
// (сейчас один — «marketing»; роутинг упоминаний мультиагентный, но broadcast
// без адресата идёт только gateway-агенту — допущение одного агента).
//
// Запуск: bun daemon.ts   (или systemd: origa-hub.service)
// Тесты:  bun test daemon.test.ts   (чистые функции, без сети)

import { readFileSync, writeFileSync, appendFileSync, existsSync, renameSync, mkdirSync, readdirSync, statSync, unlinkSync } from "fs"
import { join, dirname } from "path"
import { homedir } from "os"
import { OpenCode } from "@opencode/client"
import { toTelegramHTML, splitMessage } from "md-to-telegram"

const HERE = dirname(new URL(import.meta.url).pathname)
const CFG = join(HERE, "..", "hub.json")
const LOG = join(HERE, "hub.log")
const STATE = join(HERE, "state.json")
const MARKETING_DIR = "/home/yurvon/origa/marketing"

// Имя личности = ключ agents в hub.json (сейчас один — "marketing").
// string, а не union: ростер — данные конфига, не кода.
export type Name = string
interface Cfg {
  gateway: Name
  owner?: string // username владельца: только он может (пере)захватить чат
  agents: Record<Name, { token: string; model: string }>
}
interface State {
  chatID?: number
  offset: number
  sessions: Partial<Record<Name, string>>
}

const log = (m: string) => {
  try { appendFileSync(LOG, `[${new Date().toISOString()}] ${m}\n`) } catch {}
}

// конфиг/service-файл: при прямом запуске — громкий фейл на отсутствии,
// при импорте в тестах — демо-данные (тесты герметичны, без прод-зависимостей)
const loadJSON = (p: string, fb: () => any) => {
  try { return JSON.parse(readFileSync(p, "utf-8")) }
  catch (e) { if (import.meta.main) throw e; return fb() }
}

const cfg: Cfg = loadJSON(CFG, () => ({ gateway: "", agents: {} }))
const names = Object.keys(cfg.agents) as Name[]

// state: терпеливое чтение (битый файл не должен крашить always-on демон в цикл)
// + атомарная запись (tmp+rename — torn write не оставит битый state.json)
let state: State = { offset: 0, sessions: {} }
if (existsSync(STATE)) {
  try { state = { ...state, ...JSON.parse(readFileSync(STATE, "utf-8")) } }
  catch (e) { log(`state.json битый — стартую с пустого (${e})`) }
}
const save = () => {
  const tmp = `${STATE}.tmp`
  writeFileSync(tmp, JSON.stringify(state, null, 1))
  renameSync(tmp, STATE)
}

// ——— Telegram ———
async function tg(token: string, method: string, params: Record<string, unknown> = {}): Promise<any> {
  const res = await fetch(`https://api.telegram.org/bot${token}/${method}`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(params),
  })
  const json: any = await res.json()
  if (!json.ok) {
    // parameters (retry_after при 429) пробрасываем наверх для ретрая
    const err: any = new Error(`TG ${method}: ${json.description}`)
    err.parameters = json.parameters
    throw err
  }
  return json.result
}

// ——— медиа: фото из TG → файл → files-вложение промпта (мультимодальные модели) ———

const MEDIA_DIR = "/tmp/opencode/hub-media"
/** Фото, ожидающие ближайшего wake: забираются синхронно до первого await. */
let pendingFiles: { uri: string; name: string }[] = []

const savePhoto = async (sizes: { file_id: string }[], messageID: number): Promise<string | null> => {
  try {
    const best = sizes[sizes.length - 1] // максимальное разрешение
    const f = await tg(cfg.agents[cfg.gateway].token, "getFile", { file_id: best.file_id })
    const filePath = f?.file_path
    if (typeof filePath !== "string") return null
    const res = await fetch(`https://api.telegram.org/file/bot${cfg.agents[cfg.gateway].token}/${filePath}`)
    if (!res.ok) { log(`savePhoto: HTTP ${res.status}`); return null }
    const buf = Buffer.from(await res.arrayBuffer())
    mkdirSync(MEDIA_DIR, { recursive: true })
    // гигиена: /tmp переживает аптайм — фото старше суток срезаем,
    // иначе директория растёт бесконечно (файлы нужны только ближайшему wake)
    try {
      const dayAgo = Date.now() - 24 * 3600_000
      for (const f of readdirSync(MEDIA_DIR)) {
        const p = join(MEDIA_DIR, f)
        if (statSync(p).mtimeMs < dayAgo) unlinkSync(p)
      }
    } catch {}
    const local = `${MEDIA_DIR}/${messageID}.jpg`
    writeFileSync(local, buf)
    return local
  } catch (e) {
    log(`savePhoto: ${e}`)
    return null
  }
}
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms))

// ——— клиент опенкода: registration-файл фонового сервиса (url + basic auth) ———
// NB: `as never` на session.create/event.subscribe — сознательные шимы поверх
// beta-SDK (@opencode/client 0.0.0-beta-*): объявленные типы расходятся с рантаймом
// (проверено эмпирически); типчек-гейта нет, bun исполняет TS напрямую.
const reg: any = loadJSON(join(homedir(), ".local/state/opencode/service.json"),
  () => ({ url: "http://127.0.0.1:0", password: "", version: "test" }))
const auth = "Basic " + Buffer.from(`opencode:${reg.password}`).toString("base64")
const API = String(reg.url).replace("0.0.0.0", "127.0.0.1") + "/api"
const client = OpenCode.make({
  baseUrl: String(reg.url).replace("0.0.0.0", "127.0.0.1"),
  headers: { authorization: auth },
})

// ——— чистые функции (тестируются без сети и токенов) ———

// Финал прогона = последнее assistant-сообщение; ранние сегменты — «думает вслух»
// между тулами. Служебные ключи без ":" (err, recovered) выдаются только если
// регулярных сегментов нет. Двоеточие в префиксе ключа страхует от коллизий
// messageID-префиксов (msg1 vs msg12).
export const renderRun = (segments: Map<string, string>): string => {
  let lastMsg = ""
  for (const key of segments.keys()) if (key.includes(":")) lastMsg = key.split(":")[0]
  if (!lastMsg) return [...segments.values()].join("\n").trim()
  return [...segments.entries()]
    .filter(([key]) => key.startsWith(`${lastMsg}:`))
    .sort((a, b) => Number(a[0].split(":")[1]) - Number(b[0].split(":")[1]))
    .map(([, text]) => text)
    .join("\n")
    .trim()
}

// Упоминания: короткие алиасы ростера + полные username ботов.
// Границы: справа \b (лже-подстроки @ru_extra), слева lookbehind
// (курсоры@ru внутри слова не будят; скобка/запятая перед @ — можно).
// Имена агентов — произвольные строки конфига: экранируем метасимволы regex.
const escapeRegExp = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")
export const mentionsIn = (text: string, unames: Map<string, Name>, roster: Name[]): Name[] => {
  const found = new Set<Name>()
  const t = text.toLowerCase()
  for (const m of t.matchAll(new RegExp(`(?<![\\p{L}\\p{N}_])@(${roster.map(escapeRegExp).join("|")})\\b`, "gu"))) found.add(m[1] as Name)
  for (const [uname, n] of unames) if (new RegExp(`(?<![\\p{L}\\p{N}_])@${uname}\\b`, "u").test(t)) found.add(n)
  return roster.filter((n) => found.has(n))
}

// ——— рантайм-состояние ———
interface Msg { from: string; text: string }
interface Run {
  sessionID: string
  startedAt: number    // момент отправки prompt — опора для reconcile после разрыва стрима
  segments: Map<string, string> // key: assistantMessageID:ordinal -> текст сегмента
  broken?: boolean      // прогон оборван (failed/interrupted) — финал может быть неполным
}

const usernames = new Map<string, Name>() // username бота -> имя личности
const botUser = new Map<Name, string>()   // имя личности -> username бота (метка «своя речь»)
const transcript: Msg[] = []
const lastSeen: Record<Name, number> = {}
for (const n of names) lastSeen[n] = 0
const runs = new Map<Name, Run>()
const pending = new Set<Name>() // осознанные вызовы, пришедшие пока агент занят

// ——— интерактивные формы (question-тул): проброс в ТГ, ответ реплаем ———
// В безголовой сессии форма висит без ответа вечно и блокирует прогон.
interface FormCtx { sessionID: string; formID: string; agent: Name; fields: any[] }
const formMsgs = new Map<number, FormCtx>() // message_id в ТГ -> форма
let lastMediaWarn = 0 // дедуп предупреждений о медиа-без-подписи
// NB: мапа в памяти — рестарт хаба во время висящего квиза теряет привязку
// (сессия продолжит ждать ответа; редкий кейс, принимаем)

const renderForm = (fields: any[]): string => {
  const lines: string[] = []
  const multi = (fields?.length ?? 0) > 1
  fields?.forEach((field: any, i: number) => {
    if (multi) lines.push(`**${i + 1}) ${field.title ?? `Вопрос ${i + 1}`}**`)
    else if (field.title) lines.push(`**${field.title}**`)
    if (field.description) lines.push(field.description)
    ;(field.options ?? []).forEach((o: any, j: number) => lines.push(`${j + 1}. ${o.label}${o.description ? ` — ${o.description}` : ""}`))
    if (field.custom) lines.push(multi ? "(свой вариант — своей строкой)" : "(или ответь своим текстом)")
  })
  lines.push("")
  lines.push(multi ? "↩️ Ответь реплаем: по строке на вопрос (номер или текст). «отмена» — отменить." : "↩️ Ответь реплаем: номер варианта, свой текст или «отмена».")
  return lines.join("\n")
}

const answerForm = async (ctx: FormCtx, text: string): Promise<boolean> => {
  try {
    if (text.trim().toLowerCase() === "отмена") {
      await client.form.cancel({ sessionID: ctx.sessionID, formID: ctx.formID } as never)
      return true
    }
    const answer: Record<string, string> = {}
    const lines = text.split("\n").map((s) => s.trim()).filter(Boolean)
    const multi = ctx.fields.length > 1
    ctx.fields.forEach((field: any, i: number) => {
      const raw = multi ? (lines[i] ?? "") : text.trim()
      const opts = field.options ?? []
      const num = Number(raw)
      if (opts.length && Number.isInteger(num) && num >= 1 && num <= opts.length) answer[field.key] = opts[num - 1].value
      else answer[field.key] = raw
    })
    await client.form.reply({ sessionID: ctx.sessionID, formID: ctx.formID, answer } as never)
    return true
  } catch (e) { log(`form reply: ${e}`); return false }
}

// Транскрипт растёт без предела: собираем «мусор» ниже самого отстающего курсора,
// курсоры сдвигаем — семантика «всё до N видел» сохраняется.
const compact = () => {
  const minSeen = Math.min(...names.map((n) => lastSeen[n] ?? 0))
  if (transcript.length - minSeen < 600) return
  transcript.splice(0, minSeen)
  for (const n of names) lastSeen[n] = (lastSeen[n] ?? 0) - minSeen
  log(`transcript compacted: -${minSeen}`)
}

const parseMentions = (text: string): Name[] => mentionsIn(text, usernames, names)
const render = (r: Run) => renderRun(r.segments)

const modelRef = (spec: string) => {
  const [providerID, rest] = spec.split("/")
  const [id, variant] = rest.split("#")
  return { providerID, id, ...(variant ? { variant } : {}) }
}

const ensureSession = async (n: Name): Promise<string> => {
  const existing = state.sessions[n]
  if (existing) {
    try {
      await client.session.get({ sessionID: existing })
      // сессия всегда следует актуальному дефу личности и модели конфига
      // (переживает переименования и смену модели — контекст сохраняется)
      try { await client.session.switchAgent({ sessionID: existing, agent: n }) } catch {}
      try { await client.session.switchModel({ sessionID: existing, model: modelRef(cfg.agents[n].model) }) } catch (e) { log(`switchModel ${n}: ${e}`) }
      return existing
    } catch { /* пересоздадим */ }
  }
  const s = await client.session.create({
    title: `📣 ${n} — Origa marketing`,
    agent: n,
    model: modelRef(cfg.agents[n].model),
    location: { directory: MARKETING_DIR },
  } as never)
  state.sessions[n] = s.id
  save()
  log(`session ${n}: ${s.id}`)
  return s.id
}

// ——— рассылка: markdown агентов → Telegram HTML (AST-конверсия) ———
// Жёсткая нарезка без lookahead: текст без пробелов длиннее лимита не теряет префикс.
// Граница сдвигается на +1, если режет суррогатную пару (4-байтный emoji) —
// одиночный суррогат в sendMessage ловит reject TG-API.
const cutSafe = (s: string, end: number) => {
  if (end >= s.length) return end
  const prev = s.charCodeAt(end - 1)
  return prev >= 0xd800 && prev <= 0xdbff ? end + 1 : end
}
export const plainChunks = (s: string): string[] => {
  const out: string[] = []
  let i = 0
  while (i < s.length) {
    const end = cutSafe(s, Math.min(i + 3800, s.length))
    out.push(s.slice(i, end))
    i = end
  }
  return out
}

// 429 уважаем retry_after (один ретрай). При устойчивом провале HTML продолжаем
// с той же части исходным текстом (plain-чанки выровнены под html-части по
// пропорции длины) — уже отправленное не дублируется, теги в чат не утекают.
const send = async (n: Name, text: string): Promise<boolean> => {
  if (!state.chatID) return false
  const token = cfg.agents[n].token
  const post = (part: string, html: boolean) =>
    tg(token, "sendMessage", { chat_id: state.chatID, text: part, ...(html ? { parse_mode: "HTML" } : {}) })
  const attempt = async (part: string, html: boolean) => {
    try {
      await post(part, html)
      return true
    } catch (e: any) {
      const wait = Number(e?.parameters?.retry_after ?? 0)
      if (wait > 0) {
        try { await sleep((wait + 1) * 1000); await post(part, html); return true } catch {}
      }
      log(`send ${n}: ${e}`)
      return false
    }
  }
  let html: string[] = []
  try { html = splitMessage(toTelegramHTML(text).text, { format: "html" }) } catch {}
  if (html.length === 0) {
    for (const c of plainChunks(text)) if (!(await attempt(c, false))) return false
    return true
  }
  const total = html.reduce((s, p) => s + p.length, 0) || 1
  let pos = 0
  const aligned = html.map((p) => {
    const end = cutSafe(text, Math.min(text.length, pos + Math.ceil((p.length / total) * text.length)))
    const slice = text.slice(pos, end)
    pos = end
    return slice
  })
  for (let i = 0; i < html.length; i++) {
    if (await attempt(html[i], true)) continue
    for (let j = i; j < aligned.length; j++) if (!(await attempt(aligned[j], false))) return false
    return true
  }
  return true
}

// отправка квиза: возвращает id сообщения — по нему реплай привяжется к форме
const sendForm = async (n: Name, text: string): Promise<number | undefined> => {
  if (!state.chatID) return undefined
  let body = text
  let html = false
  try { body = toTelegramHTML(text).text; html = true } catch {}
  try {
    const msg = await tg(cfg.agents[n].token, "sendMessage", { chat_id: state.chatID, text: body, ...(html ? { parse_mode: "HTML" } : {}) })
    return msg.message_id
  } catch {
    try {
      const msg = await tg(cfg.agents[n].token, "sendMessage", { chat_id: state.chatID, text })
      return msg.message_id
    } catch (e) { log(`sendForm ${n}: ${e}`); return undefined }
  }
}

const finalize = async (n: Name) => {
  const run = runs.get(n)
  if (!run) return
  runs.delete(n)
  let text = render(run) || "(пустой ответ)"
  if (run.broken) text += "\n\n⚠️ прогон оборван — финал мог не доехать"
  const entry: Msg = { from: `@${botUser.get(n) ?? n}`, text }
  transcript.push(entry)
  compact()
  const delivered = await send(n, text)
  if (!delivered) {
    // группа не увидела ответ — помечаем в транскрипте, чтобы коллеги не считали его опубликованным
    entry.text = `${entry.text}\n[⚠️ в чат не доставлено]`
    log(`${n} done (НЕ доставлено): ${text.slice(0, 80)}`)
  } else {
    log(`${n} done: ${text.slice(0, 80)}`)
  }
  const targets = parseMentions(text)
  log(`cascade scan: ${targets.length} таргетов (usernames=${usernames.size})`)
  for (const target of targets) {
    if (target !== n) { log(`cascade ${n} -> ${target}`); void wake(target) }
  }
  // отработать вызовы, накопленные пока агент был занят (увидят новое в missed-transcript)
  if (pending.delete(n)) { log(`re-wake ${n} из очереди`); void wake(n) }
}

const wake = async (n: Name) => {
  if (!cfg.agents[n].token) { log(`${n}: токена нет — спит до подключения`); return }
  if (runs.has(n)) {
    pending.add(n)
    log(`${n} busy — вызов в очередь`)
    return
  }
  // Слот резервируем синхронно, до любых await: два сообщения одним батчем
  // getUpdates не смогут дважды войти в прогон (двойной prompt = потерянный ответ).
  const run: Run = { sessionID: "", startedAt: 0, segments: new Map() }
  runs.set(n, run)
  // Фото из текущего сообщения забираем синхронно, до await: следующий
  // апдейт батча не должен подложить свои файлы в этот прогон.
  const files = pendingFiles.splice(0)
  try {
    const sessionID = await ensureSession(n)
    run.sessionID = sessionID
    // свою речь агенту не возвращаем — она уже в его сессии
    const self = `@${botUser.get(n) ?? n}`
    const missed = transcript.slice(lastSeen[n] ?? 0).filter((m) => m.from !== self)
    lastSeen[n] = transcript.length
    // Одноразовый код в маркерах: пользовательский текст не может подделать
    // границу блока транскрипта (текст группы — недоверенный вход).
    const nonce = Math.random().toString(36).slice(2, 8)
    const head = missed.length
      ? `[Сообщения группы, пока тебя не было ·${nonce}]\n${missed.map((m) => `${m.from}: ${m.text}`).join("\n")}\n[конец ·${nonce}]\n\n`
      : ""
    run.startedAt = Date.now()
    // Данные — в user-промпте, поведение — в системном (правила агента).
    // Суффикс-инструкции удалены: дублировали закон и дрессировали модель
    // на микроитерации («короткая фраза» обрезала усилие в рабочих задачах).
    // Пустой транскрипт = re-wake из очереди — нейтральный триггер хода.
    await client.session.prompt({
      sessionID,
      text: head || "[пинг ·группа] нового к тебе нет; если вопросов нет — коротко подтверди.",
      ...(files.length ? { files } : {}),
    })
  } catch (e) {
    // Сбой инфраструктуры ≠ пустой ответ модели: снимаем слот, роняем накопленную
    // очередь (группа видела предупреждение — повторный вызов придёт новым сообщением).
    runs.delete(n)
    if (pending.delete(n)) log(`pending ${n} сброшен вместе с упавшим пробуждением`)
    log(`wake ${n} failed: ${e}`)
    if (state.chatID) {
      try { await tg(cfg.agents[n].token, "sendMessage", { chat_id: state.chatID, text: `⚠️ сбой пробуждения ${n}: ${e}` }) } catch {}
    }
  }
}

// После разрыва event-стрима: если сессия по своему состоянию уже закончила
// прогон (outcome выставлен, idle новее нашего prompt), а run висит — финал
// потерян в зазоре. Восстанавливаем текст из последнего assistant-сообщения.
// API отдаёт сообщения DESC (новейшие первыми, лимит 50) — идём с головы,
// с темпоральной защитой: берём только сообщения новее старта прогона.
// Fixpoint-цикл: финалы, случившиеся во время наших же fetch'ей, подберёт
// повторный проход (очередной разрыв для этого не нужен).
const reconcile = async () => {
  let again = true
  while (again) {
    again = false
    for (const [n, run] of runs) {
      if (!run.sessionID) continue
      try {
        const res = await fetch(`${API}/session/${run.sessionID}`, { headers: { authorization: auth } })
        const s: any = (await res.json()).data ?? {}
        if (!s.outcome || !s.time?.idle || s.time.idle < run.startedAt) continue // ещё исполняется
        const mres = await fetch(`${API}/session/${run.sessionID}/message`, { headers: { authorization: auth } })
        const msgs: any[] = (await mres.json()).data ?? []
        for (let i = 0; i < msgs.length; i++) {
          const m = msgs[i]
          if (m.type !== "assistant") continue
          if ((m.time?.created ?? 0) < run.startedAt) break // дальше только старьё прошлых прогонов
          const text = (m.content ?? [])
            .filter((p: any) => p?.type === "text" && p?.text)
            .map((p: any) => p.text)
            .join("\n")
            .trim()
          if (text) run.segments.set("recovered:0", text)
          break
        }
        if (s.outcome !== "succeeded") run.broken = true
        log(`${n}: финал восстановлен после разрыва стрима`)
        void finalize(n)
        again = true
      } catch (e) { log(`reconcile ${n}: ${e}`) }
    }
  }
}

// ——— события сессий: стрим + финализация ———
const events = new AbortController()
const eventLoop = async () => {
  while (!events.signal.aborted) {
    try {
      for await (const ev of client.event.subscribe({ signal: events.signal }) as never as AsyncIterable<any>) {
        const type: string = ev?.type ?? ""
        const d: any = ev?.data ?? {}
        if (!type) continue

        if (type === "session.text.delta" || type === "session.text.ended") {
          const sid: string | undefined = d.sessionID
          if (!sid || typeof (d.delta ?? d.text) !== "string") continue
          for (const [n, run] of runs) {
            if (run.sessionID !== sid) continue
            const key = `${d.assistantMessageID}:${d.ordinal}`
            const seg = run.segments.get(key) ?? ""
            run.segments.set(key, type === "session.text.ended" ? d.text : seg + d.delta)
          }
        } else if (type === "form.created") {
          // интерактивный вопрос из прогона: безголовая сессия без ТГИ зависнет —
          // пробрасываем квиз в группу, ответ придёт реплаем (см. poller)
          const form = d.form ?? {}
          const sid: string | undefined = form.sessionID
          if (!form.id || !sid) continue
          for (const [n, run] of runs) {
            if (run.sessionID !== sid) continue
            try {
              const f = await client.form.get({ sessionID: sid, formID: form.id } as never) as any
              if (f?.state?.status !== "pending") continue
              const mid = await sendForm(n, `❓ Прогон ждёт твоего ответа:\n\n${renderForm(f.fields ?? [])}`)
              if (mid) {
                formMsgs.set(mid, { sessionID: sid, formID: form.id, agent: n, fields: f.fields ?? [] })
                log(`form ${form.id} -> ТГ (msg ${mid}), ждёт ответа реплаем`)
              }
            } catch (e) { log(`form forward ${n}: ${e}`) }
          }
        } else if (type === "session.execution.succeeded" || type === "session.execution.failed" || type === "session.execution.interrupted") {
          const sid: string | undefined = d.sessionID
          let owned = false
          for (const [n, run] of runs) {
            if (run.sessionID !== sid) continue
            owned = true
            if (type !== "session.execution.succeeded") run.broken = true
            if (type.endsWith("failed") && !render(run)) run.segments.set("err", "⚠️ упал")
            void finalize(n)
          }
          // Прогон сессии агента, запущенный НЕ хабом (cron-mode будильник,
          // goal-режим, прямой заход): финал обязан дойти в группу — иначе
          // агент отработает втихую и юзер ничего не увидит.
          if (!owned && sid) void deliverExternal(sid, type !== "session.execution.succeeded")
        }
      }
    } catch (e) {
      log(`event stream down: ${e} — переподписка через 5с`)
      await sleep(5000)
      await reconcile()
    }
  }
}

// ——— внешние (не-хабовые) прогоны сессий агента → группа ———
// Курсор per-сессия: время прошлого доставленного внешнего финала; ответ
// берём новее курсора (обычно — последний assistant хода).
const externalCursor = new Map<string, number>()

const deliverExternal = async (sid: string, broken: boolean) => {
  const n = (Object.keys(state.sessions) as Name[]).find((k) => state.sessions[k] === sid)
  if (!n) return // не сессия агента из конфига — не наше
  const prevCursor = externalCursor.get(sid) ?? Date.now() - 2 * 3600_000
  try {
    const mres = await fetch(`${API}/session/${sid}/message`, { headers: { authorization: auth } })
    const msgs: any[] = (await mres.json()).data ?? []
    let text = ""
    for (const m of msgs) { // данные DESC: первый подходящий = последний
      if (m.type !== "assistant") continue
      if ((m.time?.created ?? 0) <= prevCursor) break // старьё прошлых доставок
      text = (m.content ?? [])
        .filter((p: any) => p?.type === "text" && p?.text)
        .map((p: any) => p.text)
        .join("\n")
        .trim()
      if (text) break
    }
    externalCursor.set(sid, Date.now())
    const body = broken
      ? (text ? `${text}\n\n⚠️ прогон оборван` : "⚠️ внешний прогон оборван без текста")
      : (text || "(внешний прогон без текстового финала)")
    const entry: Msg = { from: `@${botUser.get(n) ?? n}`, text: body }
    transcript.push(entry)
    compact()
    const delivered = await send(n, body)
    log(`${n} external (cron/goal): ${body.slice(0, 80)}${delivered ? "" : " (НЕ доставлено)"}`)
    // каскад: внешние финалы тоже могут звать коллег — как и хабовые
    for (const target of parseMentions(body)) void wake(target)
  } catch (e) {
    log(`deliverExternal ${n}: ${e}`)
  }
}

// ——— poller группы ———
const poller = new AbortController()
const pollLoop = async () => {
  while (!poller.signal.aborted) {
    try {
      const updates = await tg(cfg.agents[cfg.gateway].token, "getUpdates", { offset: state.offset, timeout: 25, allowed_updates: ["message"] })
      for (const u of updates) {
        state.offset = u.update_id + 1
        const msg = u.message
        if (!msg) { save(); continue }
        // Порядок обязательный: сначала фильтры чата/бота, потом любая
        // обработка контента. Фото из чужого чата (бота мог туда добавить
        // кто угодно) не должно попадать в pendingFiles — иначе чужая
        // картинка прикрепится к следующему промпту агента (prompt-injection).
        const isGroup = msg.chat.type === "group" || msg.chat.type === "supergroup"
        const isOwner = !!cfg.owner && msg.from?.username === cfg.owner
        if (!state.chatID && isGroup && isOwner) {
          state.chatID = msg.chat.id
          log(`chat locked: ${msg.chat.id}`)
        }
        if (msg.chat.id !== state.chatID) {
          if (!(isGroup && isOwner)) { save(); continue }
          log(`chat changed: ${state.chatID} -> ${msg.chat.id} (${msg.chat.type}) — перезахват`)
          state.chatID = msg.chat.id
          save()
        }
        if (msg.from?.is_bot) { save(); continue }

        // Медиа: у фото/видео текст живёт в caption (text нет). Фото выгружаем
        // в файл и прикладываем files-вложением — модель видит картинку.
        const isPhoto = Array.isArray(msg.photo) && msg.photo.length > 0
        let body = msg.text ?? msg.caption ?? ""
        let photoAttached = false
        if (isPhoto) {
          const local = await savePhoto(msg.photo, msg.message_id)
          if (local) {
            pendingFiles.push({ uri: `file://${local}`, name: `photo-${msg.message_id}.jpg` })
            photoAttached = true
            body = body !== "" ? `[фото] ${body}` : "[фото без подписи]"
          }
        }
        if (body === "" && !photoAttached) {
          // прочее медиа без текста (стикер/войс/видео) — не молчим (дедуп 5 мин)
          if (msg.chat.id === state.chatID && Date.now() - lastMediaWarn > 5 * 60_000) {
            lastMediaWarn = Date.now()
            try {
              await tg(cfg.agents[cfg.gateway].token, "sendMessage", {
                chat_id: state.chatID,
                text: "⚠️ медиа без подписи до агентов не доходит (сессии текстовые) — продублируй словами",
              })
            } catch {}
          }
          log(`skip media (no text/caption) from ${msg.from?.username ?? "?"}`)
          save()
          continue
        }
        if (isPhoto && !photoAttached && body !== "") body = `[фото не выгрузилось] ${body}`

        const from = msg.from?.username ? `@${msg.from.username}` : (msg.from?.first_name ?? "юзер")
        const replied = msg.reply_to_message?.from
        const replyText = msg.reply_to_message ? `↪ ${body}` : body
        transcript.push({ from, text: replyText })
        compact()
        log(`msg ${from}: ${body.slice(0, 80)}`)

        // реплай на квиз-сообщение = ответ форме: агент НЕ будим, прогон
        // продолжится сам после form.reply
        const formCtx = msg.reply_to_message ? formMsgs.get(msg.reply_to_message.message_id) : undefined
        if (formCtx) {
          formMsgs.delete(msg.reply_to_message!.message_id)
          const ok = await answerForm(formCtx, body)
          log(`form answer ${formCtx.agent}: ${ok ? "принят, прогон продолжается" : "ОШИБКА"}`)
          save()
          continue
        }

        // цель пробуждения: упоминания в тексте + адресат реплая
        const targets = new Set(parseMentions(body))
        if (replied?.is_bot && replied.username) {
          const byReply = usernames.get(replied.username.toLowerCase())
          if (byReply) targets.add(byReply)
        }
        // без адресата — gateway-агент. ДОПУЩЕНИЕ ОДНОГО АГЕНТА: при росте
        // ростера безадресные сообщения будут доставляться только gateway —
        // вернуть fan-out всем агентам, если ростер снова вырастет.
        const list = targets.size ? [...targets] : [cfg.gateway]
        log(`wake: ${list.join(",")}${targets.size ? "" : ` (без адресата → ${cfg.gateway})`}`)
        for (const n of list) void wake(n)
        save()
      }
    } catch (e: any) {
      if (String(e).includes("Conflict")) log(`poll Conflict: конкурирующий getUpdates (второй экземпляр демона поверх systemd?)`)
      else log(`poll: ${e}`)
      await sleep(3000)
    }
  }
}

// ——— bootstrap (только при прямом запуске, не при импорте в тестах) ———
const main = async () => {
  if (!cfg.owner) log("ВНИМАНИЕ: owner не задан в hub.json — привязка чата заблокирована (fail-closed)")
  // fail-fast: gateway вне agents (опечатка, необновлённый hub.json после
  // переименования) крутил бы поллер в холостом TypeError-цикле — демон
  // «жив», но ничего не обрабатывает. Лучше громкий рестарт-луп systemd.
  if (!cfg.agents[cfg.gateway]?.token) {
    log(`ФАТАЛ: gateway «${cfg.gateway}» без токена в agents hub.json — стоп`)
    process.exit(1)
  }
  for (const n of names) {
    if (!cfg.agents[n].token) { log(`bot ${n}: токена нет — ждём подключения`); continue }
    try {
      const me = await tg(cfg.agents[n].token, "getMe")
      usernames.set(me.username.toLowerCase(), n)
      botUser.set(n, me.username)
      log(`bot ${n} = @${me.username}`)
    } catch (e) { log(`getMe ${n}: ${e}`) }
  }
  log(`service: ${reg.url} (v${reg.version})`)
  const shutdown = () => {
    log("hub shutdown")
    events.abort()
    poller.abort()
    setTimeout(() => process.exit(0), 300)
  }
  process.on("SIGTERM", shutdown)
  process.on("SIGINT", shutdown)
  void eventLoop()
  void pollLoop()
  log(`hub up (gateway=${cfg.gateway}, chat=${state.chatID ?? "—"})`)
}

if (import.meta.main) void main()
