import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";

/** Env knobs the corpus resolver reads; injected in tests, never mutated. */
export interface CorpusEnv {
  ORIGA_CDN_CACHE_DIR?: string;
  ORIGA_CDN_DIR?: string;
  HOME?: string;
  USERPROFILE?: string;
}

function nonEmpty(value: string | undefined): string | undefined {
  return value ? value : undefined;
}

/**
 * Resolves the local CDN corpus directory.
 *
 * This mirrors the serving chain in `shots/config.ts` (`resolveCdnSource`):
 * the app under test is served exactly that corpus and imports it during
 * onboarding, so the word this helper reads must come from the same place.
 * An empty string counts as unset at every level.
 *
 * The chain is not imported from `resolveCdnSource` because that helper has
 * `??` semantics (an empty `ORIGA_CDN_CACHE_DIR` blocks fallthrough), demotes
 * a missing directory to the production CDN with `cacheDir: null`, and gates
 * on `existsSync` — all three hide the resolved address this helper must
 * name loudly when the corpus is absent.
 *
 * The home level follows `origa/src/corpus.rs`: `HOME`, then `USERPROFILE`,
 * and with both unset/empty the relative fallback `origa-cdn` (unlike
 * `resolveCdnSource`, which defaults to `os.homedir()`).
 */
export function resolveCorpusDir(env: CorpusEnv = process.env): string {
  const explicit =
    nonEmpty(env.ORIGA_CDN_CACHE_DIR) ?? nonEmpty(env.ORIGA_CDN_DIR);
  if (explicit) {
    return explicit;
  }
  const home = nonEmpty(env.HOME) ?? nonEmpty(env.USERPROFILE);
  return home ? join(home, "origa-cdn") : "origa-cdn";
}

/**
 * Reads a stable vocabulary word from the N1 well-known set shipped on the
 * CDN (the same corpus the app imports during onboarding). Stress
 * assertions use corpus-derived data instead of hardcoded words, so
 * dictionary refreshes cannot break the test.
 *
 * The word is picked deterministically (the middle entry) to stay clear of
 * any first/last-position quirks in rendering. A missing corpus file is a
 * loud setup error naming the resolved path — there is no silent skip.
 */
export function corpusWordFromCdn(env: CorpusEnv = process.env): string {
  const path = resolve(
    join(resolveCorpusDir(env), "well_known_set", "jlpt_n1.json"),
  );
  let raw: string;
  try {
    raw = readFileSync(path, "utf8");
  } catch (error) {
    throw new Error(
      `N1 corpus not found at ${path}: seed the local corpus ` +
        `(set $ORIGA_CDN_DIR or seed ~/origa-cdn; AGENTS.md -> "Local corpus")`,
      { cause: error },
    );
  }
  const data = JSON.parse(raw) as { words: string[] };
  const words = data.words;
  if (!Array.isArray(words) || words.length === 0) {
    throw new Error(`N1 corpus at ${path} has no words`);
  }
  return words[Math.floor(words.length / 2)];
}
