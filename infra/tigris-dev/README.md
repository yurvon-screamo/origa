# Tigris dev bucket configuration

`dev-origa-content` is the agents' bucket (uwuwu #3578): factory agents and
CI read/write it by default; production (`origa-content` behind
`s3.origa.jp`) is written only by the CI promotion job. The dev bucket has
no custom DNS, no Bunny geo-split — it is served at its default Tigris
address `https://dev-origa-content.t3.tigrisbucket.io`.

This directory is the configuration as code, so a bucket migration cannot
silently lose it (the #3440 lesson: CORS did not survive the 2026-12-31
migration and clients could not download the manifest).

| File | Meaning |
| --- | --- |
| `cors.json` | CORS rule, byte-for-byte the shape `put_bucket_cors` takes. Replicates the live rule verified 2027-01-02. |
| `public-read-policy.json` | Anonymous `s3:GetObject` for every key — clients, CI and the promotion job read dev over plain HTTPS, no credentials. |

Cache-Control is deliberately not here: it is object metadata owned by
`scripts/_cdn_cache.py` and stamped on every upload.

## Apply

Bucket configuration needs an **admin** key for the dev bucket (the
object-scoped agent keys in the uwuwu secrets answer `403 AccessDenied` to
`PutBucketCors` — that refusal is expected, not a bug):

```bash
export AWS_ACCESS_KEY_ID=...        # dev bucket admin key
export AWS_SECRET_ACCESS_KEY=...
uv run --project scripts python scripts/apply_dev_bucket_config.py --dry-run
uv run --project scripts python scripts/apply_dev_bucket_config.py
```

## Probe (after every apply and after any bucket migration)

```bash
uv run --project scripts python scripts/apply_dev_bucket_config.py --probe
```

The probe is credential-free: an anonymous GET of `manifest.json`, an
OPTIONS preflight with an `Origin` header, and a ranged GET must all carry
the CORS headers. A migration that fails the probe is not done.
