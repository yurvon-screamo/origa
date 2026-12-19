import assert from "node:assert/strict";
import { mock, test } from "node:test";

import {
  bakedEndpoints,
  chunksOf,
  detectBakedEndpoints,
  scanBundle,
  verifyBakedUrls,
} from "./bundle.ts";

const INDEX =
  '<html><script src="origa_ui-abc123.js"></script>' +
  '<link rel="modulepreload" href="origa_ui-abc123.wasm"></html>';

async function mockBundle(...text: string[]): Promise<string[]> {
  return await scanBundle(INDEX, async () => Buffer.from(text.join("\0")));
}

test("a bundle mock with foreign ports fails both endpoint checks", async () => {
  const chunks = await mockBundle(
    "http://localhost:4000",
    "http://localhost:8080",
  );

  const errors = verifyBakedUrls(chunks, {
    trailbaseUrl: "http://localhost:14000",
    cdnBaseUrl: "http://localhost:18080",
  });

  assert.equal(errors.length, 2);
  assert.match(errors[0], /TRAILBASE_URL=http:\/\/localhost:14000/u);
  assert.match(errors[1], /ORIGA_CDN_BASE_URL=http:\/\/localhost:18080/u);
  assert.match(errors.join("\n"), /найдены http:\/\/localhost:4000/u);
});

test("a passed derived trio is signed into every mismatch error", async () => {
  const chunks = await mockBundle(
    "http://localhost:4000",
    "http://localhost:8080",
  );
  const derived = { trailbase: 6666, cdn: 7777, app: 5555 };

  const errors = verifyBakedUrls(
    chunks,
    {
      trailbaseUrl: "http://localhost:14000",
      cdnBaseUrl: "http://localhost:18080",
    },
    derived,
  );

  assert.equal(errors.length, 2);
  for (const error of errors) {
    assert.match(
      error,
      /derived-тройка этого чекаута: E2E_APP_PORT=5555 E2E_TRAILBASE_PORT=6666 E2E_CDN_PORT=7777/u,
    );
  }
});

test("without a derived trio the mismatch text stays as before", async () => {
  const chunks = await mockBundle("http://localhost:4000");

  const errors = verifyBakedUrls(chunks, {
    trailbaseUrl: "http://localhost:14000",
    cdnBaseUrl: "http://localhost:18080",
  });

  assert.equal(errors.length, 2);
  assert.doesNotMatch(errors.join("\n"), /derived-тройка/u);
});

test("bakedEndpoints threads the derived trio into the thrown mismatch", async () => {
  const chunks = await mockBundle("http://localhost:4000");

  assert.throws(
    () =>
      bakedEndpoints(
        chunks,
        {
          trailbaseUrl: "http://localhost:14000",
          cdnBaseUrl: "http://localhost:18080",
        },
        { trailbase: 4444, cdn: 8555, app: 1666 },
      ),
    /derived-тройка этого чекаута: E2E_APP_PORT=1666 E2E_TRAILBASE_PORT=4444 E2E_CDN_PORT=8555/u,
  );
});

test("matching ports pass and the manifest takes the values read from the bundle", async () => {
  const chunks = await mockBundle(
    "http://127.0.0.1:14000",
    "http://127.0.0.1:18080/",
  );

  const baked = bakedEndpoints(
    chunks,
    {
      trailbaseUrl: "http://localhost:14000",
      cdnBaseUrl: "http://localhost:18080",
    },
    { trailbase: 6666, cdn: 7777, app: 5555 },
  );

  assert.deepEqual(baked, {
    trailbaseUrl: "http://127.0.0.1:14000",
    cdnBaseUrl: "http://127.0.0.1:18080",
  });
});

test("a URL glued to the next WASM constant is still found", async () => {
  const chunks = await mockBundle(
    "Token expiredhttp://localhost:14000Invalid JWT format",
    "disabled (no SENTRY_DSN_UI)http://localhost:18080audio/webm",
  );

  assert.deepEqual(
    bakedEndpoints(chunks, {
      trailbaseUrl: "http://localhost:14000",
      cdnBaseUrl: "http://localhost:18080",
    }),
    {
      trailbaseUrl: "http://localhost:14000",
      cdnBaseUrl: "http://localhost:18080",
    },
  );
});

test("a corpus-less production CDN matches the production URL", async () => {
  const chunks = await mockBundle(
    "http://localhost:4000",
    "https://s3.origa.uwuwu.net/fonts/cormorant.woff2",
  );

  assert.deepEqual(
    verifyBakedUrls(chunks, {
      trailbaseUrl: "http://localhost:4000",
      cdnBaseUrl: "https://s3.origa.uwuwu.net",
    }),
    [],
  );
});

test("an endpoint crossing a chunk boundary is still found", () => {
  const url = "http://localhost:14000";
  const bytes = Buffer.concat([
    Buffer.alloc(65_530, 0),
    Buffer.from(url, "ascii"),
    Buffer.alloc(200, 0),
  ]);

  const chunks = chunksOf(bytes);

  const errors = verifyBakedUrls(chunks, {
    trailbaseUrl: url,
    cdnBaseUrl: "https://s3.origa.uwuwu.net",
  });

  assert.equal(errors.length, 1);
  assert.match(errors[0], /ORIGA_CDN_BASE_URL/u);
});

test("a longer port is not accepted as a prefix of the expected port", async () => {
  const chunks = await mockBundle(
    "http://localhost:40000",
    "http://localhost:8080",
  );

  const errors = verifyBakedUrls(chunks, {
    trailbaseUrl: "http://localhost:4000",
    cdnBaseUrl: "http://localhost:8080",
  });

  assert.equal(errors.length, 1);
  assert.match(errors[0], /TRAILBASE_URL/u);
});

test("a port prefix is rejected even when the URL ends at a chunk edge", () => {
  const url = "http://localhost:4000";
  const boundary = chunksOf(Buffer.alloc(70_000, 0))[0].length;
  const bytes = Buffer.concat([
    Buffer.alloc(boundary - url.length, 0),
    Buffer.from(url, "ascii"),
    Buffer.from("0", "ascii"),
  ]);

  const errors = verifyBakedUrls(chunksOf(bytes), {
    trailbaseUrl: url,
    cdnBaseUrl: "https://s3.origa.uwuwu.net",
  });

  assert.equal(errors.length, 2);
  assert.match(errors[0], /TRAILBASE_URL/u);
});

test("a production URL in index.html does not satisfy the CDN arm", async () => {
  const index =
    '<link href="https://s3.origa.uwuwu.net/fonts/cormorant.woff2">' +
    '<script src="origa_ui-abc123.js"></script>';
  const chunks = await scanBundle(index, async () =>
    Buffer.from("http://localhost:4000"),
  );

  const errors = verifyBakedUrls(chunks, {
    trailbaseUrl: "http://localhost:4000",
    cdnBaseUrl: "https://s3.origa.uwuwu.net",
  });

  assert.equal(errors.length, 1);
  assert.match(errors[0], /ORIGA_CDN_BASE_URL/u);
});

test("an empty expected CDN URL fails with a readable reason", async () => {
  const chunks = await mockBundle("http://localhost:4000");

  assert.throws(
    () =>
      verifyBakedUrls(chunks, {
        trailbaseUrl: "http://localhost:4000",
        cdnBaseUrl: "",
      }),
    /некорректный ожидаемый URL/u,
  );
});

test("a bundle without assets is loud instead of silently unverified", async () => {
  await assert.rejects(
    scanBundle("<html></html>", async () => Buffer.alloc(0)),
    /нет ассетов/u,
  );
});

test("the served bundle is re-read for every scenario", async () => {
  const index = '<script src="origa_ui-abc123.js"></script>';
  const fetchMock = mock.method(
    globalThis,
    "fetch",
    async (input: string | URL | Request): Promise<Response> => {
      const url = String(input);
      return new Response(
        url.endsWith(".js")
          ? "http://localhost:4000 http://localhost:8080"
          : index,
        { status: 200 },
      );
    },
  );
  try {
    const expected = {
      trailbaseUrl: "http://localhost:4000",
      cdnBaseUrl: "http://localhost:8080",
    };
    await detectBakedEndpoints("http://localhost:1420", expected);
    await detectBakedEndpoints("http://localhost:1420", expected);

    assert.equal(fetchMock.mock.callCount(), 4);
  } finally {
    fetchMock.mock.restore();
  }
});
