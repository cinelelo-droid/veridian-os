"""Independent NumPy forward pass for VDLM checkpoints.

This is a separate implementation from crates/veridian-llm. It is the oracle
for logits, greedy tokens and tokenizer goldens. INT4 weights are dequantized
by the reader before this code sees them; the resulting float32 math is the
same operation sequence as the Rust scalar reference.
"""

from __future__ import annotations

import argparse
from pathlib import Path

import numpy as np

from . import bpe, vdlm


def rope_tables(cfg: vdlm.Config) -> tuple[np.ndarray, np.ndarray]:
    half = cfg.head_dim // 2
    idx = np.arange(half, dtype=np.float32)
    exponent = np.float32(-2.0) * idx / np.float32(cfg.head_dim)
    inv_freq = np.power(np.float32(cfg.rope_theta), exponent, dtype=np.float32)
    positions = np.arange(cfg.context_len, dtype=np.float32)[:, None]
    angles = positions * inv_freq[None, :]
    return (
        np.cos(angles, dtype=np.float32).astype(np.float32),
        np.sin(angles, dtype=np.float32).astype(np.float32),
    )


def rms_norm(x: np.ndarray, weight: np.ndarray, eps: float) -> np.ndarray:
    mean = np.mean(x * x, axis=-1, keepdims=True, dtype=np.float32)
    inv = np.float32(1.0) / np.sqrt(mean + np.float32(eps), dtype=np.float32)
    return (x * inv * weight).astype(np.float32)


def linear(x: np.ndarray, w: np.ndarray) -> np.ndarray:
    return (x @ w.T).astype(np.float32)


def apply_rope(x: np.ndarray, cos: np.ndarray, sin: np.ndarray) -> np.ndarray:
    # x: [T, heads, head_dim], cos/sin: [T, head_dim/2]
    half = x.shape[-1] // 2
    x1 = x[..., :half]
    x2 = x[..., half:]
    c = cos[:, None, :]
    s = sin[:, None, :]
    return np.concatenate([x1 * c - x2 * s, x2 * c + x1 * s], axis=-1).astype(np.float32)


def softmax_rows(scores: np.ndarray) -> np.ndarray:
    m = np.max(scores, axis=-1, keepdims=True)
    e = np.exp((scores - m).astype(np.float32)).astype(np.float32)
    s = np.sum(e, axis=-1, keepdims=True, dtype=np.float32)
    return (e / s).astype(np.float32)


def forward(model: vdlm.LoadedModel, token_ids: list[int], all_logits: bool = False):
    cfg = model.cfg
    w = model.tensors
    ids = np.asarray(token_ids, dtype=np.int64)
    if ids.size == 0:
        raise ValueError("empty token sequence")
    if ids.max() >= cfg.vocab_size or ids.min() < 0:
        raise ValueError("token id out of range")
    if ids.size > cfg.context_len:
        raise ValueError("sequence exceeds context")
    cos, sin = rope_tables(cfg)
    cos = cos[: ids.size]
    sin = sin[: ids.size]
    x = w["tok_embed"][ids].astype(np.float32)
    scale = np.float32(1.0) / np.sqrt(np.float32(cfg.head_dim), dtype=np.float32)
    t = ids.size

    for layer in range(cfg.n_layers):
        prefix = f"l{layer}."
        h = rms_norm(x, w[prefix + "attn_norm"], cfg.rms_eps)
        q = linear(h, w[prefix + "q_proj"]).reshape(t, cfg.n_heads, cfg.head_dim)
        k = linear(h, w[prefix + "k_proj"]).reshape(t, cfg.n_kv_heads, cfg.head_dim)
        v = linear(h, w[prefix + "v_proj"]).reshape(t, cfg.n_kv_heads, cfg.head_dim)
        q = apply_rope(q, cos, sin)
        k = apply_rope(k, cos, sin)

        attn = np.zeros((t, cfg.n_heads, cfg.head_dim), dtype=np.float32)
        mask = np.triu(np.ones((t, t), dtype=bool), k=1)
        group = cfg.group_size
        for head in range(cfg.n_heads):
            kv_head = head // group
            scores = (q[:, head, :] @ k[:, kv_head, :].T).astype(np.float32) * scale
            scores = np.where(mask, np.float32(-np.inf), scores).astype(np.float32)
            probs = softmax_rows(scores)
            attn[:, head, :] = (probs @ v[:, kv_head, :]).astype(np.float32)
        attn = attn.reshape(t, cfg.d_model)
        x = (x + linear(attn, w[prefix + "o_proj"])).astype(np.float32)

        h = rms_norm(x, w[prefix + "ffn_norm"], cfg.rms_eps)
        gate = linear(h, w[prefix + "gate_proj"])
        up = linear(h, w[prefix + "up_proj"])
        silu = (gate / (np.float32(1.0) + np.exp(-gate).astype(np.float32))).astype(np.float32)
        ffn = (silu * up).astype(np.float32)
        x = (x + linear(ffn, w[prefix + "down_proj"])).astype(np.float32)

    if all_logits:
        normed = rms_norm(x, w["final_norm"], cfg.rms_eps)
    else:
        normed = rms_norm(x[-1:, :], w["final_norm"], cfg.rms_eps)
    head = w["tok_embed"] if cfg.tied_embeddings else w["lm_head"]
    logits = (normed @ head.T).astype(np.float32)
    return logits if all_logits else logits[0]


def encode_text(model: vdlm.LoadedModel, text: str, add_bos: bool = True) -> list[int]:
    return bpe.encode(text.encode("utf-8"), model.merges, add_bos=add_bos)


def decode_ids(model: vdlm.LoadedModel, ids: list[int]) -> str:
    return bpe.decode(ids, model.tokens, skip_special=True).decode("utf-8", errors="replace")


def greedy(model: vdlm.LoadedModel, text: str, max_new: int) -> tuple[list[int], str]:
    ids = encode_text(model, text, add_bos=True)
    generated: list[int] = []
    for _ in range(max_new):
        logits = forward(model, ids)
        nxt = int(np.argmax(logits))
        if nxt == model.cfg.eos_id:
            break
        ids.append(nxt)
        generated.append(nxt)
        if len(ids) >= model.cfg.context_len:
            break
    return generated, decode_ids(model, generated)


def main() -> None:
    parser = argparse.ArgumentParser(description="VDLM NumPy reference")
    parser.add_argument("model")
    parser.add_argument("prompt")
    parser.add_argument("--max-new", type=int, default=16)
    parser.add_argument("--logits-out")
    args = parser.parse_args()

    model = vdlm.read_vdlm(args.model)
    print(f"sha256={model.sha256}")
    print(f"tensors={len(model.tensors)} int4={len(model.int4_names)}")
    ids = encode_text(model, args.prompt, add_bos=True)
    print(f"prompt_ids={ids}")
    logits = forward(model, ids)
    if args.logits_out:
        Path(args.logits_out).write_bytes(np.asarray(logits, dtype="<f4").tobytes())
    top = np.argsort(-logits)[:8]
    print("top=" + ",".join(f"{int(i)}:{float(logits[i]):.6f}" for i in top))
    generated, text = greedy(model, args.prompt, args.max_new)
    print(f"greedy_ids={generated}")
    print(f"greedy_text={text!r}")


if __name__ == "__main__":
    main()
