// Part of `shots.ts`, extracted without behavior change (uwuwu#3493).
import { localProofContext, runCoverage, runStore } from "./shots-commands.ts";
import { examStaticCommand } from "./shots-exam-static.ts";
import { regenerateInventory } from "./gen-inventory.ts";
import { run, parseOptions } from "./shots-part-a.ts";
import {
  end2endRoot,
  examReportCommand,
  fileFindings,
} from "./shots-part-c.ts";
import {
  repoRoot,
  headCommit,
  listCommand,
  proofCommits,
  readRunManifests,
} from "./shots-part-d.ts";
import {
  dropPublishedCommand,
  writeCaptureEntries,
  runDriver,
  foreignRunDirectory,
} from "./shots-part-e.ts";
import {
  CDN_HOST,
  CDN_BUCKET,
  CDN_ENDPOINT,
  CDN_PROFILE,
  DEFAULT_APP_BASE_URL,
  storeCommand,
  reportCaptureEntries,
  captureRefusal,
  readManifestEntries,
  uploadEntry,
  renderMarkdown,
  usage,
} from "./shots-part-f.ts";
import { captureCommand } from "./shots-part-g.ts";
import type { Options } from "./shots";

export async function coverageCommand(options: Options): Promise<number> {
  if (options.runProvided && !options.run) {
    throw new Error("coverage --run needs a directory");
  }
  return await runCoverage(
    options,
    readManifestEntries,
    options.run ? localProofContext(options.run) : undefined,
  );
}

export async function main(): Promise<number> {
  const [command, ...rest] = process.argv.slice(2);
  try {
    switch (command) {
      case "list":
        return listCommand();
      case "coverage":
        return await coverageCommand(parseOptions(rest));
      case "store":
        return await storeCommand(parseOptions(rest));
      case "capture":
        return await captureCommand(parseOptions(rest));
      case "drop-published":
        return await dropPublishedCommand(parseOptions(rest));
      case "gen-inventory":
        await regenerateInventory(false);
        console.log("inventory.generated.ts перегенерирован из inventory.toml");
        return 0;
      case "exam-static":
        return await examStaticCommand(parseOptions(rest), {
          end2endRoot,
          repoRoot,
        });
      default:
        return usage();
    }
  } catch (error) {
    console.error(error instanceof Error ? error.message : String(error));
    return 1;
  }
}
