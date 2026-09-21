#!/bin/sh
# Fetch the real reference vocab (NOT committed — too big) into fixtures/real/
# and verify it against SHA256SUMS.txt. This is the vocab the charter's G5
# candidates actually ship inside their GGUFs (llama-bpe, 128256 tokens).
set -eu
cd "$(dirname "$0")"
mkdir -p real
curl -fsSL -o real/ggml-vocab-llama-bpe.gguf \
    "https://raw.githubusercontent.com/ggml-org/llama.cpp/master/models/ggml-vocab-llama-bpe.gguf"
sha256sum -c SHA256SUMS.txt --ignore-missing
echo "OK — real vocab at fixtures/real/ (gitignored). Re-run gated tests with:"
echo "  cargo test -p assistant-model -p assistant-tokenizer -- --include-ignored"
