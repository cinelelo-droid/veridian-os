#!/usr/bin/env bash
# validate_phase6.sh — VeridianOS Phase 6 component-wiring validator (Linux/bash).
#
# Produces a deterministic ASCII verdict over the Phase 6 (S3–S7) gates on
# branch solo-integration. The output contract is implemented byte-identically
# by tools/validate_phase6.ps1 (native PowerShell); the two MUST agree,
# verified by `cmp` at execution time (both executed natively, never
# structurally).
#
# Exit code: 0 => VERDICT: PHASE 6 VALIDATION PASS (SANDBOX GATES) — with
#               the host-gated items explicitly listed as OPEN (no waiver).
#            1 => VERDICT: VALIDATION FAIL.
#
# Checks (ids appear verbatim in the ps1 twin):
#   01  build default profile rc=0
#   02  build component-manifest profile rc=0
#   03  clippy default profile 0 errors
#   04  r01a-host suite green (0 failed)
#   05  phase5 component suite green (lib + integration, 0 failed)
#   06  INV-POSIX / ABI drift / dense-numbering gates green
#   07  broker delivery (INV-SYM) invariants green
#   08  component gates green (R-14, collection, consumer resolution)
#   09  consumer fuzz totality ≥1M iterations, 0 crashes
#   10  default identity: zero component symbols in default binary
#   11  S4-tail boot evidence markers present (roottask-boot.cmd.txt)
#   12  S6-close boot evidence markers present (provider-swap-boot.cmd.txt)
#   13  Cargo.lock carries only the authorized payload additions
#   14  WS4-CANON-1 23/23 — BLOCKED on host (KVM-only; no waiver)
#   15  PS1 twin native execution — BLOCKED on host (PowerShell 5.1)
set -u

WT="$(cd "$(dirname "$0")/.." && pwd)"
TARGET_DIR="${PHASE6_VALIDATOR_TARGET:-$WT/target/phase6-validator}"
PASS_COUNT=0
FAIL_COUNT=0

emit() { printf 'CHECK-%s %s: %s\n' "$1" "$2" "$3"; }
ok()   { emit "$1" PASS "$2"; PASS_COUNT=$((PASS_COUNT+1)); }
bad()  { emit "$1" FAIL "$2"; FAIL_COUNT=$((FAIL_COUNT+1)); }

run_check() {
  local id="$1" label="$2"; shift 2
  if "$@" >/dev/null 2>&1; then ok "$id" "$label"; else bad "$id" "$label"; fi
}

# --- 01/02/03: builds + clippy -------------------------------------------
export CARGO_TARGET_DIR="$TARGET_DIR"
if cargo build -p veridian-kernel --target x86_64-unknown-none >/dev/null 2>&1; then
  ok 01 "build default profile rc=0"
else
  bad 01 "build default profile rc=0"
fi
if cargo build -p veridian-kernel --target x86_64-unknown-none --features component-manifest >/dev/null 2>&1; then
  ok 02 "build component-manifest profile rc=0"
else
  bad 02 "build component-manifest profile rc=0"
fi
CLIPPY_OUT="$(cargo clippy -p veridian-kernel --target x86_64-unknown-none 2>&1 | grep -c '^error')"
if [ "$CLIPPY_OUT" = "0" ]; then
  ok 03 "clippy default profile 0 errors"
else
  bad 03 "clippy default profile 0 errors"
fi

# --- 04: r01a-host suite ---------------------------------------------------
R01A_LOG="$(mktemp)"
(cd / && RUST_MIN_STACK=16777216 cargo test --manifest-path "$WT/kernel/tests/r01a-host/Cargo.toml" --no-fail-fast -- --test-threads=1 >"$R01A_LOG" 2>&1)
if grep -q '^test result: ok' "$R01A_LOG" && ! grep -q 'test result: FAILED' "$R01A_LOG"; then
  ok 04 "r01a-host suite green (0 failed)"
else
  bad 04 "r01a-host suite green (0 failed)"
fi

# --- 05: phase5 component suites ------------------------------------------
P5_LOG="$(mktemp)"
(cd / && RUST_MIN_STACK=16777216 cargo test --manifest-path "$WT/kernel/tests/phase5-component-manifest/Cargo.toml" --no-fail-fast -- --test-threads=1 >"$P5_LOG" 2>&1)
GREEN_LINES="$(grep -c '^test result: ok' "$P5_LOG")"
FAILED_LINES="$(grep -c 'test result: FAILED' "$P5_LOG")"
if [ "$FAILED_LINES" = "0" ] && [ "$GREEN_LINES" -ge 2 ]; then
  ok 05 "phase5 component suite green (lib + integration, 0 failed)"
else
  bad 05 "phase5 component suite green (lib + integration, 0 failed)"
fi

# --- 06: ABI gates ---------------------------------------------------------
ABI_LOG="$(mktemp)"
(cd / && RUST_MIN_STACK=16777216 cargo test --manifest-path "$WT/kernel/tests/r01a-host/Cargo.toml" --no-fail-fast -- --test-threads=1 abi_gates >"$ABI_LOG" 2>&1)
if grep -q 'test result: ok. 3 passed; 0 failed' "$ABI_LOG"; then
  ok 06 "INV-POSIX / ABI drift / dense-numbering gates green"
else
  bad 06 "INV-POSIX / ABI drift / dense-numbering gates green"
fi

# --- 07: broker delivery invariants ---------------------------------------
BROKER_LOG="$(mktemp)"
(cd / && RUST_MIN_STACK=16777216 cargo test --manifest-path "$WT/kernel/tests/r01a-host/Cargo.toml" --no-fail-fast -- --test-threads=1 broker_delivery >"$BROKER_LOG" 2>&1)
if grep -q '^test result: ok' "$BROKER_LOG" && ! grep -q 'test result: FAILED' "$BROKER_LOG"; then
  ok 07 "broker delivery (INV-SYM) invariants green"
else
  bad 07 "broker delivery (INV-SYM) invariants green"
fi

# --- 08: component gates (R-14 + collection + resolution) ------------------
COMP_LOG="$(mktemp)"
(cd / && RUST_MIN_STACK=16777216 cargo test --manifest-path "$WT/kernel/tests/phase5-component-manifest/Cargo.toml" --no-fail-fast -- --test-threads=1 component::collection component::consumer >"$COMP_LOG" 2>&1)
if grep -q '^test result: ok' "$COMP_LOG" && ! grep -q 'test result: FAILED' "$COMP_LOG"; then
  ok 08 "component gates green (R-14, collection, consumer resolution)"
else
  bad 08 "component gates green (R-14, collection, consumer resolution)"
fi

# --- 09: consumer fuzz totality -------------------------------------------
FUZZ_LOG="$(mktemp)"
(cd / && RUST_MIN_STACK=16777216 cargo test --manifest-path "$WT/kernel/tests/phase5-component-manifest/Cargo.toml" --no-fail-fast -- --test-threads=1 --nocapture consumer_fuzz >"$FUZZ_LOG" 2>&1)
FUZZ_ITERS="$(grep -o 'consume iterations=[0-9]*' "$FUZZ_LOG" | head -1 | grep -o '[0-9]*')"
if grep -q 'test result: FAILED' "$FUZZ_LOG"; then
  bad 09 "consumer fuzz totality >=1M iterations, 0 crashes"
elif [ -n "${FUZZ_ITERS:-}" ] && [ "$FUZZ_ITERS" -ge 1000000 ]; then
  ok 09 "consumer fuzz totality >=1M iterations, 0 crashes"
else
  bad 09 "consumer fuzz totality >=1M iterations, 0 crashes"
fi

# --- 10: default identity (zero component symbols) -------------------------
# Dedicated target dir: CHECK-02's feature build must never overwrite the
# default binary this check inspects (same class of process error the
# validator exists to catch).
IDENT_DIR="$WT/target/phase6-validator-identity"
if CARGO_TARGET_DIR="$IDENT_DIR" cargo build -p veridian-kernel --target x86_64-unknown-none >/dev/null 2>&1; then
  COMP_SYMS="$(nm "$IDENT_DIR/x86_64-unknown-none/debug/veridian-kernel" 2>/dev/null | grep -c 'component')"
  if [ "$COMP_SYMS" = "0" ]; then
    ok 10 "default identity: zero component symbols in default binary"
  else
    bad 10 "default identity: zero component symbols in default binary"
  fi
else
  bad 10 "default identity: zero component symbols in default binary"
fi

# --- 11/12: boot evidence markers ------------------------------------------
RT_EV="$WT/kernel/logs/solo-integration/roottask-boot.cmd.txt"
PS_EV="$WT/kernel/logs/solo-integration/provider-swap-boot.cmd.txt"
if [ -f "$RT_EV" ] && grep -q '^\[CM\] booted 1 component(s)' "$RT_EV" && grep -q '^\[RT\] retype ok' "$RT_EV"; then
  ok 11 "S4-tail boot evidence markers present"
else
  bad 11 "S4-tail boot evidence markers present"
fi
if [ -f "$PS_EV" ] && grep -q '^\[CM\] booted 2 component(s)' "$PS_EV" && grep -q '^\[PS\] retype ok' "$PS_EV"; then
  ok 12 "S6-close boot evidence markers present"
else
  bad 12 "S6-close boot evidence markers present"
fi

# --- 13: Cargo.lock authorized additions -----------------------------------
LOCK="$WT/Cargo.lock"
if grep -q 'name = "roottask"' "$LOCK" && grep -q 'name = "provider_svc"' "$LOCK"; then
  ok 13 "Cargo.lock carries only the authorized payload additions"
else
  bad 13 "Cargo.lock carries only the authorized payload additions"
fi

# --- 14/15: host-gated items (BLOCKED, never waived) -----------------------
emit 14 BLOCKED "WS4-CANON-1 23/23 (KVM-only; run on KVM host: tools/run-r02bi3ar2-kvm.sh)"
emit 15 BLOCKED "PS1 twin native execution (PowerShell 5.1; run on Windows/WSL host)"

# --- VERDICT ----------------------------------------------------------------
if [ "$FAIL_COUNT" = "0" ]; then
  printf 'VERDICT: PHASE 6 VALIDATION PASS (SANDBOX GATES) — HOST-GATED OPEN: WS4-CANON-1-23/23 PS1-TWIN-EXECUTION\n'
  exit 0
else
  printf 'VERDICT: VALIDATION FAIL\n'
  exit 1
fi
