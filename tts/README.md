# Example TTS — IndexTTS-2.5 batch pipeline (#528)

Japanese TTS audio for all word-example sentences, generated locally with
[IndexTTS-2.5](https://huggingface.co/IndexTeam/IndexTTS-2.5) voice cloning
and shipped to the CDN as `examples/audio/{id:06d}.opus` (immutable).

## Pipeline

```text
phrases corpus ──build_ref_pool.py──▶ ref_pool/ (80 neutral voices)
                                            │
examples corpus (cdn/examples/data) ────────┤
                                            ▼
                                     gen_batch.py ──▶ wav (22 050 Hz, model-native)
                                            │
                                     convert_opus.sh (completeness gate)
                                            ▼
                                   opus 24 kbps → cdn/examples/audio/
                                            │
                                     scripts/deploy_cdn.py
```

## Voice assignment — a pinned contract, not a recomputable value

Rotation is `item_id % len(pool)`: deterministic **only relative to the exact
pool**. The production pool (80 voices, ordering included) is archived here as
`ref_pool_manifest.json`; `gen_batch.py` requires the pool's `manifest.json`
to exist and aborts otherwise.

**Regeneration rule**: the `examples/audio/` CDN keys are immutable. Re-running
with the *pinned* pool reproduces byte-similar audio (safe). Rebuilding the
pool via `build_ref_pool.py` over a changed phrases corpus produces a
*different* pool — every sentence would get a different voice, and re-uploading
under the same keys would split-brain edge caches (the PR #182 immutable
overwrite class). A re-voiced regeneration must move to content-addressed
keys (`examples/audio-v2/{hash}/…`), never overwrite.

## Environment

Tested on Intel Arc B390 (Panther Lake iGPU, unified memory), Python 3.12:

```text
torch        2.15.0.dev+xpu  (download.pytorch.org/whl/nightly/xpu)
torchaudio   matching nightly
indextts     pip install -e <index-tts repo>  (v2.5 checkpoints, ~5.2 GB)
transformers 4.47
soundfile    (required — see patch note)
```

Those are the original examples-run versions. The 29.11 counter run used torch
`2.16.0.dev20261019+xpu` and a transformers 4.52.1 layer on `PYTHONPATH` (see
"Numbers"); treat them as two dated configurations, not one blended env.

**torchaudio patch**: torchcodec wheels target FFmpeg 4–6 while the reference
workstation runs FFmpeg 9, so `torchaudio.load/save` are monkey-patched to
soundfile inside `gen_batch.py`. Drop the patch if torchcodec catches up.

## Usage

All commands run from a work dir (`tts-demo/` below) that is **not** the repo;
scripts stay in the repo and are referenced by path.

```bash
# 0) work dir + checkpoints (once)
mkdir tts-demo && cd tts-demo
git clone https://github.com/index-tts/index-tts && pip install -e index-tts
# fetch IndexTTS-2.5 checkpoints into index-tts/checkpoints/ (~5.2 GB)

# 1) reference pool: 80 voices from the pinned manifest
python3 /path/to/repo/tts/build_ref_pool.py --out ref_pool
# (ref_pool/manifest.json must match /path/to/repo/tts/ref_pool_manifest.json
#  for regenerating the production voices; diff them if unsure)

# 2) corpus manifest (id + text from the CDN data chunks)
python3 - << 'EOF'
import json, pathlib
rows = []
for f in sorted(pathlib.Path('/path/to/repo/cdn/examples/data').glob('s*.json')):
    rows.extend(json.load(open(f)))
seen = {r['i']: r for r in rows}
items = [{"id": r['i'], "text": r['x']}
         for r in sorted(seen.values(), key=lambda x: x['i'])]
json.dump(items, open('full_corpus.json', 'w'), ensure_ascii=False)
EOF

# 3) generation — N shard workers. On a free 30 GB box, pair each worker with
#    systemd Restart=always. If other processes compete for RAM, use the
#    single-worker supervisor recipe in "Failure model" instead.
systemd-run --user --unit=tts-batch@0 --working-directory="$PWD" \
    <python> /path/to/repo/tts/gen_batch.py --shard 0 --total-shards 2
systemd-run --user --unit=tts-batch@1 --working-directory="$PWD" \
    <python> /path/to/repo/tts/gen_batch.py --shard 1 --total-shards 2

# 4) convert + completeness gate (fails loudly on a partial corpus)
bash /path/to/repo/tts/convert_opus.sh

# 5) deploy
cp opus_out/*.opus /path/to/repo/cdn/examples/audio/
cd /path/to/repo && scripts/.venv/bin/python scripts/deploy_cdn.py
```

## Counter-suffix audio (uwuwu#1038)

`gen_counter_audio.py` applies the same IndexTTS-2.5 pool/failure contract to
every binding reading of `counters/counters.json` (76 suffixes, 840 readings).
Keys are derived as `counters/audio/{26-char Crockford ID}.opus` — zero
timestamp, 13 chars from SHA-256(`suffix|number|reading`), literal `TTS`
marker, immutable. The Rust runtime derives the identical key in
`origa::dictionary::counters::counter_audio_path` (pinned by test vectors), so
no separate audio index is shipped. A changed reading mints a new key; never
overwrite an existing one.

The pinned 80-voice pool is the same as for examples; regenerate it from the
archived `ref_pool_manifest.json` (the live phrases corpus may have been
rebuilt since the pool was archived — fetch the archived keys from the CDN by
their phrase IDs if local audio is missing).

```bash
# from the work dir (same env as above, plus transformers 4.52.x layered
# on PYTHONPATH if the local XPU env ships a newer major version)
PYTHONPATH=$PWD/pylib python3 /path/to/repo/tts/gen_counter_audio.py \
  --cdn-dir ~/origa-cdn --pool ref_pool --checkpoints index-tts/checkpoints \
  --out out/counters --shard 0 --total-shards 2   # + a second worker with --shard 1
bash /path/to/repo/tts/convert_opus.sh out/counters/manifest.json \
  out/counters opus_out/counters
cp opus_out/counters/*.opus ~/origa-cdn/counters/audio/
cd /path/to/repo && scripts/.venv/bin/python scripts/deploy_cdn.py
```

`counters/audio/` is registered as an immutable sync prefix in
`_cdn_cache.py` / `deploy_cdn.py`; the converter's completeness gate rejects a
partial corpus before anything reaches the immutable CDN prefix.

### v3 rewrite (uwuwu#2035)

The v1 clips had defects in duration, silent fields, level and voice layout. ASR confirmed wrong readings for part of the corpus; the cause stays a hypothesis. The v2 corpus was deployed first, then ASR found a risk group of 56 readings that sound like other morae. Owner decision 11.12.2026 (variant B): regenerate that group before merge. The final run therefore mints a uniform `v3` namespace: 74 risk readings (a superset of the 56) are regenerated, the remaining 766 clips keep their deployed v2 audio bytes under the new keys. The payload is `suffix|number|reading|v3`. Rust and Python derive the same key. Do not overwrite v1 or v2 objects.

Pin the code at commit `d9e41aac89` (index-tts) and the weights at revision
`c39ce5ba`. On first initialisation IndexTTS2 also downloads auxiliary models
into `checkpoints/hf_cache`: `w2v-bert-2.0`, `campplus_cn_common.bin` and
`bigvgan`. Pre-download them before the supervisor run. They are not covered
by the weights revision pin.

Keep transformers 4.52.1, tokenizers 0.21.0, huggingface_hub 0.36.2
and descript-audiotools 0.7.2 in `pylib/`. Use the XPU torch from the existing
translator environment.

Write `generation.json` with `config_id`, `code_commit`, `model_revision`,
`emo_vector`, `duration_factor`, the sampling settings, the seed policy and the
G1b thresholds. The generator reads this file. It also reads `--synth-mode`
(`kana` or `kanji`), `--voice-mode` (`per_reading`, `per_suffix`, `fixed_1`),
`--sample`, and `--attempt`. Each manifest row stores `voice_index`,
`synth_text`, `duration`, `attempt`, `seed` and `config_id`. The manifest keeps
the accumulated `attempt` values on a supervisor restart.

`generation-b.json` in this directory is the pinned configuration of the
selected candidate: one neutral reference, index 1, kana input. The full
deployed corpus is pinned by key and encoded SHA-256 in
`counter_audio_v3_sha256.json` (the v2 file pins the superseded deployment); the generator manifest also keeps `seed`,
`voice_index`, `synth_text`, `duration`, `attempt` and `config_id` per row.

Run each candidate in its own directory:

```bash
PYTHONPATH=$PWD/pylib /path/to/venv/bin/python /path/to/repo/tts/gen_counter_audio.py \
  --cdn-dir ~/origa-cdn --pool ref_pool --checkpoints "$PWD/checkpoints" \
  --out out/candidate-b --config /path/to/repo/tts/generation-b.json \
  --synth-mode kana --voice-mode fixed_1 --sample /path/to/sample30.json
# The post-processor writes WAVs only and exits non-zero on a saturated take.
# Build the converter manifest from the rows it accepted, or the completeness
# gate sees a partial corpus.
python3 /path/to/repo/tts/postprocess_counter_audio.py \
  --cdn-dir ~/origa-cdn --version v3 --src-dir out/candidate-b \
  --out-dir out/candidate-b-processed --report post-b.json \
  --sample /path/to/sample30.json
python3 - <<'PYEOF'
import json
rows = [r for r in json.load(open('post-b.json')) if r['status'] == 'ok']
json.dump(rows, open('out/candidate-b-processed/full_corpus.json', 'w'), ensure_ascii=False, indent=2)
PYEOF
bash /path/to/repo/tts/convert_opus.sh out/candidate-b-processed/full_corpus.json \
  out/candidate-b-processed opus-b
python3 /path/to/repo/tts/gate_counter_audio.py \
  --cdn-dir ~/origa-cdn --version v3 --opus-dir opus-b --report gate-b.json \
  --report-only --sample /path/to/sample30.json
python3 /path/to/repo/tts/asr_gate.py \
  --cdn-dir ~/origa-cdn --version v3 --opus-dir opus-b \
  --furigana ~/origa-cdn/dictionaries/JmdictFurigana.txt --report asr-b.json \
  --work-dir asr-cache-b --sample /path/to/sample30.json
```

Use a fresh `--work-dir` per candidate. The ASR cache key includes the opus
hash, so one directory is safe, but a separate directory keeps audits apart.

The post-processor raises the level to -20 dBFS, caps the pre-codec peak at
-1 dBFS, then fixes the fields. It sends a saturated take to a retry. It never
lowers that take. The gate decodes the final opus with ffmpeg. The ASR control
uses Ollama `ibm/granite5-speech:2b` at `/v1/audio/transcriptions`. It reports
readings, not a hard verdict: on native controls it misses 5 of 40 clips.

### Full run, retry and deploy

Run the generator without `--sample` for all 840 readings. Rebuild
`full_corpus.json` from the accepted post-process rows, convert, then gate all
840 clips. A failed take goes to a retry: delete its raw WAV, processed WAV and
opus, raise its `attempt` in `out/final/manifest.json`, and rerun the generator
without `--sample` (it skips clips that already have a valid WAV). For a skipped
clip the manifest restores `attempt`, `voice_index`, `synth_text`, `duration`,
`seed` and `config_id` from the prior manifest row; it refuses loudly if a field
is missing or disagrees with the current flags, so a retry cannot re-attribute a
generated clip. Use at most four attempts; keep the last failed decoded opus for
the owner's list if the limit is reached.

After the gate reports 840/840, record the encoded SHA-256 and upload only the
new keys:

```bash
python3 /path/to/repo/tts/record_opus_sha256.py \
  --manifest out/final/manifest.json --opus-dir opus-final
/path/to/repo/scripts/.venv/bin/python /path/to/repo/tts/deploy_counter_audio.py \
  --manifest out/final/manifest.json --opus-dir opus-final --dry-run
/path/to/repo/scripts/.venv/bin/python /path/to/repo/tts/deploy_counter_audio.py \
  --manifest out/final/manifest.json --opus-dir opus-final   # dev bucket by default, env dev keys from uwuwu secrets (or ORIGA_CDN_PROFILE=<profile>); boto3 lives in the scripts venv (uv sync)
```

Verify HEAD of all 840 paths from `counter_audio_path`: 200 and
`public, max-age=31536000, immutable`; compare GET bodies against
`counter_audio_v3_sha256.json`. Do not touch v1 or v2 objects. The shared
`convert_opus.sh` is unchanged; an existing opus is skipped, so delete a failed
opus before the next conversion. Replacement under an already deployed key is
not a safe retry: the object is immutable and edge nodes may hold the old bytes.

## Failure model (root-caused via `leak_diag.py`)

- **OOM cascade**: exception unwinding does NOT free tensors a failed
  inference allocated. One OOM poisons every following item until a process
  restart. The except-handler in `gen_batch.py` runs
  `gc.collect() + torch.xpu.empty_cache() + synchronize()` to break the
  cascade — this single fix took sustained throughput from ~490 to ~700+
  files/hour (2 workers).
- **Cleanup can fail too**: the primary Level Zero error is usually
  `UR_RESULT_ERROR_OUT_OF_RESOURCES` (40) or `UR_RESULT_ERROR_OUT_OF_DEVICE_MEMORY`
  (39). `UR_RESULT_ERROR_DEVICE_LOST` (20) can then appear inside
  `torch.xpu.empty_cache()` while handling that error; it can also be primary.
  Guard each cleanup call so it cannot mask the original error.
  `gen_counter_audio.py` wraps `empty_cache` and `synchronize` in separate
  `try/except RuntimeError` blocks. The `gen_batch.py` handler on master has
  no such guard — a device-lost error there escapes as a traceback.
- **Circuit breaker**: 5 consecutive failures `exit(1)`; systemd
  `Restart=always` recovers with clean VRAM in ~60 s. Checkpoints make the
  restart free.
- **Scattered failures** (non-cascade) get one retry pass; if any remain the
  worker exits 1 — an incomplete corpus must never reach the immutable CDN
  prefix (a missing file 404s forever: the pitch/audio incident class).
  `convert_opus.sh` re-checks completeness as the final gate.
- **iGPU = unified memory**: "VRAM" is system RAM; per-worker footprint is
  ~10 GB (RSS + GPU). Two workers saturate a free 30 GB box; a 4-worker plan
  OOMs. "30 GB on the box" is not "30 GB free" — pick the recipe below by
  free RAM.
- A finished worker does NOT retry its failures — re-run the same command
  (checkpoints skip the good clips and retry only the gaps).

### Pick the restart recipe by free RAM (29.11.2026)

The 2-worker command above assumes a free machine. On 2026-11-29 the same
Arc B390 ran two IndexTTS workers while Rust linkers from another task held
~10 GB of system RAM. shard-0 made 40 clips and failed with the primary error
`UR_RESULT_ERROR_OUT_OF_RESOURCES`; its unguarded `empty_cache()` then raised
`UR_RESULT_ERROR_DEVICE_LOST`. shard-1 failed on its first clip with a primary
device-lost error. In the supervised run, 19 of 25 FAIL lines were
`OUT_OF_DEVICE_MEMORY` or `OUT_OF_RESOURCES`; only 6 were device-lost. Treat
resource exhaustion as the primary signal.

Use one restart owner. Two owners restart the same process: systemd can
relaunch a worker that the supervisor is about to start again, loading 5.3 GB
of weights twice and skipping the completion check.

| Contract | When to use | Restart behaviour |
| :--- | :--- | :--- |
| 2 workers + systemd `Restart=always` | Free 30 GB box | systemd restarts the worker in ~60 s |
| 1 worker + bash supervisor | RAM shared with other work | Worker exits 1 after 5 consecutive failures; supervisor pauses 45 s and continues from valid audio clips |

The bash loop is the supervisor used in this session. Any supervisor that
checks completion and exits non-zero on failure works; the constraint is free
RAM, not the process manager.

Single-worker supervisor recipe (work dir as above):

```bash
cd /path/to/tts-demo
export PYTHONPATH=$PWD/pylib:/path/to/repo/tts
PY=/path/to/venv/bin/python      # venv with a working XPU torch
SCRIPT=/path/to/repo/tts/gen_counter_audio.py
EXPECTED=840

count_valid() {
  "$PY" - <<'PYEOF'
import glob, soundfile as sf
n = 0
for f in glob.glob('out/counters/*.wav'):
    try:
        n += sf.info(f).duration >= 0.5
    except Exception:
        pass
print(n)
PYEOF
}

for attempt in $(seq 1 60); do
  valid=$(count_valid)
  echo "[supervisor] attempt $attempt, valid=$valid/$EXPECTED"
  if [ "$valid" -ge "$EXPECTED" ]; then
    echo "[supervisor] COMPLETE"
    exit 0
  fi
  "$PY" "$SCRIPT" --cdn-dir ~/origa-cdn --pool ref_pool \
    --checkpoints index-tts/checkpoints --out out/counters --gc-every 5
  status=$?
  echo "[supervisor] worker exit=$status"
  sleep 45                       # Level Zero cool-down after a failed attempt
done
echo "[supervisor] GAVE UP after retries"
exit 1
```

`count_valid()` mirrors the gate in "Checkpoint validity" below; keep the two
in sync. `--checkpoints` is the model weights directory (`config.yaml`,
`*.pth`) created in step 0, not the audio output directory. Audio keys are
content-addressed, so a restart keeps valid clips and never overwrites them.

`gen_counter_audio.py` ships with the counter-suffix audio work (uwuwu#1038,
PR origa#1011). Do not apply this loop to `gen_batch.py` unchanged: its handler
on master calls `empty_cache()` without a guard, so device-lost can escape as
a traceback instead of `exit(1)`. Guarding that handler is a separate code
change. The 2-worker command in the "Counter-suffix audio" section added by
PR #1011 is the free-machine variant; use this loop when RAM is shared.

## Checkpoint validity

A wav counts as done only when `soundfile.info()` reads a duration ≥ 0.5 s —
a file truncated by the OOM-killer (plausible size, broken tail) is retried,
not shipped.

## Numbers (Arc B390)

The old figures describe a free 30 GB machine with 2 workers. The 29.11.2026
run shared RAM with other work and used 1 worker plus a supervisor.

| Metric | Free box, 2 workers (old) | RAM contention, 1 worker (29.11.2026) |
| :--- | :--- | :--- |
| Corpus | 22 413 sentences | 840 counter readings |
| Throughput | ~500–700 files/h (examples, 2 workers) | ~10 clips/min (counter readings, 1 worker) |
| Generation | ~45 h wall | — |
| OOM | cascade fixed by cleanup in handler | 5 exits after ~150, 20, 10, 10 and 150 clips; then 440 clips without a restart |
| Recovery | systemd restart in ~60 s | exit 1, 45 s pause, resume from valid audio clips |
| Attempts | — | 6th attempt finished the run |
| Output | 296 MB opus (24 kbps mono, ~13 KB/file) | — |
| Median clip | 3.8 s | — |

The two throughput figures are not comparable: examples are ~3.8 s sentences
in files/h; counter readings are short suffixes in clips/min. Do not budget
the counter run as "one OOM per 150 clips" either — three of the five exits
happened within 20 clips, and each restart costs a model load plus 45 s.

Dependencies for the single-worker run (29.11.2026):

- `pylib/`: a directory on `PYTHONPATH` that holds a transformers 4.x layer —
  transformers 4.52.1, tokenizers 0.21.0, huggingface_hub 0.36.2 in the
  recorded run. IndexTTS 2.5 is an editable git clone (package version 2.0.0)
  whose glue needs transformers 4.x; the runtime venv ships transformers 5.x.
  Keep the 4.x layer in `pylib/`, not in the venv, so vLLM stays intact.
- `descript-audiotools` 0.7.2 in the runtime venv: the vendored `indextts`
  package lacks `audiotools`. Only the transformers-family layer goes to
  `pylib/`.
- XPU torch: `2.16.0.dev20261019+xpu` was already present in two venvs on the
  machine — `vllm-xpu` (a legacy path in `translator/docs/RUNBOOK.md`) and
  `~/origa/translator/.venv` in the master checkout, outside this repo's
  worktree. Reuse one and verify with
  `python -c 'import torch; print(torch.__version__, torch.xpu.is_available())'`;
  do not install a fresh CUDA build.
