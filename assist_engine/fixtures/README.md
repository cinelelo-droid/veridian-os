# assist_engine fixtures

- `tiny-bpe.gguf` — committed. A real GGUF v3 file (~3.3 KiB) with a
  byte-level BPE vocab (256 byte tokens + 9 merges + BOS/EOS), `tinybpe.*`
  scalars, and one F32 + one Q4_0 tensor. Regenerate deterministically:
  `python3 make_tiny_bpe_gguf.py` (sha256 must stay
  `8b619e79…`; if the vocab changes, update the pinned ids in
  `tokenizer/tests/tiny_vocab.rs` and `model/tests/gguf.rs`).
- `fetch-vocab.sh` — fetches the real reference vocab
  (`ggml-vocab-llama-bpe.gguf`, 128256 tokens) into `real/` (gitignored),
  checksum-verified against `SHA256SUMS.txt`. Full-scale tests marked
  `#[ignore]` pick it up when present.
- `stories260k.gguf` — committed. The G5 milestone model:
  `klosax/tinyllamas-stories-260k` (TinyStories-scale llama arch —
  291,264 params, vocab 512, dim 64, 5 layers, 8 heads / 4 kv-heads,
  head_dim 8, hidden 172, ctx 512, all tensors F32) transcoded
  GGUF v1→v3 by `tools/gguf_v1_to_v3.py` (v1 field widths widened,
  tensor payloads byte-identical). sha256
  `3c4a7c3a…`. The host pin `decode/tests/gguf_stories.rs` runs the
  full encode→forward→greedy-decode loop on it; the TCG leg stages
  it through vfs into the assistant's grant (`--model-file`).
- `stories260k.q8_0.gguf` — committed. The same checkpoint quantized
  to Q8_0 by `tools/gguf_quantize.py` (reference ggml quantizers;
  every eligible 2-d tensor — inner dim % 32 — re-encoded; 1-d norms
  and `ffn_down` (inner 172) stay F32). sha256 `e3902239…`.
- `stories260k.mixed.gguf` — committed. Same source, `--type mixed`:
  eligible tensors cycle Q8_0→Q4_0→Q4_1→Q5_0→Q5_1 in file order, so
  one forward exercises every supported quant block decoder.
  sha256 `1c615245…`. Both quantized fixtures are pinned by
  `decode/tests/gguf_quant.rs`.
