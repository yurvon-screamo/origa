// Процессы gh/git с таймаутом; падение — исключение с хвостом вывода.
import { ORIGA, SPAWN_TIMEOUT_MS } from "./config";

export async function sh(cmd: string[]): Promise<string> {
  const proc = Bun.spawn({ cmd, cwd: ORIGA, stdout: "pipe", stderr: "pipe" });
  const killer = setTimeout(() => proc.kill(), SPAWN_TIMEOUT_MS);
  const [out, err] = await Promise.all([
    new Response(proc.stdout).text(),
    new Response(proc.stderr).text(),
  ]);
  const code = await proc.exited;
  clearTimeout(killer);
  if (code !== 0)
    throw new Error(
      `${cmd[0]} (${code}): ${(err.trim() || out.trim()).slice(0, 200)}`,
    );
  return out.trim();
}

/** Команда, которой разрешено падать (например, удаление уже отсутствующего). */
export async function shOk(cmd: string[]): Promise<boolean> {
  try {
    await sh(cmd);
    return true;
  } catch {
    return false;
  }
}
