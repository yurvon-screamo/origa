// Part of `shots.ts`, extracted without behavior change (uwuwu#3493).
import { join } from "node:path";
import { listDescriptors } from "../shots/inventory.generated.ts";
import type { Options } from "./shots";

export function validateCaptureOptions(options: Options): string | null {
  const known = new Set(listDescriptors().map((descriptor) => descriptor.id));
  const unknown = options.scenario.filter((id) => !known.has(id));
  if (options.scenario.length === 0) {
    return "Укажите сценарий: --scenario <id>[,<id>]";
  }
  if (unknown.length > 0) {
    return `Неизвестные сценарии: ${unknown.join(", ")}. Известные: ${[...known].join(", ")}`;
  }
  if (options.fileIssues && !options.upload) {
    return "--file-issues требует --upload: ишью нужна публичная ссылка на скрин из CDN";
  }
  if (options.proof && !options.base) {
    return "--proof требует --base: proof сравнивает кадры с базовым ref";
  }
  if (options.base && !options.proof) {
    return "--base требует --proof: сравнение без proof не пишется в PR";
  }
  if (options.scope && !options.proof) {
    return "--scope требует --proof";
  }
  if (
    options.scope &&
    options.scope !== "full" &&
    options.scope !== "partial"
  ) {
    return "--scope принимает full или partial";
  }
  if (
    options.proof &&
    !/^docs\/store-screenshots\/proofs\/issue-\d+(?:-\d+)?\.json$/.test(
      options.proof,
    )
  ) {
    return "--proof должен быть docs/store-screenshots/proofs/issue-<номер задачи>[-<n>].json";
  }
  if (options.proof && !options.registry) {
    return "--proof несовместим с --no-registry: proof пишет кадры в документационный контур";
  }
  return null;
}
