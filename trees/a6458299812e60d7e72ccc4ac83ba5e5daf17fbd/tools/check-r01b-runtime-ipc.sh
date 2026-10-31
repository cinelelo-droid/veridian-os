#!/usr/bin/env bash
# Lane-12 (syscall-e2e) compile guard for the `r01b-runtime-ipc` kernel
# feature.
#
# Why this exists: the feature gates the R0.1B.3 causal-trace hook
# (kernel/src/syscall/r01b3_trace.rs) plus the ipc_test fault-injection
# arms — code that NO default build compiles, so signature drift there
# goes invisible until someone enables it (19x E0308 found 2026-10-14:
# r01b3_trace::event has taken `&Capability` since REV-01 a46d819 while
# every call site still passed an owned `endpoint_cap`).
#
# This is a plain `cargo check` — no workspace-wide build (build-std in
# .cargo/config.toml breaks sibling crates), no codegen, no mutex needed.
# Exit 0 = feature compiles; non-zero = fix the drift before landing.
#
# Usage:  bash tools/check-r01b-runtime-ipc.sh
set -euo pipefail
cd "$(dirname "$0")/.."
exec cargo check -p veridian-kernel --target x86_64-unknown-none --features r01b-runtime-ipc
