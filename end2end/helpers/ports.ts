import { createServer } from "node:net";

/** An occupied harness port: a hard stop, never a fallback to another port. */
export class PortInUseError extends Error {
  readonly port: number;

  constructor(port: number) {
    super(
      `порт ${port} уже занят — остановите свой stale-процесс или задайте E2E_*_PORT явно; чужой процесс не трогайте; авто-подбор порта запрещён`,
    );
    this.name = "PortInUseError";
    this.port = port;
  }
}

/**
 * Refuses to use a port held by another process.
 *
 * The harness derives a deterministic port trio from the checkout path. A
 * collision between two checkouts must stop the run before any server
 * starts: Playwright's `reuseExistingServer` would otherwise turn the
 * stranger into "our" server and the tests would run against a foreign
 * bundle. No fallback to the next free port — the app bundle bakes the
 * service URLs at build time, so a shifted port changes the contract the
 * tests were written against.
 */
export function assertPortAvailable(port: number): Promise<void> {
  return new Promise((resolve, reject) => {
    const server = createServer();
    server.once("error", (error: NodeJS.ErrnoException) => {
      if (error.code === "EADDRINUSE") {
        reject(new PortInUseError(port));
        return;
      }
      reject(error);
    });
    server.listen({ host: "127.0.0.1", port }, () => {
      server.close(() => resolve());
    });
  });
}

/** Waits briefly for a stale process of the same checkout to release its port. */
export async function waitForPortAvailable(
  port: number,
  attempts = 10,
  intervalMs = 100,
): Promise<void> {
  for (let attempt = 0; attempt < attempts; attempt++) {
    try {
      await assertPortAvailable(port);
      return;
    } catch (error) {
      if (!(error instanceof PortInUseError) || attempt === attempts - 1) {
        throw error;
      }
      await new Promise((resolve) => setTimeout(resolve, intervalMs));
    }
  }
}
