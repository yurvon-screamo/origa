import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

/**
 * Contour contract for the OAuth login telemetry (uwuwu#2594 D-class,
 * ADR-054 §5): the three OAuth buttons fire `login_<provider>` through a
 * programmatic `queue_login_event` as the FIRST statement of their
 * `on:click` handler, before `spawn_local` navigates away to the
 * provider. A declarative `data-umami-event` attribute raced that
 * navigation and lost the event whenever the tracker had not executed.
 *
 * The DOM pin proves the attributes are gone and the wasm pin calls
 * `queue_login_event` directly — neither reads the click-handler
 * call sites, so deleting or reordering any of the three lines used to
 * leave every contour green. This contract reads the shipped source
 * (precedent: `telemetry-contour-contract.test.ts` reads ci.yml) and
 * checks each handler's first instruction.
 */
const source = readFileSync(
  new URL("../origa_ui/src/pages/login/oauth_buttons.rs", import.meta.url),
  "utf8",
);

const HANDLER_MARKER = "on:click=move |_: leptos::ev::MouseEvent| {";

/** The brace-balanced body of every `on:click` handler in the file. */
function handlerBlocks(): string[] {
  const blocks: string[] = [];
  let from = 0;
  for (;;) {
    const at = source.indexOf(HANDLER_MARKER, from);
    if (at < 0) break;
    const start = at + HANDLER_MARKER.length;
    // The marker ends with the opening brace of the handler body; balance
    // braces from there so nested blocks do not end the body early.
    let depth = 0;
    let end = -1;
    for (let i = start - 1; i < source.length; i++) {
      const ch = source[i];
      if (ch === "{") depth++;
      if (ch === "}") {
        depth--;
        if (depth === 0) {
          end = i;
          break;
        }
      }
    }
    assert.ok(end > start, "on:click handler body is unterminated");
    blocks.push(source.slice(start, end));
    from = end + 1;
  }
  return blocks;
}

/** The provider an OAuth handler navigates to (its `open_oauth_url` call). */
function providerOf(block: string): string | null {
  const match = block.match(/open_oauth_url\(OAuthProvider::(\w+)/);
  return match ? match[1] : null;
}

test("oauth_buttons.rs declares one on:click handler per OAuth provider", () => {
  const providers = handlerBlocks().map(providerOf).sort();
  assert.deepEqual(
    providers,
    ["Apple", "Google", "Yandex"],
    "exactly one click handler per OAuth provider expected",
  );
});

for (const provider of ["Apple", "Google", "Yandex"]) {
  test(`OAuth ${provider} click handler queues login_${provider.toLowerCase()} before spawn_local`, () => {
    const block = handlerBlocks().find(
      (candidate) => providerOf(candidate) === provider,
    );
    assert.ok(block, `click handler for ${provider} must exist`);

    const statements = block
      .split("\n")
      .map((line) => line.trim())
      .filter((line) => line.length > 0);
    assert.equal(
      statements[0],
      `queue_login_event(OAuthProvider::${provider});`,
      `${provider} handler must queue its login event as the first statement`,
    );
    const queueAt = block.indexOf(
      `queue_login_event(OAuthProvider::${provider});`,
    );
    const spawnAt = block.indexOf("spawn_local");
    assert.ok(
      queueAt >= 0 && spawnAt > queueAt,
      `${provider}: queue_login_event must precede spawn_local`,
    );
  });
}
