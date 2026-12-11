#!/usr/bin/env python3
"""Write www/generated/cissp-data.js: the chart data small-brains-big-test reads from
window.CISSP_MODELS / CISSP_PER_QUESTION / CISSP_AGREEMENT, computed from the benchmark
results in data/cissp_results.json (machine-generated).

The post loads the file through its extra_js (data/blog_posts.toml), so it ships as a
versioned, Brotli-compressed, immutable asset. Run from the project root:

    python3 scripts/build_cissp_data.py

Fails if the results file is missing, so the post can't ship without its charts.
"""

import json
import re
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SOURCE = ROOT / "data" / "cissp_results.json"
OUTPUT = ROOT / "www" / "generated" / "cissp-data.js"

# prefix: (family, effective params B, total params B, display name, short name)
MODELS = {
    "llama3.1_8b-instruct": ("Llama", 8.0, 8.0, "Llama 3.1 8B", "Llama 3.1"),
    "llama3.2_3b-instruct": ("Llama", 3.0, 3.0, "Llama 3.2 3B", "Llama 3.2 3B"),
    "llama3.2_1b-instruct": ("Llama", 1.0, 1.0, "Llama 3.2 1B", "Llama 3.2 1B"),
    "gemma3_4b-it": ("Gemma", 4.0, 4.0, "Gemma 3 4B", "Gemma 3 4B"),
    "gemma3_1b-it": ("Gemma", 1.0, 1.0, "Gemma 3 1B", "Gemma 3 1B"),
    "gemma3n_e4b-it": ("Gemma 3n", 4.0, 8.0, "Gemma 3n E4B", "Gemma 3n E4B"),
    "gemma3n_e2b-it": ("Gemma 3n", 2.0, 6.0, "Gemma 3n E2B", "Gemma 3n E2B"),
    "phi4-mini_3.8b": ("Phi", 3.8, 3.8, "Phi-4 Mini", "Phi-4 Mini"),
    "mistral_7b-instruct": ("Mistral", 7.0, 7.0, "Mistral 7B", "Mistral 7B"),
    "ministral-3_8b-instruct-2512": ("Mistral", 8.0, 8.0, "Ministral 3 8B", "Ministral 8B"),
    "ministral-3_3b-instruct-2512": ("Mistral", 3.0, 3.0, "Ministral 3 3B", "Ministral 3B"),
    "deepseek-r1_8b-0528-qwen3": ("DeepSeek", 8.0, 8.0, "DeepSeek R1 8B", "DeepSeek R1"),
    "qwen3_8b": ("Qwen", 8.0, 8.0, "Qwen3 8B", "Qwen3 8B"),
    "qwen3_4b": ("Qwen", 4.0, 4.0, "Qwen3 4B", "Qwen3 4B"),
    "qwen3_1.7b": ("Qwen", 1.7, 1.7, "Qwen3 1.7B", "Qwen3 1.7B"),
    "smollm3_3b": ("SmolLM", 3.0, 3.0, "SmolLM3 3B", "SmolLM3 3B"),
}
QUANT_RE = re.compile(r"-(fp16|q[0-9_a-zA-Z]+)$")


def model_meta(model_key):
    """(family, params_eff, params_total) from the longest matching prefix."""
    best = max((p for p in MODELS if model_key.startswith(p)), key=len, default=None)
    return MODELS[best][:3] if best else ("Other", 0.0, 0.0)


def model_names(model_key):
    """(display_name, short_name) for the key with its quantization suffix removed."""
    base = QUANT_RE.sub("", model_key)
    return MODELS[base][3:] if base in MODELS else (base, base)


def quantization(model_key):
    m = QUANT_RE.search(model_key)
    return m.group(1) if m else "unknown"


def opt(value, cast):
    return None if value is None else cast(value)


def compact(value):
    return json.dumps(value, separators=(",", ":"))


def main():
    if not SOURCE.exists():
        sys.exit(f"ERROR: {SOURCE.relative_to(ROOT)} not found (Git LFS content not pulled?)")
    runs = json.loads(SOURCE.read_text()).get("runs", [])
    if not runs:
        sys.exit(f"ERROR: no runs in {SOURCE.relative_to(ROOT)}")

    models = []
    answers = []  # (question_id, domain, model_key, correct) for FP16 runs
    for run_id, run in enumerate(runs, start=1):
        key = run["model_key"]
        family, p_eff, p_total = model_meta(key)
        display, short = model_names(key)
        quant = quantization(key)
        models.append(
            {
                "id": run_id,
                "key": key,
                "family": family,
                "params_eff": p_eff,
                "params_total": p_total,
                "quantization": quant,
                "display_name": display,
                "short_name": short,
                "accuracy": float(run.get("accuracy") or 0),
                "total_time_sec": float(run.get("total_time_sec") or 0),
                "avg_tokens_per_sec": float(run.get("avg_tokens_per_sec") or 0),
                "peak_vram_mb": opt(run.get("peak_vram_mb"), float),
                "avg_vram_mb": opt(run.get("avg_vram_mb"), float),
                "total_eval_tokens": opt(run.get("total_eval_tokens"), int),
                "total_prompt_tokens": opt(run.get("total_prompt_tokens"), int),
                "domain_accuracy": {
                    str(int(domain)): float(da.get("accuracy") or 0)
                    for domain, da in sorted((run.get("domain_accuracy") or {}).items(), key=lambda d: int(d[0]))
                },
            }
        )
        if quant == "fp16":
            results = run.get("question_results") or []
            items = results.items() if isinstance(results, dict) else enumerate(results)
            answers += [(str(i), int(q.get("domain") or 0), key, bool(q.get("correct"))) for i, q in items]
    models.sort(key=lambda m: (m["family"], m["params_eff"], m["key"]))

    # Per question (sorted by id as text), each FP16 model's 1/0
    per_question = {}
    for qid, domain, key, correct in sorted(answers, key=lambda a: a[0]):
        q = per_question.setdefault(qid, {"qid": qid, "domain": domain, "results": {}})
        q["results"][key] = 1 if correct else 0

    # FP16 wrong-answer counts, and how often each pair of models was wrong together
    wrong_by_question = defaultdict(set)
    for qid, _, key, correct in answers:
        if not correct:
            wrong_by_question[qid].add(key)
    wrong_counts = defaultdict(int)
    pairs = defaultdict(int)
    for keys in wrong_by_question.values():
        for a in keys:
            wrong_counts[a] += 1
            for b in keys:
                if a < b:
                    pairs[f"{a}|{b}"] += 1

    OUTPUT.parent.mkdir(parents=True, exist_ok=True)
    OUTPUT.write_text(
        "// Generated by scripts/build_cissp_data.py from data/cissp_results.json. Do not edit.\n"
        f"window.CISSP_MODELS = {compact(models)};\n"
        f"window.CISSP_PER_QUESTION = {compact(list(per_question.values()))};\n"
        f"window.CISSP_AGREEMENT = {compact({'wrong_counts': dict(sorted(wrong_counts.items())), 'pairs': dict(sorted(pairs.items()))})};\n"
    )
    print(f"Wrote {OUTPUT.relative_to(ROOT)} ({OUTPUT.stat().st_size / 1024:.0f} KB, {len(runs)} runs)")


if __name__ == "__main__":
    main()
