"""Train, export and document the small demo checkpoint.

Corpus: selected documentation from this repository, licensed MIT OR
Apache-2.0 (see LICENSE). Every source file and the final artifacts are
hashed in models/demo/README.md and golden.json.

The demo is deliberately small. It proves an end-to-end trained model can be
loaded and generated from; it is not a claim of useful general language
ability.
"""

from __future__ import annotations

import argparse
import datetime as dt
import hashlib
import json
import math
import time
from pathlib import Path

import numpy as np
import torch

from . import bpe, model, refimpl, vdlm

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "models" / "demo"
CORPUS_FILES = [
    "README.md",
    "PLAN.md",
    "PLAN-CLOSURE.md",
    "PLAN-PHASE2-IMPL.md",
    "PLAN-PHASE3-IMPL.md",
    "PLAN-PHASE4-IMPL.md",
    "PLAN-PHASE6.md",
    "PLAN-PHASE7.md",
    "REVIEW.md",
    "WORKORDER-PHASE7-5-6.md",
    "docs/ring0/THREAT_MODEL.md",
    "docs/ring0/KERNEL_INVARIANTS.md",
]
DEMO_PROMPT = "In this phase"


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def build_corpus() -> tuple[bytes, list[dict]]:
    parts = []
    manifest = []
    for rel in CORPUS_FILES:
        path = ROOT / rel
        data = path.read_bytes()
        parts.append(data)
        manifest.append(
            {
                "path": rel,
                "bytes": len(data),
                "sha256": sha256_bytes(data),
            }
        )
    corpus = b"\n\n".join(parts)
    return corpus, manifest


def load_or_train_tokenizer(
    corpus: bytes, vocab_size: int, corpus_sha: str
) -> tuple[list[bytes], list[tuple[int, int]]]:
    cache = OUT / "tokenizer.json"
    if cache.exists():
        data = json.loads(cache.read_text())
        tokens = [bytes.fromhex(h) for h in data["tokens"]]
        merges = [tuple(pair) for pair in data["merges"]]
        if len(tokens) == vocab_size and data.get("corpus_sha256") == corpus_sha:
            print(f"[tokenizer] reusing {cache} vocab={len(tokens)} merges={len(merges)}")
            return tokens, merges
    print(f"[tokenizer] training byte-bpe-v1 vocab={vocab_size} ...")
    start = time.time()
    tokens, merges = bpe.train_bpe(corpus, vocab_size - bpe.BASE_VOCAB)
    cache.write_text(
        json.dumps(
            {
                "format": "byte-bpe-v1",
                "corpus_sha256": corpus_sha,
                "tokens": [t.hex() for t in tokens],
                "merges": merges,
            }
        )
        + "\n"
    )
    print(f"[tokenizer] trained in {time.time() - start:.1f}s tokens={len(tokens)} merges={len(merges)}")
    return tokens, merges


def lr_at(step: int, steps: int, base: float, warmup: int = 100) -> float:
    if step < warmup:
        return base * (step + 1) / warmup
    progress = (step - warmup) / max(1, steps - warmup)
    return base * (0.1 + 0.9 * 0.5 * (1.0 + math.cos(math.pi * progress)))


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--steps", type=int, default=2200)
    parser.add_argument("--batch", type=int, default=16)
    parser.add_argument("--seq", type=int, default=128)
    parser.add_argument("--vocab", type=int, default=1024)
    parser.add_argument("--lr", type=float, default=1e-3)
    parser.add_argument("--threads", type=int, default=6)
    parser.add_argument("--from-state", default=None, help="export an existing train_state.pt without training")
    parser.add_argument("--int4-group", type=int, default=8)
    args = parser.parse_args()

    OUT.mkdir(parents=True, exist_ok=True)
    torch.set_num_threads(args.threads)
    torch.manual_seed(1234)
    np.random.seed(1234)
    rng = np.random.default_rng(1234)

    corpus, manifest = build_corpus()
    corpus_sha = sha256_bytes(corpus)
    print(f"[corpus] files={len(manifest)} bytes={len(corpus)} sha256={corpus_sha}")
    tokens, merges = load_or_train_tokenizer(corpus, args.vocab, corpus_sha)
    vocab_size = len(tokens)

    print("[data] encoding corpus ...")
    ids = bpe.encode(corpus, merges, add_bos=False)
    if len(ids) < args.seq * 4:
        raise SystemExit("corpus too small")
    split = int(len(ids) * 0.9)
    train_ids = torch.tensor(ids[:split], dtype=torch.long)
    val_ids = torch.tensor(ids[split:], dtype=torch.long)
    print(f"[data] tokens={len(ids)} train={len(train_ids)} val={len(val_ids)}")

    if args.from_state:
        saved = torch.load(args.from_state, map_location="cpu", weights_only=False)
        cfg = model.LlamaConfig(**saved["config"])
        net = model.TinyLlama(cfg)
        net.load_state_dict(saved["state_dict"])
        net.eval()
        args.steps = int(saved.get("steps", 0))
        args.batch = int(saved.get("batch", args.batch))
        args.seq = int(saved.get("seq", args.seq))
        args.lr = float(saved.get("lr", args.lr))
        params = sum(p.numel() for p in net.parameters())
        losses = []
        with torch.no_grad():
            for start_i in range(0, max(0, len(val_ids) - args.seq - 1), args.seq):
                vx = val_ids[start_i : start_i + args.seq].unsqueeze(0)
                vy = val_ids[start_i + 1 : start_i + args.seq + 1].unsqueeze(0)
                losses.append(float(net.loss(vx, vy)))
        best_val = sum(losses) / len(losses) if losses else float("nan")
        print(f"[export-only] state={args.from_state} val_loss={best_val:.4f}")
    else:
        cfg = model.LlamaConfig(vocab_size=vocab_size)
        net = model.TinyLlama(cfg)
        params = sum(p.numel() for p in net.parameters())
        print(f"[model] params={params} d={cfg.d_model} layers={cfg.n_layers} ctx={cfg.context_len}")
        opt = torch.optim.AdamW(net.parameters(), lr=args.lr, betas=(0.9, 0.95), weight_decay=0.1)
        best_val = float("inf")
        start = time.time()

        def batch_from(data: torch.Tensor) -> tuple[torch.Tensor, torch.Tensor]:
            ix = torch.randint(0, len(data) - args.seq - 1, (args.batch,))
            x = torch.stack([data[i : i + args.seq] for i in ix])
            y = torch.stack([data[i + 1 : i + args.seq + 1] for i in ix])
            return x, y

        net.train()
        for step in range(1, args.steps + 1):
            lr = lr_at(step, args.steps, args.lr)
            for group in opt.param_groups:
                group["lr"] = lr
            x, y = batch_from(train_ids)
            loss = net.loss(x, y)
            opt.zero_grad(set_to_none=True)
            loss.backward()
            torch.nn.utils.clip_grad_norm_(net.parameters(), 1.0)
            opt.step()

            if step % 100 == 0 or step == 1:
                net.eval()
                with torch.no_grad():
                    vx, vy = batch_from(val_ids)
                    val = float(net.loss(vx, vy))
                net.train()
                best_val = min(best_val, val)
                elapsed = time.time() - start
                print(
                    f"[train] step={step}/{args.steps} loss={float(loss):.4f} "
                    f"val={val:.4f} lr={lr:.2e} elapsed={elapsed:.1f}s"
                )

        net.eval()
        state = {
            "config": cfg.__dict__,
            "state_dict": net.state_dict(),
            "vocab_size": vocab_size,
            "corpus_sha256": corpus_sha,
            "train_tokens": len(train_ids),
            "val_tokens": len(val_ids),
            "steps": args.steps,
            "batch": args.batch,
            "seq": args.seq,
            "lr": args.lr,
            "best_val": best_val,
        }
        torch.save(state, OUT / "train_state.pt")

    weights = model.state_dict_to_vdlm(net)
    vcfg = model.vdlm_config(cfg)
    vcfg.int4_group_size = args.int4_group
    f32_path = OUT / "veridian-tiny-v1-f32.vdm"
    int4_path = OUT / "veridian-tiny-v1-int4.vdm"
    sha_f32 = vdlm.write_vdlm(
        f32_path, vcfg, vdlm.build_tensors(vcfg, {k: v.numpy() for k, v in weights.items()}, False), tokens, merges
    )
    sha_int4 = vdlm.write_vdlm(
        int4_path, vcfg, vdlm.build_tensors(vcfg, {k: v.numpy() for k, v in weights.items()}, True), tokens, merges
    )
    print(f"[export] f32 sha256={sha_f32} bytes={f32_path.stat().st_size}")
    print(f"[export] int4 sha256={sha_int4} bytes={int4_path.stat().st_size}")

    m_f32 = vdlm.read_vdlm(f32_path)
    m_int4 = vdlm.read_vdlm(int4_path)
    prompt_ids = refimpl.encode_text(m_f32, DEMO_PROMPT, add_bos=True)
    with torch.no_grad():
        torch_logits = net(torch.tensor([prompt_ids], dtype=torch.long)).float()[0, -1].numpy()
    ref_logits = refimpl.forward(m_f32, prompt_ids)
    torch_diff = float(np.max(np.abs(torch_logits - ref_logits)))
    int4_logits = refimpl.forward(m_int4, prompt_ids)
    quant_diff = float(np.max(np.abs(ref_logits - int4_logits)))
    print(f"[verify] torch-vs-ref-f32 max_abs_diff={torch_diff:.8f}")
    print(f"[verify] int4-vs-f32 max_abs_diff={quant_diff:.6f}")
    if torch_diff > 1e-3:
        raise SystemExit("PyTorch and independent F32 reference diverge")

    greedy_f32, text_f32 = refimpl.greedy(m_f32, DEMO_PROMPT, 24)
    greedy_int4, text_int4 = refimpl.greedy(m_int4, DEMO_PROMPT, 24)
    print(f"[demo] prompt={DEMO_PROMPT!r}")
    print(f"[demo] f32 greedy ids={greedy_f32}")
    print(f"[demo] f32 text={text_f32!r}")
    print(f"[demo] int4 greedy ids={greedy_int4}")
    print(f"[demo] int4 text={text_int4!r}")

    golden = {
        "model_family": "veridian.llama1",
        "format": "VDLM v1",
        "tokenizer": "byte-bpe-v1",
        "prompt": DEMO_PROMPT,
        "prompt_ids": prompt_ids,
        "greedy_f32": greedy_f32,
        "greedy_int4": greedy_int4,
        "greedy_text_f32": text_f32,
        "greedy_text_int4": text_int4,
        "sha256_f32": sha_f32,
        "sha256_int4": sha_int4,
        "bytes_f32": f32_path.stat().st_size,
        "bytes_int4": int4_path.stat().st_size,
        "torch_vs_ref_f32_max_abs": torch_diff,
        "int4_vs_f32_max_abs": quant_diff,
        "int4_group_size": args.int4_group,
        "config": {
            "n_layers": cfg.n_layers,
            "d_model": cfg.d_model,
            "n_heads": cfg.n_heads,
            "n_kv_heads": cfg.n_kv_heads,
            "head_dim": cfg.head_dim,
            "ffn_dim": cfg.ffn_dim,
            "vocab_size": cfg.vocab_size,
            "context_len": cfg.context_len,
            "rope_theta": cfg.rope_theta,
            "rms_eps": cfg.rms_eps,
            "tied_embeddings": True,
        },
        "training": {
            "steps": args.steps,
            "batch": args.batch,
            "seq": args.seq,
            "lr": args.lr,
            "params": params,
            "train_tokens": len(train_ids),
            "val_tokens": len(val_ids),
            "final_val_loss": best_val,
            "corpus_sha256": corpus_sha,
        },
    }
    (OUT / "golden.json").write_text(json.dumps(golden, indent=2) + "\n")

    readme = [
        "# veridian-tiny-v1 (demo checkpoint)",
        "",
        "This is a small decoder-only model trained from scratch for the VeridianOS",
        "inference demo. It is **not** a general-purpose language model and its",
        "quality is intentionally limited.",
        "",
        "## Origin and license",
        "",
        "Training corpus: selected Markdown documentation from this repository,",
        "licensed **MIT OR Apache-2.0** (see the repository `LICENSE`). The exact",
        "files, byte counts and SHA-256 digests are listed below. No external or",
        "third-party text is used.",
        "",
        "## Artifacts",
        "",
        f"- `veridian-tiny-v1-f32.vdm`: {f32_path.stat().st_size} bytes, SHA-256 `{sha_f32}`",
        f"- `veridian-tiny-v1-int4.vdm`: {int4_path.stat().st_size} bytes, SHA-256 `{sha_int4}`",
        "- `golden.json`: prompt, token ids, greedy output, cross-implementation errors",
        "- `tokenizer.json`: byte-bpe-v1 vocabulary and merge ranks",
        "",
        "## Architecture",
        "",
        f"`veridian.llama1`, {cfg.n_layers} layers, d_model={cfg.d_model}, {cfg.n_heads} query heads,",
        f"{cfg.n_kv_heads} KV heads, head_dim={cfg.head_dim}, ffn={cfg.ffn_dim}, vocab={cfg.vocab_size},",
        f"context={cfg.context_len}, RoPE theta={cfg.rope_theta}, RMSNorm eps={cfg.rms_eps},",
        "SwiGLU, tied embeddings. INT4 is group-wise symmetric (scale = max_abs/7,",
        f"group={args.int4_group}) on the seven linear projections; embeddings, norms",
        "and the LM head stay F32.",
        "",
        "## Training",
        "",
        f"{args.steps} steps, batch {args.batch}, sequence {args.seq}, AdamW lr {args.lr},",
        f"{params} parameters, {len(train_ids)} train tokens, {len(val_ids)} validation tokens.",
        f"Validation loss (non-overlapping windows): {best_val:.4f}. Corpus SHA-256: `{corpus_sha}`.",
        "",
        "Reproduce with:",
        "",
        "```bash",
        "python -m tools.llm.train_demo --steps 2200 --batch 16 --seq 128",
        "```",
        "",
        "## Corpus provenance",
        "",
        "| file | bytes | sha256 |",
        "|---|---:|---|",
    ]
    for item in manifest:
        readme.append(f"| `{item['path']}` | {item['bytes']} | `{item['sha256']}` |")
    readme += [
        "",
        "## Limitations",
        "",
        "- Tiny model, tiny corpus, technical-documentation domain only.",
        "- Not instruction-tuned; it continues text rather than answering questions.",
        "- INT4 is a weight-only demo quantization; logits differ from F32 by up to",
        f"  {quant_diff:.4f} (measured on the demo prompt).",
        "- The committed weights are the artifact; CPU training is seed-controlled but",
        "  bit-for-bit reproducibility across PyTorch builds is not claimed.",
        "",
        f"Generated (UTC): {dt.datetime.now(dt.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ')}",
        "",
    ]
    (OUT / "README.md").write_text("\n".join(readme))
    print(f"[done] artifacts in {OUT}")


if __name__ == "__main__":
    main()
