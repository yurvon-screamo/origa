import { spawnSync } from "node:child_process";
import { end2endRoot } from "./paths";

/**
 * Reset the fixture admin password before TrailBase starts so every run
 * begins with known credentials. A failed reset is fatal: continuing would
 * leave the fixture in an unknown state and surface the cause much later,
 * in whichever test happened to hit authentication first.
 */
export function setAdminPassword(): void {
  const email = process.env.ORIGA_ADMIN_EMAIL || "admin@localhost";
  const password = process.env.ORIGA_ADMIN_PASSWORD;

  if (!password) {
    throw new Error(
      "ORIGA_ADMIN_PASSWORD is not set. Configure it in end2end/.env before running E2E.",
    );
  }

  // Argument list, not a shell string: the password must not become part
  // of an error message or a shell command line. spawnSync reports the exit
  // status without throwing an error whose message embeds the arguments.
  const result = spawnSync(
    "trail",
    ["user", "change-password", email, password],
    {
      cwd: `${end2endRoot}/trailbase-fixture`,
      encoding: "utf8",
      timeout: 10_000,
    },
  );

  if (result.error || result.status !== 0) {
    const status = result.status ?? "unknown";
    const stderr = String(result.stderr ?? "")
      .trim()
      .replaceAll(password, "[redacted]");
    throw new Error(
      `Failed to change admin password for ${email}: trail exited with ${status}${stderr ? `: ${stderr}` : ""}. E2E run aborted.`,
    );
  }
}
