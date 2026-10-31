"""Generate deterministic CI fixtures and independent goldens.

The fixture weights are random and exist only to exercise the arithmetic and
validation paths. They are not a language model and must never be presented
as evidence of generation quality. The trained demo model is built by
train_demo.py and is documented separately.
"""

from __future__ import annotations

import json
from pathlib import Path

import numpy as np

from . import bpe, refimpl, vdlm

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "crates" / "veridian-llm" / "fixtures"
CORPUS = (
    b"the quick brown fox jumps over the lazy dog. "
    b"Hello, world! VeridianOS is a microkernel operating system. "
    b"1234567890 42 3.14159\n"
    b"Tokens, merges, attention, cache, session, prompt, token, model.\n"
) * 8


def make_config(vocab: int) -> vdlm.Config:
    return vdlm.Config(
        n_layers=2,
        d_model=32,
        n_heads=4,
        n_kv_heads=2,
        head_dim=8,
        ffn_dim=64,
        vocab_size=vocab,
        context_len=64,
        rope_theta=10000.0,
        rms_eps=1e-5,
        int4_group_size=32,
        tied_embeddings=True,
    )


def make_weights(cfg: vdlm.Config, rng: np.random.Generator) -> dict[str, np.ndarray]:
    d = cfg.d_model
    weights: dict[str, np.ndarray] = {}
    weights["tok_embed"] = rng.normal(0.0, 0.08, size=(cfg.vocab_size, d)).astype(np.float32)
    weights["final_norm"] = (1.0 + rng.normal(0.0, 0.01, size=d)).astype(np.float32)
    for layer in range(cfg.n_layers):
        p = f"l{layer}."
        weights[p + "attn_norm"] = (1.0 + rng.normal(0.0, 0.01, size=d)).astype(np.float32)
        weights[p + "ffn_norm"] = (1.0 + rng.normal(0.0, 0.01, size=d)).astype(np.float32)
        weights[p + "q_proj"] = rng.normal(0.0, 0.05, size=(d, d)).astype(np.float32)
        weights[p + "k_proj"] = rng.normal(0.0, 0.05, size=(cfg.kv_dim, d)).astype(np.float32)
        weights[p + "v_proj"] = rng.normal(0.0, 0.05, size=(cfg.kv_dim, d)).astype(np.float32)
        weights[p + "o_proj"] = rng.normal(0.0, 0.05, size=(d, d)).astype(np.float32)
        weights[p + "gate_proj"] = rng.normal(0.0, 0.05, size=(cfg.ffn_dim, d)).astype(np.float32)
        weights[p + "up_proj"] = rng.normal(0.0, 0.05, size=(cfg.ffn_dim, d)).astype(np.float32)
        weights[p + "down_proj"] = rng.normal(0.0, 0.05, size=(d, cfg.ffn_dim)).astype(np.float32)
    return weights


def tokenizer_goldens(model: vdlm.LoadedModel) -> str:
    cases = [
        (0, b"", False),
        (0, b"hello world", False),
        (0, b"Hello, World!", False),
        (0, b"  leading and trailing  ", False),
        (0, "Café — naïve".encode("utf-8"), False),
        (0, "🦀 emoji".encode("utf-8"), False),
        (0, b"<bos>literal</bos>", False),
        (0, b"\t\n", False),
        (0, b"VeridianOS is a microkernel.", False),
        (1, b"<bos>x<eos>", True),
        (1, b"a<bos><eos>b", True),
    ]
    lines = []
    for mode, data, allow_special in cases:
        ids = bpe.encode(data, model.merges, add_bos=False, allow_special=allow_special)
        decoded = bpe.decode(ids, model.tokens, skip_special=True)
        lines.append(f"{mode}\t{data.hex()}\t{','.join(map(str, ids))}\t{decoded.hex()}")
    return "\n".join(lines) + "\n"


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    tokens, merges = bpe.train_bpe(CORPUS, 62)
    cfg = make_config(len(tokens))
    cfg.validate()
    rng = np.random.default_rng(0x5EED_2026)
    weights = make_weights(cfg, rng)

    f32_path = OUT / "tiny-f32.vdm"
    int4_path = OUT / "tiny-int4.vdm"
    sha_f32 = vdlm.write_vdlm(f32_path, cfg, vdlm.build_tensors(cfg, weights, quantize=False), tokens, merges)
    sha_int4 = vdlm.write_vdlm(int4_path, cfg, vdlm.build_tensors(cfg, weights, quantize=True), tokens, merges)

    model_f32 = vdlm.read_vdlm(f32_path)
    model_int4 = vdlm.read_vdlm(int4_path)
    prompt = "Hello, world! 12345 the quick brown fox"
    ids = refimpl.encode_text(model_f32, prompt, add_bos=True)
    logits_f32 = refimpl.forward(model_f32, ids)
    logits_int4 = refimpl.forward(model_int4, ids)
    (OUT / "tiny-f32.logits.bin").write_bytes(np.asarray(logits_f32, dtype="<f4").tobytes())
    (OUT / "tiny-int4.logits.bin").write_bytes(np.asarray(logits_int4, dtype="<f4").tobytes())

    greedy_f32, text_f32 = refimpl.greedy(model_f32, prompt, 12)
    greedy_int4, text_int4 = refimpl.greedy(model_int4, prompt, 12)
    diff = float(np.max(np.abs(logits_f32 - logits_int4)))
    (OUT / "tiny_meta.json").write_text(
        json.dumps(
            {
                "note": "random arithmetic fixture, not a language model",
                "prompt": prompt,
                "prompt_ids": ids,
                "vocab_size": cfg.vocab_size,
                "merges": len(merges),
                "sha256_f32": sha_f32,
                "sha256_int4": sha_int4,
                "greedy_f32": greedy_f32,
                "greedy_int4": greedy_int4,
                "greedy_text_f32": text_f32,
                "greedy_text_int4": text_int4,
                "max_abs_logit_diff_int4_vs_f32": diff,
            },
            indent=2,
        )
        + "\n"
    )
    (OUT / "tokenizer_goldens.txt").write_text(tokenizer_goldens(model_f32))
    (OUT / "tiny_expected.txt").write_text(
        f"prompt={prompt}\n"
        f"prompt_ids={','.join(map(str, ids))}\n"
        f"greedy_f32={','.join(map(str, greedy_f32))}\n"
        f"greedy_int4={','.join(map(str, greedy_int4))}\n"
        f"int4_vs_f32_max={diff:.9f}\n"
        f"vocab={cfg.vocab_size}\n"
        f"context={cfg.context_len}\n"
    )
    (OUT / "README.md").write_text(
        "# LLM test fixtures\n\n"
        "`tiny-f32.vdm` and `tiny-int4.vdm` are deterministic **random-weight**\n"
        "checkpoints generated by `tools/llm/gen_fixture.py` (seed `0x5EED2026`).\n"
        "They exist to prove arithmetic, format validation, tokenizer behaviour,\n"
        "KV-cache isolation and prefill/decode equivalence. They are not a language\n"
        "model and their output has no linguistic meaning.\n\n"
        "Goldens (`*.logits.bin`, `tiny_meta.json`, `tokenizer_goldens.txt`) come\n"
        "from the independent NumPy reference in `tools/llm/refimpl.py`.\n"
    )
    print(f"f32={f32_path} sha256={sha_f32} bytes={f32_path.stat().st_size}")
    print(f"int4={int4_path} sha256={sha_int4} bytes={int4_path.stat().st_size}")
    print(f"prompt_ids={ids}")
    print(f"max_abs_logit_diff_int4_vs_f32={diff:.6f}")
    print(f"greedy_f32={greedy_f32} text={text_f32!r}")
    print(f"greedy_int4={greedy_int4} text={text_int4!r}")


if __name__ == "__main__":
    main()
