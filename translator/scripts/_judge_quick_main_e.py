"""Part of judge_quick.py: _main_part_12, extracted without behavior change (uwuwu#3493)."""
import torch

def _main_part_12(a, dim, hs, mode, model_id, ok_by_type, t, v):
    total = [v for vs in ok_by_type.values() for v in vs]
    print(f"\n=== [{a.encoder}] GOLDEN: {sum(total)}/{len(total)} ===", flush=True)
    for t, vs in sorted(ok_by_type.items()):
        print(f"  {t:<18} {sum(vs)}/{len(vs)}")
    hard = [
        v
        for t, vs in ok_by_type.items()
        if t not in ("cross_locale", "jp_echo", "truncate", "blind_soft")
        for v in vs
    ]
    print(f"  HARD-subset: {sum(hard)}/{len(hard)}", flush=True)
    if a.save_heads:
        torch.save(
            {
                "heads": hs.state_dict(),
                "dim": dim,
                "encoder": model_id,
                "pooling": mode,
            },
            f"judge_heads_{a.encoder}_full.pt",
        )
        print(f"saved judge_heads_{a.encoder}_full.pt", flush=True)
    return (t, v)
