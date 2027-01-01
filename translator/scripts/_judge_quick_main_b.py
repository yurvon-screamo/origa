"""Part of judge_quick.py: _main_part_3, extracted without behavior change (uwuwu#3493)."""

import random
import torch
from transformers import AutoModel, AutoTokenizer

ENCODERS = {
    "qwen": ("Qwen/Qwen3-Embedding-0.6B", "qwen_ins"),
    "e5": ("intfloat/multilingual-e5-large-instruct", "e5"),
    "jina": ("jinaai/jina-embeddings-v5-text-small-text-matching", "last"),
    "granite": ("ibm-granite/granite-embedding-311m-multilingual-r2", "mean"),
    "granite97": ("ibm-granite/granite-embedding-97m-multilingual-r2", "mean"),
    "e5base": ("intfloat/multilingual-e5-base", "e5base"),
    "e5small": ("intfloat/multilingual-e5-small", "e5base"),
    "gemma": ("google/gemma-4-E2B-it", "last"),
}

SEED = 5


def _main_part_3(ap):
    ap.add_argument("--train-file", default="judge_train_v3.jsonl")
    ap.add_argument("--golden-file", default="golden_pairs.jsonl")
    ap.add_argument("--save-heads", action="store_true")
    a = ap.parse_args()
    torch.manual_seed(SEED)
    rng = random.Random(SEED)
    model_id, mode = ENCODERS[a.encoder]
    tok = AutoTokenizer.from_pretrained(model_id)
    if a.encoder == "gemma":
        model = AutoModel.from_pretrained(
            model_id, torch_dtype=torch.bfloat16, device_map={"": "xpu"}
        ).eval()
        for name in ("vision_tower", "audio_tower"):
            for holder in (model, getattr(model, "model", None)):
                tower = getattr(holder, name, None) if holder is not None else None
                if tower is not None:
                    tower.to("cpu")
                    break
    else:
        try:
            model = AutoModel.from_pretrained(
                model_id, dtype=torch.bfloat16, device_map={"": "xpu"}
            ).eval()
        except TypeError:  # transformers regression: dtype kwarg rejected by XLMRoberta
            model = (
                AutoModel.from_pretrained(model_id).to(torch.bfloat16).to("xpu").eval()
            )
    return (a, mode, model_id, rng, tok, model)
