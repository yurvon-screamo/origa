#!/usr/bin/env node
/**
 * `npm run gen-references [-- --check]`
 *
 * Rewrites the «План и факт» blocks of the feature READMEs from
 * `documentation/design-references.toml`; `--check` only verifies them and
 * exits non-zero on drift. The logic lives in `shots/design-references.ts`.
 *
 * A script of its own, not a `shots` subcommand: `scripts/shots.ts` is a
 * shared input of the scoped frames' source digest, and an import added
 * there would declare every scoped frame stale.
 */
import { repoRoot } from "../shots/config.ts";
import { generateDesignReferences } from "../shots/design-references.ts";

async function main(): Promise<number> {
  const check = process.argv.includes("--check");
  try {
    const result = await generateDesignReferences(repoRoot, check);
    if (check) {
      if (result.drift.length > 0) {
        console.error(
          `Блоки «План и факт» отстали от таблицы: ${result.drift.join(", ")}`,
        );
        return 1;
      }
      console.log(
        `Блоки «План и факт» соответствуют design-references.toml (строк: ${result.rows})`,
      );
      return 0;
    }
    console.log(
      result.written.length === 0
        ? "Блоки «План и факт» без изменений"
        : `Блоки «План и факт» перегенерированы: ${result.written.join(", ")}`,
    );
    return 0;
  } catch (error) {
    console.error(error instanceof Error ? error.message : String(error));
    return 1;
  }
}

process.exitCode = await main();
