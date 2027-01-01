import { expect } from "@playwright/test";
import { When, Then, Given } from "../fixtures";
import { getAppBaseUrl } from "../../config";
import { awaitHandVisible } from "../../helpers/lesson";
import {
  countReviewedCounterBindings,
  readPersistedUser,
  reviewedCounterBindingNumbers,
} from "../../helpers/indexeddb";
import { attachPageDiagnostics } from "./counter.steps-part-a.ts";
import "./counter.steps-part-b.ts";
import "./counter.steps-part-c.ts";
import "./counter.steps-part-d.ts";
import "./counter.steps-part-e.ts";
import "./counter.steps-part-f.ts";





export { attachPageDiagnostics };
import "./counter.steps-part-a.ts";




/// Временная диагностика (issue #417, day-1 flake): собирает консоль и
/// pageerror текущей страницы и прикладывает к отчёту — упавший сценарий
/// покажет WASM-панику вместо молчаливого таймаута.




/// Показ руки: жмём «Дальше», пока не встретим слайд счётного суффикса
/// (issue #415: миграция заводит counter-карту из слова «一本»; в маленьком
/// пуле рука содержит и слово, и счётчик — слайд гарантированно в показе).








/// Подготовка состояния «пачка готова»: сид руки с прошедшей датой.
/// КОНТРАКТ: инъекция завязана на persisted-схему HybridUserRepository
/// (db=origa, store=users, вложенная JSON-строка) — при рефакторинге
/// хранилища шаг требует синхронной правки.
/// (семантика due, связки-новички) — «следующий день» без перемотки часов.










// Пачка связок — одна карта общего счётчика урока (uwuwu#2995): пока
// пачка на экране, счётчик не двигается.



















