# veridian-tiny-v1 (demo checkpoint)

This is a small decoder-only model trained from scratch for the VeridianOS
inference demo. It is **not** a general-purpose language model and its
quality is intentionally limited.

## Origin and license

Training corpus: selected Markdown documentation from this repository,
licensed **MIT OR Apache-2.0** (see the repository `LICENSE`). The exact
files, byte counts and SHA-256 digests are listed below. No external or
third-party text is used.

## Artifacts

- `veridian-tiny-v1-f32.vdm`: 2906176 bytes, SHA-256 `f777f212dbf1473292e86f6216cac7e6c978634516c5165b166bd33336c9ab70`
- `veridian-tiny-v1-int4.vdm`: 1136704 bytes, SHA-256 `c54d1c464a88e052df08e9509071deff4d4b7ec99e422ce547c0221b1903e4b1`
- `golden.json`: prompt, token ids, greedy output, cross-implementation errors
- `tokenizer.json`: byte-bpe-v1 vocabulary and merge ranks

## Architecture

`veridian.llama1`, 4 layers, d_model=128, 4 query heads,
2 KV heads, head_dim=32, ffn=256, vocab=1024,
context=256, RoPE theta=10000.0, RMSNorm eps=1e-05,
SwiGLU, tied embeddings. INT4 is group-wise symmetric (scale = max_abs/7,
group=8) on the seven linear projections; embeddings, norms
and the LM head stay F32.

## Training

2200 steps, batch 16, sequence 128, AdamW lr 0.001,
722048 parameters, 98379 train tokens, 10931 validation tokens.
Validation loss (non-overlapping windows): 5.1499. Corpus SHA-256: `6f26e7c82ac21bc4a6f4e419a237db5c69c473e053f44a7f064e575e5bb8bf2d`.

Reproduce with:

```bash
python -m tools.llm.train_demo --steps 2200 --batch 16 --seq 128
```

## Corpus provenance

| file | bytes | sha256 |
|---|---:|---|
| `README.md` | 1093 | `4f6a612c218e7181e2b5842906b453ee4b232264e53e8c1c790a73a3d497a0c9` |
| `PLAN.md` | 22113 | `ead93278d9f6bbf0a9f764f0e4494291b123e21f059147a2cc7ce44dc6f2f0d4` |
| `PLAN-CLOSURE.md` | 46929 | `0346859c2f0c137ecc4bd9d6d18ce02b6de100d3af193cff27cce5024f6dae2f` |
| `PLAN-PHASE2-IMPL.md` | 22112 | `846ceb6bf0aaef40bd66a6e5694dffa1950f1c9b0fe6733b78e2c38b0722f1e8` |
| `PLAN-PHASE3-IMPL.md` | 13335 | `34566532b4bdc2331a2da44d266ede3ef933b0c152d74a546cfe9245276c2de0` |
| `PLAN-PHASE4-IMPL.md` | 9908 | `2756026d8eb267d9a27e235578bc96c6e467f6151c33118ebe9cfc16802d71ae` |
| `PLAN-PHASE6.md` | 25954 | `7502111f1438bc8bc78c17919c6be9205bc5f66695f48e33e2d3578ec284447f` |
| `PLAN-PHASE7.md` | 16763 | `260668b43a795438c8a3b083116851db57b2975107d64acfa91c82761cb4a855` |
| `REVIEW.md` | 19476 | `c1f9a41acd1b3b0e2a06a26ac0b27d79eb0d2a404c4b5c6167c50d83ac5a7b11` |
| `WORKORDER-PHASE7-5-6.md` | 27189 | `94654c6fad90c566675a25ecf90d22fe4005f58e9fb86e42fe8f65e8c9eaa70b` |
| `docs/ring0/THREAT_MODEL.md` | 13437 | `301d18a0b43ba7a700732bf222d85fff46f7f5b5e6033eca7dc1111c849f25c3` |
| `docs/ring0/KERNEL_INVARIANTS.md` | 21481 | `0ddbf30053f66f65d0db6033f8f315fe4011a2b442ac02496bcac305639acc41` |

## Limitations

- Tiny model, tiny corpus, technical-documentation domain only.
- Not instruction-tuned; it continues text rather than answering questions.
- INT4 is a weight-only demo quantization; logits differ from F32 by up to
  2.1861 (measured on the demo prompt).
- The committed weights are the artifact; CPU training is seed-controlled but
  bit-for-bit reproducibility across PyTorch builds is not claimed.

Generated (UTC): 2026-10-23T19:42:16Z
