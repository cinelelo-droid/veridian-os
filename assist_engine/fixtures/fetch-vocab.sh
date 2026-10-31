#!/bin/sh
# Fetch the real reference artifacts (NOT committed — too big) into
# fixtures/real/ and verify against SHA256SUMS.txt:
#   * ggml-vocab-llama-bpe.gguf — llama.cpp's vocab-only GGUF v3 for
#     Llama-3-class models (gpt2 model + llama-bpe pretok, 128256
#     tokens), the vocab the charter's G5 candidates ship.
#   * SmolLM2-135M-Instruct-Q4_0.gguf (G7) — the instruct-class
#     milestone model (92 MiB): gpt2 model + smollm pretok, 49152
#     tokens, ChatML specials. The TCG runner reads it via
#     --model-file (or $G7_MODEL_FILE).
set -eu
cd "$(dirname "$0")"
mkdir -p real
curl -fsSL -o real/ggml-vocab-llama-bpe.gguf \
    "https://raw.githubusercontent.com/ggml-org/llama.cpp/master/models/ggml-vocab-llama-bpe.gguf"
curl -fsSL -o real/SmolLM2-135M-Instruct-Q4_0.gguf \
    "https://huggingface.co/bartowski/SmolLM2-135M-Instruct-GGUF/resolve/main/SmolLM2-135M-Instruct-Q4_0.gguf"
sha256sum -c SHA256SUMS.txt --ignore-missing
echo "OK — real artifacts at fixtures/real/ (gitignored). Re-run gated tests with:"
echo "  cargo test -p assistant-model -p assistant-tokenizer -- --include-ignored"
