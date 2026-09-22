#!/usr/bin/env bash
# Phase 39.3 — conformance/fuzz corpus replay + seeded sweeps.
#
# Runs the five host-side pure-parser harnesses (d3-wire, n1-vb-wire,
# vsock-frames, virtq-desc, pci-cfg-write): the committed corpus
# replays verbatim against expected.txt, then SplitMix64-seeded sweeps
# exercise each surface past the corpus's edges.
#
# NEUTRAL CWD: the repo-root .cargo/config.toml sets
# [unstable] build-std, which poisons a host-target build — cargo is
# invoked from /tmp with an explicit --manifest-path.
#
#   tools/run-r39-3-fuzz.sh          # corpus + sweeps (exit nonzero on drift)
#   tools/run-r39-3-fuzz.sh --test   # cargo test (the lib's corpus+unit tests)
#
# Exit status: fuzz-run's — nonzero iff any committed case drifts from
# its pinned verdict (a finding; disposition it in FINDINGS.md, never
# edit expected.txt to silence it — P39-R8).

set -euo pipefail

REPO="$(cd "$(dirname "$0")/.." && pwd)"
MANIFEST="$REPO/conformance/fuzz/Cargo.toml"

cd /tmp
if [ "${1:-}" = "--test" ]; then
    exec cargo test --manifest-path "$MANIFEST"
fi
exec cargo run --manifest-path "$MANIFEST" --bin fuzz-run
