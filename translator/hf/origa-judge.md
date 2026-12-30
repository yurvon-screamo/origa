---
license: other
license_name: bsl-1.1
license_link: https://github.com/yurvon-screamo/origa/blob/master/LICENSE
base_model:
- intfloat/multilingual-e5-base
language:
- ja
- en
- ru
- ko
- vi
library_name: peft
tags:
- quality-estimation
- translation-ranking
- infonce
- japanese
---

# Origa Judge v3 — translation quality ranker

> **Historical page (v3, October 2026).** This card describes the first judge: InfoNCE heads over `multilingual-e5-base`. It is no longer the production judge. The production judge is `d1_2b_judge_v62`, a LoRA adapter over `LiquidAI/d1-2B` with a raw generative readout, run by `translator/judge/scan_prod.py` (six locales). The v62 weights are not published here. Everything below applies to the v3 heads only.

InfoNCE heads over `intfloat/multilingual-e5-base` (mean-pooling, `query:`/`passage:` prefixes) that score JA→X translation pairs for the Origa content pipeline.

**Ranking first, grading behind calibration.** The training objective is InfoNCE: scores compare candidates within one call (Best-of-N selection). A bare score across calls is not a pass/fail signal. Absolute per-locale go/no-go is available through the calibration layer in [scripts/judge_api.py](https://github.com/yurvon-screamo/origa/blob/master/translator/scripts/judge_api.py) — `Judge.verdict()` applies thresholds fitted on labeled pairs with [scripts/calibrate_judge.py](https://github.com/yurvon-screamo/origa/blob/master/translator/scripts/calibrate_judge.py). Thresholds (all four locales) are committed in [translator/calibration/](https://github.com/yurvon-screamo/origa/tree/master/translator/calibration), audit-calibrated on golden_v4c author labels. A labeled production-flow wave (200 pairs/locale, [issue #713](https://github.com/yurvon-screamo/origa/issues/713)) quantified the residual blind spot: subtle failures score inside the good distribution (per-locale `wave_v1` blocks), so production scans keep the double-confirmation rule. Locales without a fitted calibration fail loudly.

Part of the [Origa](https://github.com/yurvon-screamo/origa) translation stack.

## Results (internal eval)

- Test: `golden_v4c` — 662 pairs, 7 audit iterations. Score: 548 (82.8%) with the copy-paste recipe below; the previously published heads scored 542 (81.9%). Control retrain without the wave data: 551 (83.2%) — parity.
- Labeled production-flow wave (200/locale, [issue #713](https://github.com/yurvon-screamo/origa/issues/713)): gold-over-defect rank on the 32 labeled failures 28/32 (was 14/32 blind) — the retrain targets exactly that class (name transliterations, register shifts, idiom flips).
- Known false-negative class: phonetic loanwords. Production scans therefore pair the score with a per-locale percentile and an independent algorithmic flag (double confirmation), never a raw cutoff.

## Training data

60,004 pairs (v3 data with one poisoned positive row removed, plus 32 labeled production-flow failures):

| Component | Pairs |
| --- | --- |
| Synthetic negatives | 35,000 |
| Metadata-junk negatives | 10,300 |
| Inversions | 6,100 |
| Deep pipeline errors (margin < −0.50, 75% real) | 2,200 |
| Paraphrase positives (double-filtered) | 5,900 |
| Audit pairs | 500 |
| Labeled production-flow failures (wave_v1, [#713](https://github.com/yurvon-screamo/origa/issues/713)) | 32 |

Training: 5 epochs, ~5 minutes on vLLM-produced embeddings. InfoNCE heads held parity on a control set even with 70% noisy negatives: noise cleaning matters for interpretability, not for the score.

## Usage

### 1. Serve the encoder

```bash
pip install vllm
vllm serve intfloat/multilingual-e5-base --served-model-name e5b \
  --runner pooling --port 8090 --gpu-memory-utilization 0.45 \
  --max-num-seqs 256 --attention-backend TRITON_ATTN \
  --pooler-config '{"pooling_type":"MEAN"}'
```

`MEAN` pooling is required; the vLLM default (LAST) breaks head compatibility. The default `FLASH_ATTN` backend fails on this model; use `TRITON_ATTN`.

### 2. Rank candidate translations (copy-paste script)

```bash
pip install torch requests huggingface_hub
```

```python
import numpy as np
import requests
import torch
import torch.nn.functional as F
from huggingface_hub import hf_hub_download

# --- heads ---
class Heads(torch.nn.Module):
    def __init__(self, dim):
        super().__init__()
        self.s = torch.nn.Sequential(torch.nn.Linear(dim, 256), torch.nn.GELU(), torch.nn.Linear(256, 256))
        self.a = torch.nn.Sequential(torch.nn.Linear(dim, 256), torch.nn.GELU(), torch.nn.Linear(256, 256))
    def forward(self, sv, av):
        zq = F.normalize(self.s(sv), dim=-1)
        zc = F.normalize(self.a(av), dim=-1)
        return (zq * zc).sum(-1)

ck = torch.load(hf_hub_download("yurvon-screamo/origa-judge", "origa-judge.pt"), map_location="cpu")
heads = Heads(ck["dim"]); heads.load_state_dict(ck["heads"]); heads.eval()

def embed(texts):
    r = requests.post("http://127.0.0.1:8090/v1/embeddings",
                      json={"model": "e5b", "input": texts}, timeout=300)
    r.raise_for_status()
    return torch.from_numpy(np.asarray([d["embedding"] for d in r.json()["data"]], dtype=np.float32))

def score(source: str, candidates: list[str]):
    """Higher = better translation of `source` (relative, not absolute)."""
    st = embed([f"query: {source}"])
    ct = embed([f"passage: {t}" for t in candidates])
    with torch.no_grad():
        return heads(st.expand(len(candidates), -1), ct).numpy()

jp = "帰りたいなぁ"
candidates = ["I want to go home", "The way back is long"]
for cand, s in zip(candidates, score(jp, candidates)):
    print(f"{s: .3f}  {cand}")
# Higher score = closer match to the source sentence.
```

Prefixed embeddings follow the e5 convention: `query:` for the source sentence, `passage:` for each candidate. Scores are comparable only within one ranking call.

### 3. Typed-question API

The production wrapper around these heads (yes/no verdicts, multiple choice, expected-score questions with rank-calibrated softmax, plus calibrated per-locale `verdict()`) lives in [scripts/judge_api.py](https://github.com/yurvon-screamo/origa/blob/master/translator/scripts/judge_api.py).

The standalone content scanners that pair this judge with the double-confirmation rule:


## Production record

The v3 heads were the production judge for the four original locales until the d1-2B LoRA judge (`d1_2b_judge_v62`) replaced them.
- False negatives on phonetic loanwords. A calibrated `verdict()` threshold does not remove this class: scans keep the double-confirmation rule (score percentile × algorithmic flag); `verdict()` itself is for auto-pipeline accept decisions on fresh translations.
- Trained and evaluated on ja→{en,ru,ko,vi} pairs from one domain (learning content). Out-of-domain behavior is untested.

## License

BSL 1.1 ([text](https://github.com/yurvon-screamo/origa/blob/master/LICENSE)). Base encoder: MIT (per its model card).


## Chinese (zh) status — 2026-10-20

Not in training. Zero-shot follows the unseen-locale pattern (my/th/id):
script-echo and truncation defects are caught; language substitution falls to the
algorithmic script check; the semantic layer is uncalibrated for zh — do not
apply the four-locale calibration thresholds to zh scores. Full enablement =
200–500 labeled pairs plus ~5 minutes of head retraining.
