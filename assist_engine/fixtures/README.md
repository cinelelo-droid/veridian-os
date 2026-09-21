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
