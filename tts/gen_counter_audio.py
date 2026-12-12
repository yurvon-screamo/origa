#!/usr/bin/env python3
"""IndexTTS-2.5 batch worker for counter-suffix binding readings.

Mirrors ``gen_batch.py`` (ref-pool rotation, XPU inference, checkpoint/resume,
OOM-hardened failure model) but emits immutable, TTS-marked ULID keys under
``counters/audio/``. Every reading of every suffix in ``counters.json`` gets
one clip; the key is derived from suffix + number + reading, so a changed
reading mints a new key instead of overwriting an immutable CDN object.

Usage (from the tts work dir described in tts/README.md):

    PYTHONPATH=<pylib> python3 tts/gen_counter_audio.py \
        --cdn-dir ~/origa-cdn --pool ref_pool --checkpoints index-tts/checkpoints \
        --out out/counters

The manifest written beside ``--out`` is the deploy audit trail: it maps each
key to its suffix, number and reading so the CDN upload and the app contract
can be checked independently.
"""

from __future__ import annotations

import argparse
import gc
import hashlib
import random
import json
import os
import sys
import time
from dataclasses import dataclass
from pathlib import Path

os.environ.setdefault("HF_HOME", os.path.expanduser("~/.cache/huggingface"))

import soundfile as sf_lib  # noqa: E402
import torch  # noqa: E402
import torchaudio  # noqa: E402

from counter_audio_signal import load_readings  # noqa: E402

MIN_VALID_SECONDS = 0.5


def _sf_load(filepath: str, *args, **kwargs):
    data, sr = sf_lib.read(filepath, dtype="float32", always_2d=True)
    return torch.from_numpy(data).T, sr


def _sf_save(filepath: str, src, sample_rate: float, *args, **kwargs) -> None:
    arr = src.detach().cpu().numpy()
    if arr.ndim == 2:
        arr = arr.T
    sf_lib.write(filepath, arr, sample_rate)


# torchcodec wheels target FFmpeg 4-6; this workstation runs FFmpeg 9.
torchaudio.load = _sf_load  # type: ignore[assignment]
torchaudio.save = _sf_save  # type: ignore[assignment]

from indextts.infer_v2_5 import IndexTTS2  # noqa: E402


def load_ref_pool(pool_dir: Path) -> list[str]:
    """Pinned 80-voice pool in manifest order; a missing pool is a hard abort."""
    manifest_path = pool_dir / "manifest.json"
    if not manifest_path.is_file():
        sys.exit(f"ref pool manifest not found: {manifest_path}")
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    wavs = [str(pool_dir / f"{entry['idx']:03d}.wav") for entry in manifest]
    missing = [w for w in wavs if not Path(w).is_file()]
    if missing:
        sys.exit(f"ref pool incomplete: {len(missing)} wavs missing, e.g. {missing[0]}")
    return wavs


def is_valid_clip(path: Path) -> bool:
    """A truncated wav (plausible size, broken tail) is retried, not shipped."""
    try:
        return (
            path.stat().st_size > 1000
            and sf_lib.info(path).duration >= MIN_VALID_SECONDS
        )
    except (OSError, RuntimeError):
        return False


def voice_index(row: dict, pool_size: int, mode: str = "per_reading") -> int:
    """Stable voice per reading (v1 layout), per suffix (г) or a fixed ref."""
    if mode == "fixed_1":
        return 1 % pool_size
    key = row["id"] if mode == "per_reading" else str(row["suffix"])
    digest = hashlib.sha256(key.encode("utf-8")).digest()
    return int.from_bytes(digest[:2], "big") % pool_size


def clip_seed(clip_id: str, attempt: int) -> int:
    """Deterministic per-key, per-attempt seed; stored in the manifest."""
    digest = hashlib.sha256(f"{clip_id}|{attempt}".encode("utf-8")).digest()
    return int.from_bytes(digest[:8], "big")


KANJI_NUMBERS = "零一二三四五六七八九"


def number_kanji(number: int) -> str:
    """Written numeral for the kanji-text candidate; 0 means the question word."""
    if number == 0:
        return "何"
    if number < 10:
        return KANJI_NUMBERS[number]
    tens = "" if number < 20 else KANJI_NUMBERS[number // 10]
    ones = KANJI_NUMBERS[number % 10] if number % 10 else ""
    return tens + "十" + ones


def synth_text(row: dict, mode: str) -> str:
    return (
        f"{number_kanji(int(row['number']))}{row['suffix']}"
        if mode == "kanji"
        else str(row["reading"])
    )


def load_config(path: str) -> dict:
    """Generation settings live outside the code; a missing file is a hard abort."""
    config_path = Path(path)
    if not config_path.is_file():
        sys.exit(f"generation config not found: {config_path}")
    return json.loads(config_path.read_text(encoding="utf-8"))


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--cdn-dir", default=os.path.expanduser("~/origa-cdn"))
    parser.add_argument("--pool", default="ref_pool")
    parser.add_argument("--checkpoints", default="index-tts/checkpoints")
    parser.add_argument("--out", default="out/counters")
    parser.add_argument("--shard", type=int, default=0)
    parser.add_argument("--total-shards", type=int, default=1)
    parser.add_argument("--gc-every", type=int, default=5)
    parser.add_argument("--limit", type=int, default=0, help="0 = full corpus")
    parser.add_argument(
        "--config", required=True, help="generation.json with pinned settings"
    )
    parser.add_argument("--synth-mode", choices=("kana", "kanji"), default="kana")
    parser.add_argument(
        "--voice-mode",
        choices=("per_reading", "per_suffix", "fixed_1"),
        default="per_reading",
    )
    parser.add_argument("--attempt", type=int, default=1)
    parser.add_argument(
        "--version",
        choices=("v1", "v2", "v3"),
        default="v3",
        help="audio key namespace; v3 is the corpus regenerated after uwuwu#2035 round 2",
    )
    parser.add_argument(
        "--sample", type=Path, help="JSON list of [suffix, number] pairs"
    )
    return parser.parse_args()


def build_model(checkpoints: str) -> IndexTTS2:
    model = IndexTTS2(
        cfg_path=str(Path(checkpoints) / "config.yaml"),
        model_dir=checkpoints,
        use_bf16=True,
        device="xpu",
    )
    print(f"model loaded, VRAM={torch.xpu.memory_allocated() / 1e9:.1f}G", flush=True)
    return model


def release_xpu() -> None:
    """Break the OOM cascade; a lost device must not mask the original error."""
    gc.collect()
    for cleanup in (torch.xpu.empty_cache, torch.xpu.synchronize):
        try:
            cleanup()
        except RuntimeError:
            pass


@dataclass(frozen=True)
class ManifestInputs:
    """Pinned inputs needed to rebuild a manifest row for an already valid clip."""

    out_dir: Path
    ref_pool: list[str]
    config: dict
    synth_mode: str
    voice_mode: str
    previous: dict[str, dict]


@dataclass(frozen=True)
class RunFlags:
    """Pinned settings of the current invocation, used only to verify a prior run."""

    pool_size: int
    config: dict
    synth_mode: str
    voice_mode: str


@dataclass(frozen=True)
class GenContext:
    """Pinned generation inputs passed through the retry loop."""

    model: IndexTTS2
    ref_pool: list[str]
    out_dir: Path
    config: dict
    synth_mode: str
    voice_mode: str


def generate(ctx: GenContext, row: dict) -> bool:
    model, ref_pool = ctx.model, ctx.ref_pool
    out_dir, config = ctx.out_dir, ctx.config
    synth_mode, voice_mode = ctx.synth_mode, ctx.voice_mode
    path = out_dir / f"{row['id']}.wav"
    text = synth_text(row, synth_mode)
    seed = clip_seed(str(row["id"]), int(row["attempt"]))
    voice = voice_index(row, len(ref_pool), voice_mode)
    random.seed(seed)
    torch.manual_seed(seed)
    kwargs = {
        key: config[key]
        for key in ("do_sample", "temperature", "top_p", "top_k", "num_beams")
        if key in config
    }
    try:
        model.infer(
            spk_audio_prompt=ref_pool[voice],
            text=text,
            lang="JA",
            output_path=str(path),
            emo_vector=config.get("emo_vector"),
            use_random=False,
            duration_factor=float(config.get("duration_factor", 1.0)),
            text_normalization=True,
            **kwargs,
        )
        row["synth_text"] = text
        row["seed"] = seed
        row["voice_index"] = voice
        row["duration"] = float(sf_lib.info(path).duration)
        row["config_id"] = config["config_id"]
        return True
    except Exception as error:  # noqa: BLE001 — log-and-continue is the contract
        print(f"FAIL {row['id']} ({row['reading']}): {error}", flush=True)
        path.unlink(missing_ok=True)
        release_xpu()
        return False


def run_pass(
    ctx: GenContext, rows: list[dict], gc_every: int = 0, retry: bool = False
) -> int:
    """One generation pass; a retry omits progress logging and periodic GC."""
    done = fail = consecutive = 0
    started = time.perf_counter()
    for row in rows:
        if is_valid_clip(ctx.out_dir / f"{row['id']}.wav"):
            continue
        ok = generate(ctx, row)
        consecutive = 0 if ok else consecutive + 1
        if ok:
            done += 1
        else:
            fail += 1
        if consecutive >= 5:
            sys.exit(1)
        if gc_every and (done + fail) % gc_every == 0:
            release_xpu()
        if not retry and done % 10 == 0 and done:
            elapsed = time.perf_counter() - started
            print(
                f"done={done} fail={fail} rate={done / elapsed * 60:.0f}/min",
                flush=True,
            )
    return fail


def previous_rows(manifest_path: Path) -> dict[str, dict]:
    """Full manifest rows of a prior run; duplicates keep the first entry."""
    if not manifest_path.is_file():
        return {}
    entries = json.loads(manifest_path.read_text(encoding="utf-8"))
    return {str(entry["id"]): entry for entry in reversed(entries) if entry.get("id")}


def manifest_fields(row: dict, previous: dict, flags: RunFlags) -> dict:
    """Recover generation facts from the previous manifest, never from flags.

    A skipped WAV was generated by an earlier run. Its seed, voice, synth text
    and config belong to that run; deriving them from the current flags would
    quietly attribute a clip to a different take. A missing field or a drift
    is a loud refusal — use a fresh --out to regenerate.
    """
    required = ("attempt", "seed", "voice_index", "synth_text", "config_id", "duration")
    expected = {
        "attempt": previous.get("attempt"),
        "seed": clip_seed(str(row["id"]), int(previous.get("attempt", 0))),
        "voice_index": voice_index(row, flags.pool_size, flags.voice_mode),
        "synth_text": synth_text(row, flags.synth_mode),
        "config_id": flags.config["config_id"],
        "duration": previous.get("duration"),
    }
    problems = [
        key for key in required if key not in previous or previous[key] != expected[key]
    ]
    if problems:
        sys.exit(
            f"{row['id']}: prior manifest lacks or disagrees on "
            f"{', '.join(problems)}; use a fresh --out instead of re-attributing"
        )
    return {key: previous[key] for key in required}


def restore_generated_fields(
    rows: list[dict], inputs: ManifestInputs, attempt: int
) -> None:
    """A skipped valid clip keeps the fields of the run that made it."""
    flags = RunFlags(
        len(inputs.ref_pool), inputs.config, inputs.synth_mode, inputs.voice_mode
    )
    for row in rows:
        previous = inputs.previous.get(str(row["id"]))
        if not is_valid_clip(inputs.out_dir / f"{row['id']}.wav"):
            row["attempt"] = int(previous["attempt"]) if previous else attempt
            continue
        # No prior row is a missing-field drift: manifest_fields refuses loudly.
        row.update(manifest_fields(row, previous or {}, flags))


def main() -> None:
    args = parse_args()
    full_rows = load_readings(Path(args.cdn_dir).expanduser(), args.version)
    rows = full_rows[args.shard :: args.total_shards]
    if args.sample:
        wanted = {
            (str(pair[0]), int(pair[1]))
            for pair in json.loads(args.sample.read_text(encoding="utf-8"))
        }
        rows = [row for row in rows if (row["suffix"], row["number"]) in wanted]
        full_rows = rows
    if args.limit > 0:
        rows = rows[: args.limit]
    config = load_config(args.config)
    ref_pool = load_ref_pool(Path(args.pool))
    out_dir = Path(args.out)
    out_dir.mkdir(parents=True, exist_ok=True)
    # The converter's completeness gate needs the full corpus. Write it before
    # generation so a supervisor restart on OOM still leaves a valid audit
    # trail (the rows are deterministic, independent of what was generated).
    manifest_path = out_dir / "manifest.json"
    previous = previous_rows(manifest_path)
    inputs = ManifestInputs(
        out_dir, ref_pool, config, args.synth_mode, args.voice_mode, previous
    )
    restore_generated_fields(full_rows, inputs, args.attempt)
    if args.shard == 0:
        manifest_path.write_text(
            json.dumps(full_rows, ensure_ascii=False, indent=2), encoding="utf-8"
        )
    print(f"{len(rows)} readings, pool={len(ref_pool)} refs", flush=True)

    model = build_model(args.checkpoints)
    ctx = GenContext(model, ref_pool, out_dir, config, args.synth_mode, args.voice_mode)
    fail = run_pass(ctx, rows, args.gc_every)
    if fail:
        fail = run_pass(ctx, rows, retry=True)
    if fail:
        sys.exit(1)

    if args.shard == 0:
        manifest_path.write_text(
            json.dumps(full_rows, ensure_ascii=False, indent=2), encoding="utf-8"
        )
    (out_dir / f"manifest-{args.shard}.json").write_text(
        json.dumps(rows, ensure_ascii=False, indent=2), encoding="utf-8"
    )
    print(f"[shard {args.shard}] FINISHED: {len(rows)} clips", flush=True)


if __name__ == "__main__":
    main()
